// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
//! JNI transport for the same root handles used by the Flutter adapter.

use crate::core as omnix_core;
use crate::host_api::{
    input::{InteractionInputKind, InteractionInputPart},
    interaction,
};
use jni::{
    objects::{JByteArray, JClass, JObject, JObjectArray, JString, JValue},
    sys::{jboolean, jint, jlong, jstring},
    JNIEnv,
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[cfg(feature = "nexus-android-jni")]
#[path = "android_jni_nexus.rs"]
mod nexus;

fn boundary<T: Default>(
    env: &mut JNIEnv,
    call: impl FnOnce(&mut JNIEnv) -> Result<T, String>,
) -> T {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| call(env))) {
        Ok(Ok(value)) => value,
        result => {
            let message = match result {
                Ok(Err(error)) => error,
                _ => "Native host panic".into(),
            };
            if !env.exception_check().unwrap_or(true) {
                let _ = env.throw_new("java/lang/IllegalStateException", message);
            }
            T::default()
        }
    }
}
fn handle(id: jlong) -> Result<u64, String> {
    u64::try_from(id)
        .ok()
        .filter(|id| *id > 0)
        .ok_or("Invalid native handle".into())
}
fn text(env: &mut JNIEnv, value: &JString, limit: usize) -> Result<String, String> {
    let value: String = env.get_string(value).map_err(|_| "Invalid string")?.into();
    if value.len() > limit || value.contains('\0') {
        return Err("Native input exceeds limits".into());
    }
    Ok(value)
}
fn optional_text(
    env: &mut JNIEnv,
    value: &JString,
    limit: usize,
) -> Result<Option<String>, String> {
    if value.is_null() {
        Ok(None)
    } else {
        text(env, value, limit).map(Some)
    }
}
fn media(env: &JNIEnv, value: &JByteArray, limit: usize) -> Result<Vec<u8>, String> {
    let length = env.get_array_length(value).map_err(|_| "Invalid media")? as usize;
    if length > limit {
        return Err("Native media exceeds limits".into());
    }
    env.convert_byte_array(value)
        .map_err(|_| "Media copy failed".into())
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_abiVersion(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    1
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_capabilities(
    _env: JNIEnv,
    _class: JClass,
) -> jint {
    1 | if cfg!(feature = "agent") { 2 } else { 0 }
        | if cfg!(feature = "storage-rusqlite") {
            4
        } else {
            0
        }
        | if cfg!(feature = "nexus-android-jni") {
            8
        } else {
            0
        }
        | if cfg!(all(
            feature = "matter-android-journal",
            target_os = "android"
        )) {
            16
        } else {
            0
        }
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_create(
    mut env: JNIEnv,
    _class: JClass,
    runtimes: JObjectArray,
    library: JString,
    tokens: jint,
    execution: JString,
    options: JString,
) -> jlong {
    boundary(&mut env, |env| {
        let count = env
            .get_array_length(&runtimes)
            .map_err(|_| "Invalid runtimes")?;
        if !(1..=8).contains(&count) {
            return Err("Invalid runtime count".into());
        }
        let mut names = Vec::new();
        for index in 0..count {
            let name = JString::from(
                env.get_object_array_element(&runtimes, index)
                    .map_err(|_| "Invalid runtime")?,
            );
            names.push(text(env, &name, 64)?);
            env.delete_local_ref(name)
                .map_err(|_| "Runtime reference unavailable")?;
        }
        let library = optional_text(env, &library, 32768)?;
        let execution = optional_text(env, &execution, 256)?;
        let options = optional_text(env, &options, 16384)?;
        let tokens = u32::try_from(tokens).map_err(|_| "Invalid context limit")?;
        let id = interaction::interaction_create(names, library, tokens, execution, options)?;
        jlong::try_from(id).map_err(|_| {
            let _ = interaction::interaction_close_engine(id);
            "Native handle overflow".into()
        })
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_open(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    path: JString,
    prompt: JString,
    limit: jint,
    images: jboolean,
    audio: jboolean,
    sampling: JString,
    thinking: jboolean,
) -> jlong {
    boundary(&mut env, |env| {
        let path = text(env, &path, 32768)?;
        let prompt = optional_text(env, &prompt, 1_048_576)?;
        let sampling = optional_text(env, &sampling, 16384)?;
        let limit = u32::try_from(limit)
            .ok()
            .filter(|n| *n > 0)
            .ok_or("Invalid output limit")?;
        let id = interaction::interaction_open_sampled(
            handle(engine)?,
            path,
            prompt,
            limit,
            images != 0,
            audio != 0,
            sampling,
            thinking != 0,
        )?;
        jlong::try_from(id).map_err(|_| {
            let _ = interaction::interaction_close_session(id);
            "Native handle overflow".into()
        })
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_prepare(
    mut env: JNIEnv,
    _class: JClass,
    session: jlong,
) {
    boundary(&mut env, |_| {
        interaction::interaction_prepare(handle(session)?)
    });
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_cancel(
    mut env: JNIEnv,
    _class: JClass,
    session: jlong,
) {
    boundary(&mut env, |_| {
        interaction::interaction_cancel(handle(session)?)
    });
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_closeSession(
    mut env: JNIEnv,
    _class: JClass,
    session: jlong,
) {
    boundary(&mut env, |_| {
        interaction::interaction_close_session(handle(session)?)
    });
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_closeEngine(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
) {
    boundary(&mut env, |_| {
        interaction::interaction_close_engine(handle(engine)?)
    });
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_history(
    mut env: JNIEnv,
    _class: JClass,
    session: jlong,
) -> jstring {
    boundary(&mut env, |env| {
        let history = interaction::interaction_history(handle(session)?)?;
        Ok(env
            .new_string(history)
            .map_err(|_| "History encoding failed")?
            .into_raw())
    })
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_restore(
    mut env: JNIEnv,
    _class: JClass,
    session: jlong,
    history: JString,
) {
    boundary(&mut env, |env| {
        let history = text(env, &history, 20 * 1024 * 1024)?;
        interaction::interaction_restore(handle(session)?, history, None)
    });
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_stream(
    env: JNIEnv,
    _class: JClass,
    session: jlong,
    prompt: JString,
    image: JByteArray,
    audio: JByteArray,
    callback: JObject,
) {
    stream(env, session, prompt, image, audio, callback, false);
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_streamOrdered(
    env: JNIEnv,
    _class: JClass,
    session: jlong,
    prompt: JString,
    image: JByteArray,
    audio: JByteArray,
    image_before_text: jboolean,
    callback: JObject,
) {
    stream(
        env,
        session,
        prompt,
        image,
        audio,
        callback,
        image_before_text != 0,
    );
}

fn stream(
    mut env: JNIEnv,
    session: jlong,
    prompt: JString,
    image: JByteArray,
    audio: JByteArray,
    callback: JObject,
    image_before_text: bool,
) {
    boundary(&mut env, |env| {
        let session = handle(session)?;
        let mut parts = input_parts(env, &prompt, &image, &audio)?;
        if image_before_text && !image.is_null() {
            parts.swap(0, 1);
        }
        let input = crate::host_api::input::message(parts)?;
        if callback.is_null() {
            return Err("Event callback is required".into());
        }
        let owner = env
            .new_global_ref(callback)
            .map_err(|_| "Event callback unavailable")?;
        let vm = env.get_java_vm().map_err(|_| "Java VM unavailable")?;
        let failed = Arc::new(AtomicBool::new(false));
        let callback_failed = failed.clone();
        let result = crate::hosting::stream_message(
            session,
            &input,
            crate::session::KnowledgeUse::Disabled,
            Box::new(move |event| {
                if callback_failed.load(Ordering::Acquire) {
                    return false;
                }
                let accepted = (|| -> jni::errors::Result<bool> {
                    let mut env = vm.attach_current_thread()?;
                    let result = env.with_local_frame(8, |env| -> jni::errors::Result<bool> {
                        let kind = JObject::from(env.new_string(event.kind())?);
                        let content = match event.text() {
                            Some(text) => JObject::from(env.new_string(text)?),
                            None => JObject::null(),
                        };
                        env.call_method(
                            owner.as_obj(),
                            "onEvent",
                            "(Ljava/lang/String;Ljava/lang/String;)Z",
                            &[JValue::Object(&kind), JValue::Object(&content)],
                        )?
                        .z()
                    });
                    if result.is_err() {
                        let _ = env.exception_clear();
                    }
                    result
                })();
                match accepted {
                    Ok(value) => value,
                    Err(_) => {
                        callback_failed.store(true, Ordering::Release);
                        false
                    }
                }
            }),
        );
        if failed.load(Ordering::Acquire) {
            return Err("Host event callback failed".into());
        }
        result
    });
}

fn input_parts(
    env: &mut JNIEnv,
    prompt: &JString,
    image: &JByteArray,
    audio: &JByteArray,
) -> Result<Vec<InteractionInputPart>, String> {
    let mut parts = vec![InteractionInputPart {
        kind: InteractionInputKind::Text,
        text: Some(text(env, prompt, 1_048_576)?),
        bytes: vec![],
    }];
    if !image.is_null() {
        parts.push(InteractionInputPart {
            kind: InteractionInputKind::Image,
            text: None,
            bytes: media(env, image, 8 * 1024 * 1024)?,
        });
    }
    if !audio.is_null() {
        parts.push(InteractionInputPart {
            kind: InteractionInputKind::Audio,
            text: None,
            bytes: media(env, audio, 16 * 1024 * 1024)?,
        });
    }

    Ok(parts)
}

#[cfg(feature = "agent")]
#[path = "android_jni_agent.rs"]
mod agent;
#[cfg(all(feature = "knowledge-local", feature = "storage-qdrant"))]
#[path = "android_jni_semantic.rs"]
mod semantic;
#[cfg(feature = "storage-rusqlite")]
#[path = "android_jni_storage.rs"]
mod storage;
#[path = "android_jni_workflow.rs"]
mod workflow;

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_conversationCompaction(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
    enabled: jboolean,
) {
    boundary(&mut env, |_| {
        interaction::interaction_configure_compaction(handle(id)?, enabled != 0)
    });
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_conversationThinking(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
    enabled: jboolean,
) {
    boundary(&mut env, |_| {
        interaction::interaction_set_thinking(handle(id)?, enabled != 0)
    });
}

/// Lists artifacts through Core's verified installation registry.
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_modelsList(
    mut env: JNIEnv,
    _class: JClass,
    root: JString,
) -> jstring {
    boundary(&mut env, |env| {
        let root = text(env, &root, 32768)?;
        let models = omnix_core::installation::list(std::path::Path::new(&root))?;
        let result = serde_json::to_string(&models).map_err(|e| e.to_string())?;
        Ok(env
            .new_string(result)
            .map_err(|e| e.to_string())?
            .into_raw())
    })
}

/// Registers an existing artifact in place after Core validates its bytes and container.
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_modelsAdopt(
    mut env: JNIEnv,
    _class: JClass,
    root: JString,
    spec: JString,
    path: JString,
) -> jstring {
    boundary(&mut env, |env| {
        let root = text(env, &root, 32768)?;
        let spec = text(env, &spec, 16384)?;
        let path = text(env, &path, 32768)?;
        let spec = serde_json::from_str(&spec).map_err(|e| e.to_string())?;
        let model = omnix_core::installation::adopt_file(
            std::path::Path::new(&root),
            spec,
            std::path::Path::new(&path),
            &AtomicBool::new(false),
        )?;
        let result = serde_json::to_string(&model).map_err(|e| e.to_string())?;
        Ok(env
            .new_string(result)
            .map_err(|e| e.to_string())?
            .into_raw())
    })
}

/// Host-scheduled transfers use Core reservations and atomic verified publication.
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_modelsTransfer(
    mut env: JNIEnv,
    _class: JClass,
    root: JString,
    operation: JString,
    value: JString,
    host: JString,
) -> jstring {
    boundary(&mut env, |env| {
        let root = text(env, &root, 32768)?;
        let operation = text(env, &operation, 32)?;
        let value = text(env, &value, 16384)?;
        let host = optional_text(env, &host, 64)?;
        let root = std::path::Path::new(&root);
        let result = match operation.as_str() {
            "reserve" => {
                let spec = serde_json::from_str(&value).map_err(|e| e.to_string())?;
                let reservation = match host.as_deref() {
                    Some(host) => {
                        omnix_core::installation::reserve_transfer_for_host(root, spec, host)?
                    }
                    None => omnix_core::installation::reserve_transfer(root, spec)?,
                };
                serde_json::to_string(&reservation)
            }
            "pending" => serde_json::to_string(&match host.as_deref() {
                Some(host) => omnix_core::installation::pending_transfers_for_host(root, host)?,
                None => omnix_core::installation::pending_transfers(root)?,
            }),
            "complete" => serde_json::to_string(&omnix_core::installation::complete_transfer(
                root,
                &value,
                &AtomicBool::new(false),
            )?),
            _ => return Err("Unknown model transfer operation".into()),
        }
        .map_err(|e| e.to_string())?;
        Ok(env
            .new_string(result)
            .map_err(|e| e.to_string())?
            .into_raw())
    })
}
