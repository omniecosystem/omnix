//! Durable semantic-index receipts. Embedding execution remains in Core.
use super::{fail, key};
use rusqlite::{params, Connection};
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    action: String,
    namespace: String,
    profile: String,
    #[serde(default)]
    since: i64,
    #[serde(default = "default_part_chars")]
    part_chars: u32,
    #[serde(default = "default_limit")]
    limit: u32,
    #[serde(default)]
    point_id: String,
    #[serde(default)]
    sources: Option<Vec<String>>,
}
fn default_part_chars() -> u32 {
    600
}
fn default_limit() -> u32 {
    4
}
pub(super) fn request(db: &Connection, payload: &str) -> Result<Value, String> {
    let p: Request = serde_json::from_str(payload).map_err(|e| e.to_string())?;
    if !key(&p.namespace)
        || !key(&p.profile)
        || !(512..=8192).contains(&p.part_chars)
        || p.limit == 0
        || p.limit > 16
        || p.sources.as_ref().is_some_and(|v| v.len() > 10000)
    {
        return Err("Invalid memory index request".into());
    }
    // A profile's partition policy is immutable: offsets must retain their
    // meaning across restarts and callers, not only within a single batch.
    db.execute("INSERT OR IGNORE INTO memory_index_profiles(namespace,profile,part_chars) VALUES(?1,?2,?3)",params![p.namespace,p.profile,p.part_chars]).map_err(fail)?;
    let saved: u32 = db
        .query_row(
            "SELECT part_chars FROM memory_index_profiles WHERE namespace=?1 AND profile=?2",
            params![p.namespace, p.profile],
            |r| r.get(0),
        )
        .map_err(fail)?;
    if saved != p.part_chars {
        return Err("Memory index profile partition mismatch".into());
    }
    match p.action.as_str() {
        "status" => {
            let pending: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM memory_chunks c JOIN memory_sources s USING(namespace,source_key) WHERE c.namespace=?1 AND s.observed_at>=?2 AND (?4 IS NULL OR c.source_key IN (SELECT value FROM json_each(?4))) AND (length(c.text)+?5-1)/?5 > (SELECT COUNT(*) FROM memory_vector_parts v WHERE v.namespace=c.namespace AND v.source_key=c.source_key AND v.version=c.version AND v.profile=?3 AND v.state='indexed'))",params![p.namespace,p.since,p.profile,p.sources.as_ref().map(|v| json!(v).to_string()),p.part_chars],|r| r.get(0)).map_err(fail)?;
            let stale: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM memory_vector_parts v WHERE namespace=?1 AND profile=?2 AND NOT EXISTS(SELECT 1 FROM memory_sources s WHERE s.namespace=v.namespace AND s.source_key=v.source_key AND s.version=v.version AND s.observed_at>=?3))",params![p.namespace,p.profile,p.since],|r| r.get(0)).map_err(fail)?;
            Ok(json!({"has_pending":pending,"has_stale":stale}))
        }
        "pending" => {
            // Partition by Unicode characters, not UTF-16 offsets. Every part is
            // retained/retryable; oversized inputs never silently lose their tail.
            let mut q=db.prepare("WITH RECURSIVE parts(n) AS (SELECT 0 UNION ALL SELECT n+1 FROM parts WHERE n<511)
              SELECT c.source_key,c.version,parts.n,substr(c.text,parts.n*?6+1,?6)
              FROM memory_chunks c JOIN memory_sources s USING(namespace,source_key) JOIN parts ON parts.n*?6<length(c.text)
              WHERE c.namespace=?1 AND s.observed_at>=?2 AND (?5 IS NULL OR c.source_key IN (SELECT value FROM json_each(?5))) AND NOT EXISTS(
                SELECT 1 FROM memory_vector_parts v WHERE v.namespace=c.namespace AND v.source_key=c.source_key
                AND v.version=c.version AND v.profile=?3 AND v.part=parts.n AND v.state='indexed')
              ORDER BY s.observed_at,c.source_key,parts.n LIMIT ?4").map_err(fail)?;
            if p.sources.as_ref().is_some_and(|v| v.len() > 10000) {
                return Err("Memory source scope too large".into());
            }
            let scope = p.sources.as_ref().map(|v| json!(v).to_string());
            let rows = q
                .query_map(
                    params![
                        p.namespace,
                        p.since,
                        p.profile,
                        p.limit,
                        scope,
                        p.part_chars
                    ],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, u32>(2)?,
                            r.get::<_, String>(3)?,
                        ))
                    },
                )
                .map_err(fail)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(fail)?;
            let mut output = Vec::new();
            for (source, version, part, text) in rows {
                let point = json!([p.namespace, source, version, p.profile, part]).to_string();
                // Receipt precedes vector publication so crash/deletion cannot
                // leave untracked point IDs after an interrupted upsert.
                db.execute("INSERT OR IGNORE INTO memory_vector_parts(namespace,source_key,version,profile,part,point_id) VALUES(?1,?2,?3,?4,?5,?6)",params![p.namespace,source,version,p.profile,part,point]).map_err(fail)?;
                output.push(json!({"source_key":source,"version":version,"part":part,"point_id":point,"text":text}));
            }
            Ok(json!({"parts":output}))
        }
        "ack" => {
            let changed=db.execute("UPDATE memory_vector_parts SET state='indexed' WHERE namespace=?1 AND profile=?2 AND point_id=?3 AND EXISTS(SELECT 1 FROM memory_sources s WHERE s.namespace=memory_vector_parts.namespace AND s.source_key=memory_vector_parts.source_key AND s.version=memory_vector_parts.version)",params![p.namespace,p.profile,p.point_id]).map_err(fail)?;
            db.execute("UPDATE memory_chunks SET index_state=?2 WHERE namespace=?1 AND (length(text)+?3-1)/?3=(SELECT COUNT(*) FROM memory_vector_parts v WHERE v.namespace=memory_chunks.namespace AND v.source_key=memory_chunks.source_key AND v.version=memory_chunks.version AND v.profile=?2 AND v.state='indexed')",params![p.namespace,p.profile,p.part_chars]).map_err(fail)?;
            Ok(json!({"accepted":changed>0}))
        }
        "stale" => {
            let mut q=db.prepare("SELECT point_id FROM memory_vector_parts v WHERE namespace=?1 AND profile=?2 AND NOT EXISTS(SELECT 1 FROM memory_sources s WHERE s.namespace=v.namespace AND s.source_key=v.source_key AND s.version=v.version AND s.observed_at>=?3) ORDER BY source_key,part LIMIT ?4").map_err(fail)?;
            let rows = q
                .query_map(params![p.namespace, p.profile, p.since, p.limit], |r| {
                    r.get::<_, String>(0)
                })
                .map_err(fail)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(fail)?;
            Ok(json!({"point_ids":rows}))
        }
        "forget" => {
            let changed=db.execute("DELETE FROM memory_vector_parts WHERE namespace=?1 AND profile=?2 AND point_id=?3 AND NOT EXISTS(SELECT 1 FROM memory_sources s WHERE s.namespace=memory_vector_parts.namespace AND s.source_key=memory_vector_parts.source_key AND s.version=memory_vector_parts.version AND s.observed_at>=?4)",params![p.namespace,p.profile,p.point_id,p.since]).map_err(fail)?;
            Ok(json!({"forgotten":changed>0}))
        }
        "validate" => {
            let mut q=db.prepare("SELECT v.source_key,v.version FROM memory_vector_parts v JOIN memory_sources s USING(namespace,source_key,version) WHERE v.namespace=?1 AND v.profile=?2 AND v.point_id=?3 AND v.state='indexed' AND s.observed_at>=?4").map_err(fail)?;
            let rows = q
                .query_map(params![p.namespace, p.profile, p.point_id, p.since], |r| {
                    Ok(json!({"source_key":r.get::<_,String>(0)?,"version":r.get::<_,String>(1)?}))
                })
                .map_err(fail)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(fail)?;
            Ok(json!({"sources":rows}))
        }
        _ => Err("Unknown memory index action".into()),
    }
}
