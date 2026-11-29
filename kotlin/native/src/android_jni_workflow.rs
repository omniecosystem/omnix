// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
//! Include as android_jni::workflow. Uses the Agent ToolFuture transport unchanged.
use super::*;
use crate::workflow_hosting as host;

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_workflowAvailable(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    host::available() as jboolean
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_taskCommand(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
    command: JString,
) -> jstring {
    boundary(&mut env, |env| {
        let path = text(env, &path, 32768)?;
        let command = text(env, &command, 65536)?;
        let result = host::task_command(path, command)?;
        Ok(env
            .new_string(result)
            .map_err(|_| "Task response encoding failed")?
            .into_raw())
    })
}

fn open(
    env: &mut JNIEnv,
    path: JString,
    definition: JString,
    registration: JString,
    engine: jlong,
    callback: JObject,
    job: bool,
) -> Result<jlong, String> {
    #[cfg(feature = "workflow-local")]
    {
        let path = text(env, &path, 32768)?;
        let definition = text(env, &definition, if job { 128 } else { 1_048_576 })?;
        let registration = text(env, &registration, 262144)?;
        let engine = if engine == 0 {
            None
        } else {
            Some(handle(engine)?)
        };
        let execute = super::agent::tool_callback(env, callback)?;
        let id = if job {
            host::open_job(path, definition, registration, engine, execute)?
        } else {
            host::open(path, definition, registration, engine, execute)?
        };
        jlong::try_from(id).map_err(|_| {
            let _ = host::workflow_close(id);
            "Native handle overflow".into()
        })
    }
    #[cfg(not(feature = "workflow-local"))]
    {
        let _ = (env, path, definition, registration, engine, callback, job);
        Err("Native local Workflow is not selected".into())
    }
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_workflowOpen(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
    definition: JString,
    registration: JString,
    engine: jlong,
    callback: JObject,
) -> jlong {
    boundary(&mut env, |env| {
        open(env, path, definition, registration, engine, callback, false)
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_workflowOpenJob(
    mut env: JNIEnv,
    _class: JClass,
    path: JString,
    definition: JString,
    registration: JString,
    engine: jlong,
    callback: JObject,
) -> jlong {
    boundary(&mut env, |env| {
        open(env, path, definition, registration, engine, callback, true)
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_workflowRunNext(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
) -> jstring {
    boundary(&mut env, |env| {
        let result = host::workflow_run_next(handle(id)?)?;
        Ok(env
            .new_string(result)
            .map_err(|_| "Workflow response encoding failed")?
            .into_raw())
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_workflowRunUntilBlocked(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
) -> jstring {
    boundary(&mut env, |env| {
        let result = host::workflow_run_until_blocked(handle(id)?)?;
        Ok(env
            .new_string(result)
            .map_err(|_| "Workflow response encoding failed")?
            .into_raw())
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_workflowProgress(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
) -> jstring {
    boundary(&mut env, |env| {
        let result = host::workflow_progress(handle(id)?)?;
        Ok(env
            .new_string(result)
            .map_err(|_| "Workflow response encoding failed")?
            .into_raw())
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_workflowRecover(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
) -> jstring {
    boundary(&mut env, |env| {
        let result = host::workflow_recover(handle(id)?)?;
        Ok(env
            .new_string(result)
            .map_err(|_| "Workflow response encoding failed")?
            .into_raw())
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_workflowReconcile(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
    step: JString,
    succeeded: jboolean,
    evidence: JString,
) -> jstring {
    boundary(&mut env, |env| {
        let step = text(env, &step, 128)?;
        let evidence = text(env, &evidence, 65536)?;
        let result = host::workflow_reconcile(handle(id)?, step, succeeded != 0, evidence)?;
        Ok(env
            .new_string(result)
            .map_err(|_| "Workflow response encoding failed")?
            .into_raw())
    })
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_workflowCancel(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
) {
    boundary(&mut env, |_| host::workflow_cancel(handle(id)?));
}

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_NativeBindings_workflowClose(
    mut env: JNIEnv,
    _class: JClass,
    id: jlong,
) {
    boundary(&mut env, |_| host::workflow_close(handle(id)?));
}
