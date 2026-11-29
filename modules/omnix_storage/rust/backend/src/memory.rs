//! Source-backed graph projection. Host adapters supply identities and semantics;
//! this module has no knowledge of notifications or model inference.
use rusqlite::{params, Connection, TransactionBehavior};
use serde::Deserialize;
use serde_json::{json, Value};
mod indexing;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    id: String,
    kind: String,
    label: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edge {
    from_id: String,
    predicate: String,
    to_id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Projection {
    namespace: String,
    source_key: String,
    version: String,
    observed_at: i64,
    content: String,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Neighborhood {
    namespace: String,
    seeds: Vec<String>,
    predicates: Vec<String>,
    since: i64,
    depth: u32,
    limit: u32,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    namespace: String,
    source_key: String,
}
fn fail(e: rusqlite::Error) -> String {
    format!("Memory SQLite: {e}")
}
fn key(v: &str) -> bool {
    !v.is_empty() && v.len() <= 1024
}

pub(crate) fn request(
    db: &mut Connection,
    operation: &str,
    payload: &str,
) -> Result<String, String> {
    if payload.len() > 1_048_576 {
        return Err("Memory payload too large".into());
    }
    // No user_version changes: this additive schema coexists with host tables.
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(fail)?;
    tx.execute_batch(include_str!("memory_schema.sql"))
        .map_err(fail)?;
    let output = match operation {
        "memory-index" => indexing::request(&tx, payload)?,
        "memory-init" => json!({"schema":1}),
        "memory-project" => {
            let p: Projection = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            if !key(&p.namespace)
                || !key(&p.source_key)
                || !key(&p.version)
                || p.nodes.len() > 512
                || p.edges.len() > 1024
                || p.content.len() > 262144
                || p.nodes
                    .iter()
                    .any(|n| !key(&n.id) || !key(&n.kind) || n.label.len() > 4096)
                || p.edges
                    .iter()
                    .any(|e| !key(&e.from_id) || !key(&e.to_id) || !key(&e.predicate))
            {
                return Err("Invalid memory projection".into());
            }
            // A replacement source revision retracts its previous graph support.
            tx.execute(
                "DELETE FROM memory_sources WHERE namespace=?1 AND source_key=?2",
                params![p.namespace, p.source_key],
            )
            .map_err(fail)?;
            tx.execute(
                "INSERT INTO memory_sources VALUES(?1,?2,?3,?4,?5)",
                params![
                    p.namespace,
                    p.source_key,
                    p.version,
                    p.observed_at,
                    p.content
                ],
            )
            .map_err(fail)?;
            for n in &p.nodes {
                let existing: Option<String> = tx
                    .query_row("SELECT kind FROM memory_nodes WHERE id=?1", [&n.id], |r| {
                        r.get(0)
                    })
                    .optional()
                    .map_err(fail)?;
                if existing.as_ref().is_some_and(|kind| kind != &n.kind) {
                    return Err("Memory node identity conflict".into());
                }
                tx.execute("INSERT INTO memory_nodes VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET label=excluded.label",params![n.id,n.kind,n.label]).map_err(fail)?;
                tx.execute(
                    "INSERT OR IGNORE INTO memory_identities VALUES(?1,?2,?3)",
                    params![p.namespace, n.id, n.id],
                )
                .map_err(fail)?;
            }
            for e in &p.edges {
                tx.execute(
                    "INSERT OR IGNORE INTO memory_edges VALUES(?1,?2,?3)",
                    params![e.from_id, e.predicate, e.to_id],
                )
                .map_err(fail)?;
                tx.execute(
                    "INSERT INTO memory_edge_evidence VALUES(?1,?2,?3,?4,?5,'observed')",
                    params![e.from_id, e.predicate, e.to_id, p.namespace, p.source_key],
                )
                .map_err(fail)?;
            }
            if !p.content.is_empty() {
                tx.execute("INSERT INTO memory_chunks(namespace,source_key,version,text) VALUES(?1,?2,?3,?4)",params![p.namespace,p.source_key,p.version,p.content]).map_err(fail)?;
            }
            json!({"projected":true,"nodes":p.nodes.len(),"edges":p.edges.len()})
        }
        "memory-delete" => {
            let p: Source = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            tx.execute(
                "DELETE FROM memory_sources WHERE namespace=?1 AND source_key=?2",
                params![p.namespace, p.source_key],
            )
            .map_err(fail)?;
            json!({"deleted":true})
        }
        "memory-neighborhood" => {
            let p: Neighborhood = serde_json::from_str(payload).map_err(|e| e.to_string())?;
            if !key(&p.namespace)
                || p.depth > 3
                || p.limit == 0
                || p.limit > 100
                || p.seeds.is_empty()
                || p.seeds.len() > 16
                || p.predicates.is_empty()
                || p.predicates.len() > 16
            {
                return Err("Invalid memory traversal budget".into());
            }
            let mut statement = tx.prepare("WITH RECURSIVE walk(id,depth) AS (
                SELECT value,0 FROM json_each(?1)
                UNION
                SELECT CASE WHEN e.from_id=w.id THEN e.to_id ELSE e.from_id END,w.depth+1
                FROM walk w JOIN memory_edges e ON (e.from_id=w.id OR e.to_id=w.id)
                WHERE w.depth<?2 AND e.predicate IN (SELECT value FROM json_each(?3))
                AND EXISTS(SELECT 1 FROM memory_edge_evidence v JOIN memory_sources s USING(namespace,source_key)
                  WHERE v.from_id=e.from_id AND v.predicate=e.predicate AND v.to_id=e.to_id AND v.namespace=?4 AND s.observed_at>=?5)
                LIMIT 1024)
                SELECT s.source_key,s.version,s.observed_at,s.content,MIN(w.depth) AS distance
                FROM walk w JOIN memory_edge_evidence v ON (v.from_id=w.id OR v.to_id=w.id)
                JOIN memory_sources s USING(namespace,source_key)
                WHERE v.namespace=?4 AND s.observed_at>=?5
                AND v.predicate IN (SELECT value FROM json_each(?3))
                GROUP BY s.namespace,s.source_key
                ORDER BY distance,s.observed_at DESC,s.source_key LIMIT ?6").map_err(fail)?;
            let rows = statement.query_map(params![json!(p.seeds).to_string(),p.depth,json!(p.predicates).to_string(),p.namespace,p.since,p.limit],|r| Ok(json!({"source_key":r.get::<_,String>(0)?,"version":r.get::<_,String>(1)?,"observed_at":r.get::<_,i64>(2)?,"content":r.get::<_,String>(3)?,"distance":r.get::<_,u32>(4)?}))).map_err(fail)?;
            let sources = rows.collect::<Result<Vec<Value>, _>>().map_err(fail)?;
            json!({"sources":sources,"traversal_node_limit":1024})
        }
        _ => return Err("Unknown memory operation".into()),
    };
    tx.execute("DELETE FROM memory_edges WHERE NOT EXISTS(SELECT 1 FROM memory_edge_evidence v WHERE v.from_id=memory_edges.from_id AND v.predicate=memory_edges.predicate AND v.to_id=memory_edges.to_id)",[]).map_err(fail)?;
    tx.execute("DELETE FROM memory_nodes WHERE id NOT IN (SELECT from_id FROM memory_edges UNION SELECT to_id FROM memory_edges)",[]).map_err(fail)?;
    tx.commit().map_err(fail)?;
    Ok(output.to_string())
}
use rusqlite::OptionalExtension;
