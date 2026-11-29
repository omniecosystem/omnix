// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
use super::*;
use jni::{objects::GlobalRef, JavaVM};
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};

pub(super) struct ToolFuture {
    vm: Arc<JavaVM>,
    future: Result<GlobalRef, String>,
    request_id: String,
}
impl Future for ToolFuture {
    type Output = String;
    fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<String> {
        let result = (|| -> Result<Option<String>, String> {
            let future = self.future.as_ref().map_err(Clone::clone)?;
            let mut env = self
                .vm
                .attach_current_thread()
                .map_err(|_| "Host VM unavailable")?;
            let result = env.with_local_frame(8, |env| -> jni::errors::Result<Option<String>> {
                if !env
                    .call_method(future.as_obj(), "isDone", "()Z", &[])?
                    .z()?
                {
                    return Ok(None);
                }
                let value = env
                    .call_method(
                        future.as_obj(),
                        "getNow",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        &[JValue::Object(&JObject::null())],
                    )?
                    .l()?;
                let value = JString::from(value);
                let raw: String = env.get_string(&value)?.into();
                Ok(Some(raw))
            });
            if result.is_err() {
                let _ = env.exception_clear();
            }
            result.map_err(|_| "Host tool callback failed".into())
        })();
        match result {
            Ok(Some(raw)) => Poll::Ready(raw),
            Ok(None) => Poll::Pending,
            Err(error) => Poll::Ready(serde_json::json!({"requestId":self.request_id,"result":{"status":"failed","reason":error}}).to_string()),
        }
    }
}

pub(super) fn tool_callback(
    env: &mut JNIEnv,
    callback: JObject,
) -> Result<impl Fn(String) -> ToolFuture, String> {
    if callback.is_null() {
        return Err("Host tool callback required".into());
    }
    let owner = env
        .new_global_ref(callback)
        .map_err(|_| "Host tool callback unavailable")?;
    let vm = Arc::new(env.get_java_vm().map_err(|_| "Host VM unavailable")?);
    Ok(move |request: String| {
        let request_id = serde_json::from_str::<serde_json::Value>(&request)
            .ok()
            .and_then(|v| v["requestId"].as_str().map(str::to_owned))
            .unwrap_or_default();
        let future = (|| -> Result<GlobalRef, String> {
            let mut env = vm
                .attach_current_thread()
                .map_err(|_| "Host VM unavailable")?;
            let result = env.with_local_frame(8, |env| -> jni::errors::Result<GlobalRef> {
                let request = JObject::from(env.new_string(request)?);
                let future = env
                    .call_method(
                        owner.as_obj(),
                        "onTool",
                        "(Ljava/lang/String;)Ljava/util/concurrent/CompletableFuture;",
                        &[JValue::Object(&request)],
                    )?
                    .l()?;
                env.new_global_ref(future)
            });
            if result.is_err() {
                let _ = env.exception_clear();
            }
            result.map_err(|_| "Host tool dispatch failed".into())
        })();
        ToolFuture {
            vm: vm.clone(),
            future,
            request_id,
        }
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_openAgent(
    mut env: JNIEnv,
    _class: JClass,
    engine: jlong,
    path: JString,
    prompt: JString,
    limit: jint,
    sampling: JString,
    thinking: jboolean,
    registration: JString,
    callback: JObject,
) -> jlong {
    boundary(&mut env, |env| {
        let engine = handle(engine)?;
        let path = text(env, &path, 32768)?;
        let prompt = optional_text(env, &prompt, 1_048_576)?;
        let sampling = optional_text(env, &sampling, 16384)?;
        let registration = text(env, &registration, 262144)?;
        let limit = u32::try_from(limit)
            .ok()
            .filter(|n| *n > 0)
            .ok_or("Invalid output limit")?;
        let id = crate::agent_hosting::open(
            engine,
            path,
            prompt,
            limit,
            sampling,
            thinking != 0,
            registration,
            tool_callback(env, callback)?,
        )?;
        jlong::try_from(id).map_err(|_| {
            let _ = crate::host_api::agent::agent_close(id);
            "Native handle overflow".into()
        })
    })
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_prepareAgent(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
) {
    boundary(&mut env, |_| {
        crate::host_api::agent::agent_prepare(handle(id)?)
    });
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_cancelAgent(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
) {
    boundary(&mut env, |_| {
        crate::host_api::agent::agent_cancel(handle(id)?)
    });
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_closeAgent(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
) {
    boundary(&mut env, |_| {
        crate::host_api::agent::agent_close(handle(id)?)
    });
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_agentCheckpoint(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
    snapshot: JString,
) -> jstring {
    boundary(&mut env, |env| {
        let snapshot = optional_text(env, &snapshot, 20 * 1024 * 1024)?;
        let value = crate::host_api::agent::agent_checkpoint(handle(id)?, snapshot, None)?;
        Ok(env
            .new_string(value)
            .map_err(|_| "Checkpoint encoding failed")?
            .into_raw())
    })
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_agentCompaction(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
    enabled: jboolean,
) {
    boundary(&mut env, |_| {
        crate::host_api::agent::agent_configure_compaction(handle(id)?, enabled != 0)
    });
}
#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_streamAgent(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
    prompt: JString,
    image: JByteArray,
    audio: JByteArray,
    image_before_text: jboolean,
    callback: JObject,
) {
    boundary(&mut env, |env| {
        let id = handle(id)?;
        let mut parts = input_parts(env, &prompt, &image, &audio)?;
        if image_before_text != 0 && !image.is_null() {
            parts.swap(0, 1);
        }
        if callback.is_null() {
            return Err("Agent event callback required".into());
        }
        let owner = env
            .new_global_ref(callback)
            .map_err(|_| "Agent callback unavailable")?;
        let vm = env.get_java_vm().map_err(|_| "Host VM unavailable")?;
        let failed = Arc::new(AtomicBool::new(false));
        let callback_failed = failed.clone();
        let result = crate::agent_hosting::stream(id, parts, move |event| {
            if callback_failed.load(Ordering::Acquire) {
                return false;
            }
            let accepted = (|| -> jni::errors::Result<bool> {
                let mut env = vm.attach_current_thread()?;
                let result = env.with_local_frame(8, |env| -> jni::errors::Result<bool> {
                    let value = JObject::from(env.new_string(event)?);
                    env.call_method(
                        owner.as_obj(),
                        "onAgentEvent",
                        "(Ljava/lang/String;)Z",
                        &[JValue::Object(&value)],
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
        });
        if failed.load(Ordering::Acquire) {
            return Err("Agent event callback failed".into());
        }
        result
    });
}
