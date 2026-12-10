//! C bindings for local text indexing and retrieval.
#![deny(unsafe_op_in_unsafe_fn)]

use omnix_core::litertlm_embedding::LiteRtLmEmbeddingModel;
use omnix_knowledge::{
    core::CoreEmbedder,
    qdrant::QdrantKnowledgeStore,
    text::{chunk_document, TextChunkOptions},
    Embedder, KnowledgeError, KnowledgeIndex,
};
pub use omnix_knowledge::{AccessScope, Match, Record, SearchOptions, Source};
use std::{
    ffi::{c_char, c_void, CStr, CString},
    path::Path,
    ptr::null_mut,
};

pub struct OmnixKnowledgeEncoder(LiteRtLmEmbeddingModel);
pub struct OmnixKnowledgeIndex(KnowledgeIndex<QdrantKnowledgeStore>);
pub type Failure = Box<dyn std::error::Error>;

impl OmnixKnowledgeEncoder {
    /// # Safety
    /// The paths must identify the trusted pinned LiteRT-LM embedding library and model.
    pub unsafe fn open(library: &Path, model: &Path) -> Result<Self, Failure> {
        Ok(Self(unsafe {
            LiteRtLmEmbeddingModel::from_library(library, model)?
        }))
    }

    pub fn query(&mut self, text: &str) -> Result<Vec<f32>, KnowledgeError> {
        CoreEmbedder::new(&mut self.0).embed_query(text)
    }
}

impl OmnixKnowledgeIndex {
    pub fn open(encoder: &mut OmnixKnowledgeEncoder, path: &Path) -> Result<Self, Failure> {
        if !path.is_absolute() {
            return Err("Index path must be absolute.".into());
        }
        let profile = CoreEmbedder::new(&mut encoder.0).profile()?;
        let store = QdrantKnowledgeStore::open(path, profile.clone())?;
        Ok(Self(KnowledgeIndex::open(store, profile)?))
    }

    pub fn add_text(
        &mut self,
        encoder: &mut OmnixKnowledgeEncoder,
        document: Record,
        stopped: impl Fn() -> bool,
    ) -> Result<bool, KnowledgeError> {
        let embedder = CoreEmbedder::new(&mut encoder.0);
        let chunks = chunk_document(document, TextChunkOptions::default())?;
        for chunk in chunks {
            if stopped() {
                return Ok(false);
            }
            self.0.add_text(chunk, &embedder)?;
        }
        Ok(true)
    }

    pub fn search(
        &self,
        encoder: &mut OmnixKnowledgeEncoder,
        query: &str,
        options: SearchOptions,
    ) -> Result<Vec<Match>, KnowledgeError> {
        self.0
            .search_text(query, &CoreEmbedder::new(&mut encoder.0), options)
    }

    pub fn search_vector(
        &self,
        vector: &[f32],
        options: SearchOptions,
    ) -> Result<Vec<Match>, KnowledgeError> {
        self.0.search_vector(vector, options)
    }

    pub fn flush(&mut self) -> Result<(), KnowledgeError> {
        self.0.flush()
    }
}

#[repr(C)]
pub struct OmnixKnowledgeRecord {
    id: *const c_char,
    document_id: *const c_char,
    title: *const c_char,
    location: *const c_char,
    content: *const c_char,
    public: bool,
}

type HitCallback = unsafe extern "C" fn(*mut c_void, *const OmnixKnowledgeRecord, f32) -> bool;
type StopCallback = unsafe extern "C" fn(*mut c_void) -> bool;

unsafe fn text<'a>(input: *const c_char) -> Result<&'a str, Failure> {
    if input.is_null() {
        return Err("Missing UTF-8 input.".into());
    }
    Ok(unsafe { CStr::from_ptr(input) }.to_str()?)
}

unsafe fn owned_record(record: *const OmnixKnowledgeRecord) -> Result<Record, Failure> {
    let record = unsafe { record.as_ref() }.ok_or("Missing record.")?;
    unsafe {
        Ok(Record {
            id: text(record.id)?.into(),
            document_id: text(record.document_id)?.into(),
            content: text(record.content)?.into(),
            source: Source {
                title: text(record.title)?.into(),
                location: if record.location.is_null() {
                    None
                } else {
                    Some(text(record.location)?.into())
                },
            },
            public: record.public,
        })
    }
}

fn result<T>(error: *mut *mut c_char, fallback: T, run: impl FnOnce() -> Result<T, Failure>) -> T {
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
        .unwrap_or_else(|_| Err("Knowledge binding panicked.".into()));
    if let Some(error) = unsafe { error.as_mut() } {
        *error = match &outcome {
            Ok(_) => null_mut(),
            Err(error) => CString::new(error.to_string().replace('\0', ""))
                .map_or(null_mut(), CString::into_raw),
        };
    }
    outcome.unwrap_or(fallback)
}

#[no_mangle]
pub unsafe extern "C" fn omnix_knowledge_encoder_open(
    library: *const c_char,
    model: *const c_char,
    error: *mut *mut c_char,
) -> *mut OmnixKnowledgeEncoder {
    result(error, null_mut(), || {
        let (library, model) = unsafe { (text(library)?, text(model)?) };
        let encoder = unsafe { OmnixKnowledgeEncoder::open(Path::new(library), Path::new(model))? };
        Ok(Box::into_raw(Box::new(encoder)))
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_knowledge_index_open(
    encoder: *mut OmnixKnowledgeEncoder,
    path: *const c_char,
    error: *mut *mut c_char,
) -> *mut OmnixKnowledgeIndex {
    result(error, null_mut(), || {
        let encoder = unsafe { encoder.as_mut() }.ok_or("Missing encoder.")?;
        let path = Path::new(unsafe { text(path)? });
        Ok(Box::into_raw(Box::new(OmnixKnowledgeIndex::open(
            encoder, path,
        )?)))
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_knowledge_index_add(
    index: *mut OmnixKnowledgeIndex,
    encoder: *mut OmnixKnowledgeEncoder,
    record: *const OmnixKnowledgeRecord,
    stop: Option<StopCallback>,
    user: *mut c_void,
    error: *mut *mut c_char,
) -> i32 {
    result(error, -1, || {
        let index = unsafe { index.as_mut() }.ok_or("Missing index.")?;
        let encoder = unsafe { encoder.as_mut() }.ok_or("Missing encoder.")?;
        let record = unsafe { owned_record(record)? };
        let completed =
            index.add_text(encoder, record, || stop.is_some_and(|f| unsafe { f(user) }))?;
        Ok(if completed { 0 } else { 1 })
    })
}

/// # Safety
/// Handles must be valid and exclusively borrowed, and inputs and callbacks
/// must obey the lifetime and non-reentrancy contract in the public header.
#[no_mangle]
pub unsafe extern "C" fn omnix_knowledge_index_replace_document(
    index: *mut OmnixKnowledgeIndex,
    encoder: *mut OmnixKnowledgeEncoder,
    document: *const OmnixKnowledgeRecord,
    stop: Option<StopCallback>,
    user: *mut c_void,
    error: *mut *mut c_char,
) -> i32 {
    result(error, -1, || {
        let index = unsafe { index.as_mut() }.ok_or("Missing index.")?;
        let encoder = unsafe { encoder.as_mut() }.ok_or("Missing encoder.")?;
        let document = unsafe { owned_record(document)? };
        let completed = index.0.replace_text_document(
            document,
            &CoreEmbedder::new(&mut encoder.0),
            TextChunkOptions::default(),
            || stop.is_some_and(|callback| unsafe { callback(user) }),
        )?;
        Ok(if completed { 0 } else { 1 })
    })
}

/// # Safety
/// The index must be valid and exclusively borrowed. The document ID and
/// optional error pointer must be valid for the duration of the call.
#[no_mangle]
pub unsafe extern "C" fn omnix_knowledge_index_remove_document(
    index: *mut OmnixKnowledgeIndex,
    document_id: *const c_char,
    error: *mut *mut c_char,
) -> i32 {
    result(error, -1, || {
        let index = unsafe { index.as_mut() }.ok_or("Missing index.")?;
        index.0.remove_document(unsafe { text(document_id)? })?;
        Ok(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_knowledge_index_search(
    index: *const OmnixKnowledgeIndex,
    encoder: *mut OmnixKnowledgeEncoder,
    query: *const c_char,
    top_k: usize,
    threshold: f32,
    public_only: bool,
    hit: Option<HitCallback>,
    user: *mut c_void,
    error: *mut *mut c_char,
) -> i32 {
    result(error, -1, || {
        let index = unsafe { index.as_ref() }.ok_or("Missing index.")?;
        let encoder = unsafe { encoder.as_mut() }.ok_or("Missing encoder.")?;
        let query = unsafe { text(query)? };
        let hit = hit.ok_or("Missing search callback.")?;
        let scope = if public_only {
            AccessScope::PublicOnly
        } else {
            AccessScope::LocalAll
        };
        for found in index.search(
            encoder,
            query,
            SearchOptions {
                top_k,
                threshold,
                scope,
            },
        )? {
            let record = found.record;
            let id = CString::new(record.id)?;
            let document_id = CString::new(record.document_id)?;
            let title = CString::new(record.source.title)?;
            let location = record.source.location.map(CString::new).transpose()?;
            let content = CString::new(record.content)?;
            let view = OmnixKnowledgeRecord {
                id: id.as_ptr(),
                document_id: document_id.as_ptr(),
                title: title.as_ptr(),
                location: location
                    .as_ref()
                    .map_or(std::ptr::null(), |value| value.as_ptr()),
                content: content.as_ptr(),
                public: record.public,
            };
            if !unsafe { hit(user, &view, found.similarity) } {
                return Ok(1);
            }
        }
        Ok(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_knowledge_index_remove(
    index: *mut OmnixKnowledgeIndex,
    id: *const c_char,
    error: *mut *mut c_char,
) -> i32 {
    result(error, -1, || {
        let index = unsafe { index.as_mut() }.ok_or("Missing index.")?;
        index.0.remove(unsafe { text(id)? })?;
        Ok(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_knowledge_index_flush(
    index: *mut OmnixKnowledgeIndex,
    error: *mut *mut c_char,
) -> i32 {
    result(error, -1, || {
        unsafe { index.as_mut() }.ok_or("Missing index.")?.flush()?;
        Ok(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_knowledge_index_close(index: *mut OmnixKnowledgeIndex) {
    if !index.is_null() {
        drop(unsafe { Box::from_raw(index) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_knowledge_encoder_close(encoder: *mut OmnixKnowledgeEncoder) {
    if !encoder.is_null() {
        drop(unsafe { Box::from_raw(encoder) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_knowledge_error_free(error: *mut c_char) {
    if !error.is_null() {
        drop(unsafe { CString::from_raw(error) });
    }
}
