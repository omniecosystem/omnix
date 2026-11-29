//! Android host transport for an EmbeddingGemma encoder and profile-bound Qdrant store.
use super::*;
use crate::core::{
    embedding::{EmbeddingInput, EmbeddingModel, EmbeddingTask},
    litertlm_embedding::LiteRtLmEmbeddingModel,
};
use crate::storage::{QdrantStore, VectorProfile};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::Path,
    sync::{Mutex, OnceLock},
};

struct Index {
    model: LiteRtLmEmbeddingModel,
    store: QdrantStore,
}

type Lease = Arc<Mutex<Index>>;
static INDEXES: OnceLock<Mutex<HashMap<u64, Lease>>> = OnceLock::new();
static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn indexes() -> &'static Mutex<HashMap<u64, Lease>> {
    INDEXES.get_or_init(Default::default)
}

fn with_index<T>(
    id: jlong,
    run: impl FnOnce(&mut Index) -> Result<T, String>,
) -> Result<T, String> {
    let index = indexes()
        .lock()
        .map_err(|_| "Semantic registry unavailable")?
        .get(&handle(id)?)
        .cloned()
        .ok_or("Semantic index closed")?;
    let mut lease = index.lock().map_err(|_| "Semantic index unavailable")?;
    run(&mut lease)
}

fn checked_id(store: &QdrantStore, id: jlong, key: &str) -> Result<u64, String> {
    let id = u64::try_from(id).map_err(|_| "Invalid vector ID")?;
    if let Some(metadata) = store.read_metadata(id)? {
        if metadata.get("chunkId").and_then(Value::as_str) != Some(key) {
            return Err("Vector ID collision".into());
        }
    }
    Ok(id)
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_semanticOpen(
    mut env: JNIEnv,
    _class: JClass,
    model: JString,
    directory: JString,
    profile: JString,
) -> jlong {
    boundary(&mut env, |env| {
        let model = text(env, &model, 32768)?;
        let directory = text(env, &directory, 32768)?;
        let profile = text(env, &profile, 1024)?;
        let model = LiteRtLmEmbeddingModel::from_bundled_multimodal(Path::new(&model))
            .map_err(|e| e.to_string())?;
        let dimension = model.profile().dimension;
        let (directory, profile) = if profile.is_empty() {
            let profile = model.profile().id.clone();
            let fingerprint = format!("{:x}", Sha256::digest(profile.as_bytes()));
            (Path::new(&directory).join(fingerprint), profile)
        } else {
            (Path::new(&directory).to_path_buf(), profile)
        };
        let store = QdrantStore::open(
            &directory,
            VectorProfile {
                id: profile,
                dimension,
            },
        )?;
        let id = NEXT
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| {
                id.checked_add(1).filter(|next| *next <= i64::MAX as u64)
            })
            .map_err(|_| "Semantic handles exhausted")?;
        indexes()
            .lock()
            .map_err(|_| "Semantic registry unavailable")?
            .insert(id, Arc::new(Mutex::new(Index { model, store })));
        Ok(id as jlong)
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_semanticPut(
    mut env: JNIEnv,
    _class: JClass,
    index: jlong,
    id: jlong,
    key: JString,
    content: JString,
    images: JObjectArray,
    metadata: JString,
) {
    boundary(&mut env, |env| {
        let key = text(env, &key, 8192)?;
        let content = text(env, &content, 32768)?;
        let metadata = text(env, &metadata, 8192)?;
        let count = env
            .get_array_length(&images)
            .map_err(|_| "Invalid images")?;
        if count > 12 {
            return Err("Too many images".into());
        }
        let mut parts = Vec::with_capacity(count as usize + 1);
        parts.push(EmbeddingInput::Text(content.clone()));
        for i in 0..count {
            let object = env
                .get_object_array_element(&images, i)
                .map_err(|_| "Invalid image")?;
            let image = JByteArray::from(object);
            parts.push(EmbeddingInput::Image(media(env, &image, 8 * 1024 * 1024)?));
            env.delete_local_ref(image)
                .map_err(|_| "Invalid image reference")?;
        }
        with_index(index, |index| {
            let id = checked_id(&index.store, id, &key)?;
            let vector = if count == 0 {
                index
                    .model
                    .generate_embedding(&content, EmbeddingTask::RetrievalDocument)
            } else {
                index
                    .model
                    .generate_multimodal_embedding(&parts, EmbeddingTask::RetrievalDocument)
            }
            .map_err(|e| e.to_string())?;
            let mut payload = Map::new();
            payload.insert("chunkId".into(), json!(key));
            payload.insert("content".into(), json!(content));
            payload.insert("metadata".into(), json!(metadata));
            index.store.upsert(id, vector, payload)?;
            index.store.flush()
        })
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_semanticRemove(
    mut env: JNIEnv,
    _class: JClass,
    index: jlong,
    id: jlong,
    key: JString,
) {
    boundary(&mut env, |env| {
        let key = text(env, &key, 8192)?;
        with_index(index, |index| {
            let id = checked_id(&index.store, id, &key)?;
            index.store.delete(id)?;
            index.store.flush()
        })
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_semanticSearch(
    mut env: JNIEnv,
    _class: JClass,
    index: jlong,
    query: JString,
    limit: jint,
) -> jstring {
    boundary(&mut env, |env| {
        if !(1..=16).contains(&limit) {
            return Err("Invalid semantic search limit".into());
        }
        let query = text(env, &query, 32768)?;
        let hits = with_index(index, |index| {
            let vector = index
                .model
                .generate_embedding(&query, EmbeddingTask::RetrievalQuery)
                .map_err(|e| e.to_string())?;
            let hits = index.store.search(vector, limit as usize)?;
            Ok(hits
                .into_iter()
                .filter_map(|hit| {
                    let key = hit.metadata.get("chunkId")?.as_str()?;
                    Some(json!({"id":key,"score":hit.score}))
                })
                .collect::<Vec<_>>())
        })?;
        let json = serde_json::to_string(&hits).map_err(|_| "Semantic response unavailable")?;
        Ok(env
            .new_string(json)
            .map_err(|_| "Semantic response encoding failed")?
            .into_raw())
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_semanticClose(
    mut env: JNIEnv,
    _class: JClass,
    index: jlong,
) {
    boundary(&mut env, |_| {
        let lease = indexes()
            .lock()
            .map_err(|_| "Semantic registry unavailable")?
            .remove(&handle(index)?);
        drop(lease);
        Ok(())
    })
}
