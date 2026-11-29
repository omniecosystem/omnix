// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::{boundary, media, text};
use crate::nexus::a2a::{
    node::{request_pairing, send_text_with_trusted_ca, stream_text_with_trusted_ca},
    paired_auth::SigningIdentity,
};
use jni::{
    objects::{JByteArray, JClass, JObject, JString, JValue},
    sys::{jboolean, jobjectArray, jstring, JNI_TRUE},
    JNIEnv,
};
use std::path::Path;

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Nexus networking unavailable".into())
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_nexusPair(
    mut env: JNIEnv,
    _class: JClass,
    directory: JString,
    origin: JString,
    invite: JString,
    ca_pem: JByteArray,
) -> jstring {
    boundary(&mut env, |env| {
        let directory = text(env, &directory, 32768)?;
        let path = Path::new(&directory);
        if !path.is_absolute() {
            return Err("Nexus identity directory must be an absolute path".into());
        }
        let origin = text(env, &origin, 2048)?;
        let invite = text(env, &invite, 64)?;
        let ca = media(env, &ca_pem, 16384)?;
        let status = runtime()?.block_on(request_pairing(path, &origin, &invite, &ca))?;
        env.new_string(format!("{}:{}", status.code, status.approved))
            .map(JString::into_raw)
            .map_err(|_| "Could not return Nexus pairing status".into())
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_nexusIdentity(
    mut env: JNIEnv,
    _class: JClass,
    directory: JString,
    create: jboolean,
) -> jstring {
    boundary(&mut env, |env| {
        let directory = text(env, &directory, 32768)?;
        let directory = Path::new(&directory);
        if !directory.is_absolute() {
            return Err("Nexus identity directory must be an absolute path".into());
        }
        let identity = if create == JNI_TRUE {
            SigningIdentity::create_in(directory)
        } else {
            SigningIdentity::load_from(directory)
        }
        .map_err(|_| "Nexus identity unavailable")?;
        env.new_string(identity.public_key_hex())
            .map(JString::into_raw)
            .map_err(|_| "Could not return Nexus public key".into())
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_nexusSendText(
    mut env: JNIEnv,
    _class: JClass,
    directory: JString,
    origin: JString,
    question: JString,
    ca_pem: JByteArray,
    callback: JObject,
) -> jobjectArray {
    boundary(&mut env, |env| {
        let directory = text(env, &directory, 32768)?;
        let directory = Path::new(&directory);
        if !directory.is_absolute() {
            return Err("Nexus identity directory must be an absolute path".into());
        }
        let origin = text(env, &origin, 2048)?;
        let question = text(env, &question, 512)?;
        let ca = media(env, &ca_pem, 16384)?;
        let runtime = runtime()?;
        let reply = if callback.is_null() {
            runtime.block_on(send_text_with_trusted_ca(
                directory, &origin, &question, &ca,
            ))?
        } else {
            let kind = env
                .new_string("delta")
                .map_err(|_| "Nexus callback unavailable")?;
            runtime.block_on(stream_text_with_trusted_ca(
                directory,
                &origin,
                &question,
                &ca,
                |delta| {
                    let Ok(value) = env.new_string(delta) else {
                        return false;
                    };
                    let accepted = env
                        .call_method(
                            &callback,
                            "onEvent",
                            "(Ljava/lang/String;Ljava/lang/String;)Z",
                            &[JValue::Object(&kind), JValue::Object(&value)],
                        )
                        .and_then(|result| result.z());
                    let _ = env.delete_local_ref(value);
                    accepted.unwrap_or(false)
                },
            ))?
        };
        // Slot zero is the optional task ID. Remaining entries are text parts.
        let length =
            i32::try_from(reply.texts.len() + 1).map_err(|_| "Nexus reply is too large")?;
        let parts = std::iter::once(reply.task_id).chain(reply.texts.into_iter().map(Some));
        let array = env
            .new_object_array(length, "java/lang/String", JString::default())
            .map_err(|_| "Could not allocate Nexus reply")?;
        for (index, part) in parts.enumerate() {
            if let Some(part) = part {
                let value = env
                    .new_string(part)
                    .map_err(|_| "Could not encode Nexus reply")?;
                env.set_object_array_element(&array, index as i32, &value)
                    .map_err(|_| "Could not return Nexus reply")?;
                env.delete_local_ref(value)
                    .map_err(|_| "Could not release Nexus reply reference")?;
            }
        }
        Ok(array.into_raw())
    })
}
