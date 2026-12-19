CREATE TABLE IF NOT EXISTS memory_sources (
 namespace TEXT NOT NULL, source_key TEXT NOT NULL, version TEXT NOT NULL,
 observed_at INTEGER NOT NULL, content TEXT NOT NULL,
 PRIMARY KEY(namespace,source_key)
);
CREATE TABLE IF NOT EXISTS memory_nodes (
 id TEXT PRIMARY KEY, kind TEXT NOT NULL, label TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS memory_identities (
 namespace TEXT NOT NULL, external_key TEXT NOT NULL,
 node_id TEXT NOT NULL REFERENCES memory_nodes(id) ON DELETE CASCADE,
 PRIMARY KEY(namespace,external_key)
);
CREATE TABLE IF NOT EXISTS memory_edges (
 from_id TEXT NOT NULL REFERENCES memory_nodes(id),
 predicate TEXT NOT NULL, to_id TEXT NOT NULL REFERENCES memory_nodes(id),
 PRIMARY KEY(from_id,predicate,to_id)
);
CREATE INDEX IF NOT EXISTS memory_edges_incoming ON memory_edges(to_id,predicate);
CREATE TABLE IF NOT EXISTS memory_edge_evidence (
 from_id TEXT NOT NULL, predicate TEXT NOT NULL, to_id TEXT NOT NULL,
 namespace TEXT NOT NULL, source_key TEXT NOT NULL,
 origin TEXT NOT NULL CHECK(origin IN ('observed','inferred','confirmed')),
 PRIMARY KEY(from_id,predicate,to_id,namespace,source_key),
 FOREIGN KEY(from_id,predicate,to_id) REFERENCES memory_edges(from_id,predicate,to_id) ON DELETE CASCADE,
 FOREIGN KEY(namespace,source_key) REFERENCES memory_sources(namespace,source_key) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS memory_evidence_source ON memory_edge_evidence(namespace,source_key);
CREATE INDEX IF NOT EXISTS memory_evidence_incoming ON memory_edge_evidence(to_id,predicate,namespace);
CREATE TABLE IF NOT EXISTS memory_chunks (
 namespace TEXT NOT NULL, source_key TEXT NOT NULL, version TEXT NOT NULL,
 text TEXT NOT NULL, index_state TEXT NOT NULL DEFAULT 'pending',
 PRIMARY KEY(namespace,source_key),
 FOREIGN KEY(namespace,source_key) REFERENCES memory_sources(namespace,source_key) ON DELETE CASCADE
);
-- No cascading source FK here: deleted sources leave durable vector-removal work.
CREATE TABLE IF NOT EXISTS memory_vector_parts (
 namespace TEXT NOT NULL, source_key TEXT NOT NULL, version TEXT NOT NULL,
 profile TEXT NOT NULL, part INTEGER NOT NULL, point_id TEXT NOT NULL,
 state TEXT NOT NULL DEFAULT 'pending',
 PRIMARY KEY(namespace,source_key,version,profile,part)
);
CREATE INDEX IF NOT EXISTS memory_vector_state ON memory_vector_parts(namespace,profile,state);
CREATE TABLE IF NOT EXISTS memory_index_profiles (
 namespace TEXT NOT NULL, profile TEXT NOT NULL, part_chars INTEGER NOT NULL,
 PRIMARY KEY(namespace,profile)
);
