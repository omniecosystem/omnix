// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Recoverable document updates across multiple Qdrant points.
use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions},
    io::{self, BufReader, BufWriter, Write},
};

use serde::{Deserialize, Serialize};

use super::{decode_record, point_id, QdrantKnowledgeStore};
use crate::{text, Embedder, KnowledgeError, KnowledgeIndex, Record};

const STAGED: &str = ".omnix-knowledge-change.tmp";
const JOURNAL: &str = ".omnix-knowledge-change-v1.json";

#[derive(Serialize, Deserialize)]
struct DocumentChange {
    replacement: Vec<(Record, Vec<f32>)>,
    remove: Vec<String>,
}

impl KnowledgeIndex<QdrantKnowledgeStore> {
    /// Replace all chunks with the same document ID, including legacy chunks.
    ///
    /// Returns false for cancellation before the journal is committed. Once
    /// committed, an interrupted update is replayed on open before search.
    pub fn replace_text_document(
        &mut self,
        document: Record,
        embedder: &impl Embedder,
        options: text::TextChunkOptions,
        stopped: impl Fn() -> bool,
    ) -> Result<bool, KnowledgeError> {
        self.store.require_recovered()?;
        let document_id = document.document_id.clone();
        let chunks = text::chunk_document(document, options)?;
        self.check_embedder(embedder)?;
        let mut prepared = Vec::with_capacity(chunks.len());
        for chunk in chunks {
            if stopped() {
                return Ok(false);
            }
            let vector = embedder.embed_document(&chunk.content)?;
            self.check_embedder(embedder)?;
            self.validate_vector(&vector)?;
            prepared.push((chunk, vector));
        }
        if stopped() {
            return Ok(false);
        }
        self.store.change_document(&document_id, prepared)?;
        Ok(true)
    }

    /// Remove all chunks belonging to a document ID and flush the deletion.
    pub fn remove_document(&mut self, document_id: &str) -> Result<(), KnowledgeError> {
        self.store.change_document(document_id, Vec::new())
    }
}

impl QdrantKnowledgeStore {
    pub(super) fn recover_document_change(&mut self) -> Result<(), KnowledgeError> {
        self.remove_staged()?;
        let file = match File::open(self.path.join(JOURNAL)) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(backend(error)),
        };
        let change = serde_json::from_reader(BufReader::new(file)).map_err(backend)?;
        self.recovery_required = true;
        self.apply_change(change)
    }

    fn change_document(
        &mut self,
        document_id: &str,
        replacement: Vec<(Record, Vec<f32>)>,
    ) -> Result<(), KnowledgeError> {
        self.require_recovered()?;
        if document_id.trim().is_empty() {
            return Err(KnowledgeError::InvalidInput("empty document ID"));
        }
        let new_records: HashSet<_> = replacement
            .iter()
            .map(|(record, _)| point_id(&record.id))
            .collect();
        if new_records.len() != replacement.len() {
            return Err(KnowledgeError::Backend(
                "conflicting replacement record IDs".into(),
            ));
        }
        for (record, _) in &replacement {
            if let Some(payload) = self
                .store
                .read_metadata(self.checked_id(&record.id)?)
                .map_err(backend)?
            {
                if decode_record(&payload)?.document_id != document_id {
                    return Err(KnowledgeError::Backend(
                        "record ID belongs to another document".into(),
                    ));
                }
            }
        }
        let mut remove = Vec::new();
        self.store
            .for_each_matching_metadata("record.document_id", document_id, |id, payload| {
                let record = decode_record(&payload).map_err(|error| error.to_string())?;
                if record.document_id != document_id || point_id(&record.id) != id {
                    return Err("unexpected document record in vector index".into());
                }
                if !new_records.contains(&id) {
                    remove.push(record.id);
                }
                Ok(())
            })
            .map_err(backend)?;
        if replacement.is_empty() && remove.is_empty() {
            return Ok(());
        }
        self.commit_change(DocumentChange {
            replacement,
            remove,
        })
    }

    fn remove_staged(&self) -> Result<(), KnowledgeError> {
        match fs::remove_file(self.path.join(STAGED)) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(backend(error)),
        }
    }

    fn commit_change(&mut self, change: DocumentChange) -> Result<(), KnowledgeError> {
        self.remove_staged()?;
        let staged = self.path.join(STAGED);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut writer = BufWriter::new(options.open(&staged).map_err(backend)?);
        serde_json::to_writer(&mut writer, &change).map_err(backend)?;
        writer.flush().map_err(backend)?;
        writer.get_ref().sync_all().map_err(backend)?;
        drop(writer);
        fs::rename(staged, self.path.join(JOURNAL)).map_err(backend)?;
        self.recovery_required = true;
        #[cfg(unix)]
        File::open(&self.path)
            .and_then(|file| file.sync_all())
            .map_err(backend)?;
        self.apply_change(change)
    }

    fn apply_change(&mut self, change: DocumentChange) -> Result<(), KnowledgeError> {
        for (record, vector) in change.replacement {
            self.upsert_record(record, vector)?;
        }
        for id in change.remove {
            self.remove_record(&id)?;
        }
        self.store.flush().map_err(backend)?;
        fs::remove_file(self.path.join(JOURNAL)).map_err(backend)?;
        self.recovery_required = false;
        Ok(())
    }
}

fn backend(error: impl std::fmt::Display) -> KnowledgeError {
    KnowledgeError::Backend(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AccessScope, EmbeddingProfile, SearchOptions, Source, Store};

    fn profile() -> EmbeddingProfile {
        EmbeddingProfile {
            id: "test".into(),
            dimension: 2,
        }
    }

    fn record(id: &str, document_id: &str, content: &str) -> Record {
        Record {
            id: id.into(),
            document_id: document_id.into(),
            content: content.into(),
            source: Source {
                title: "Policy".into(),
                location: None,
            },
            public: true,
        }
    }

    fn vector() -> Vec<f32> {
        vec![1.0, 0.0]
    }

    #[test]
    fn reopening_rolls_forward_a_partly_applied_change() {
        let directory = tempfile::tempdir().unwrap();
        let mut store = QdrantKnowledgeStore::open(directory.path(), profile()).unwrap();
        store
            .upsert(record("obsolete", "policy", "old tail"), vector())
            .unwrap();
        store
            .upsert(record("unrelated", "other", "keep"), vector())
            .unwrap();
        let replacement = record("fresh", "policy", "updated");
        let change = DocumentChange {
            replacement: vec![(replacement.clone(), vector())],
            remove: vec!["obsolete".into()],
        };
        let journal = directory.path().join(JOURNAL);
        fs::write(&journal, serde_json::to_vec(&change).unwrap()).unwrap();
        // Simulate an interruption after the first point update was persisted.
        store.upsert_record(replacement, vector()).unwrap();
        store.flush().unwrap();
        drop(store);
        let mut index = KnowledgeIndex::open(
            QdrantKnowledgeStore::open(directory.path(), profile()).unwrap(),
            profile(),
        )
        .unwrap();
        let options = SearchOptions {
            top_k: 10,
            threshold: -1.0,
            scope: AccessScope::LocalAll,
        };
        let ids = |index: &KnowledgeIndex<QdrantKnowledgeStore>| {
            index
                .search_vector(&vector(), options)
                .unwrap()
                .into_iter()
                .map(|hit| hit.record.id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&index), ["fresh", "unrelated"]);
        assert!(!journal.exists());
        index.remove_document("policy").unwrap();
        assert_eq!(ids(&index), ["unrelated"]);
    }
}
