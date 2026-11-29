//! Native bindings for durable, host-authorized Workflow execution.
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)] // Pointer contracts are in the C header.

use omnix_storage::WorkflowStore;
use omnix_workflow::{Executor, Journal, Outcome, Progress, Step, Workflow};
use serde_json::Value;
use std::{
    ffi::{c_char, c_void, CStr, CString},
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
};

struct SqliteJournal(WorkflowStore);

impl Journal for SqliteJournal {
    fn load(&mut self, id: &str) -> Result<Option<Progress>, String> {
        self.0.read(id)?.map(|value| parse(&value)).transpose()
    }

    fn save(&mut self, progress: &Progress) -> Result<(), String> {
        self.0.write(&progress.id, &encode(progress)?)
    }
}

pub struct WorkflowHandle(Workflow<SqliteJournal>);
pub struct StopToken(AtomicBool);

type Reply = unsafe extern "C" fn(context: *mut c_void, json: *const u8, size: usize) -> i32;
type Dispatch = unsafe extern "C" fn(
    context: *mut c_void,
    workflow: *const c_char,
    invocation: *const c_char,
    stop: *const StopToken,
    reply: Reply,
    reply_context: *mut c_void,
) -> i32;

struct Host {
    callback: Dispatch,
    context: *mut c_void,
    stop: *const StopToken,
}

unsafe extern "C" fn collect(context: *mut c_void, bytes: *const u8, size: usize) -> i32 {
    let response = unsafe { &mut *context.cast::<Option<Value>>() };
    if response.is_some() || bytes.is_null() || size == 0 || size > 1024 * 1024 {
        return -1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(bytes, size) };
    let Ok(value) = serde_json::from_slice(bytes) else {
        return -1;
    };
    *response = Some(value);
    0
}

impl Executor for Host {
    fn execute(&mut self, workflow: &str, step: &Step, _: &AtomicBool) -> Outcome {
        let Ok(workflow) = cstring(workflow.to_owned()) else {
            return Outcome::Interrupted;
        };
        let Ok(invocation) = encode(step).and_then(cstring) else {
            return Outcome::Interrupted;
        };
        let mut response: Option<Value> = None;
        let status = unsafe {
            (self.callback)(
                self.context,
                workflow.as_ptr(),
                invocation.as_ptr(),
                self.stop,
                collect,
                (&mut response as *mut Option<Value>).cast(),
            )
        };
        match (status, response) {
            (0, Some(value)) => Outcome::Succeeded(value),
            (1, Some(value)) => Outcome::Failed(value),
            _ => Outcome::Interrupted,
        }
    }
}

fn parse<T: serde::de::DeserializeOwned>(value: &str) -> Result<T, String> {
    if value.len() > 1024 * 1024 {
        return Err("Workflow JSON exceeds the size limit".into());
    }
    serde_json::from_str(value).map_err(|error| error.to_string())
}

fn encode(value: &impl serde::Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(|error| error.to_string())
}

fn cstring(value: String) -> Result<CString, String> {
    CString::new(value).map_err(|_| "Unexpected NUL in workflow output".into())
}

unsafe fn utf8<'a>(value: *const c_char) -> Result<&'a str, String> {
    if value.is_null() {
        return Err("Missing UTF-8 argument".into());
    }
    unsafe { CStr::from_ptr(value) }
        .to_str()
        .map_err(|_| "Invalid UTF-8 argument".into())
}

fn run<T>(
    error: *mut *mut c_char,
    fallback: T,
    operation: impl FnOnce() -> Result<T, String>,
) -> T {
    let result = catch_unwind(AssertUnwindSafe(operation))
        .unwrap_or_else(|_| Err("Workflow operation failed".into()));
    if let Some(error) = unsafe { error.as_mut() } {
        *error = result
            .as_ref()
            .err()
            .and_then(|message| CString::new(message.as_str()).ok())
            .map_or(null_mut(), CString::into_raw);
    }
    result.unwrap_or(fallback)
}

unsafe fn workflow<'a>(
    handle: *mut WorkflowHandle,
) -> Result<&'a mut Workflow<SqliteJournal>, String> {
    unsafe { handle.as_mut() }
        .map(|handle| &mut handle.0)
        .ok_or_else(|| "Missing workflow".into())
}

#[no_mangle]
pub unsafe extern "C" fn omnix_workflow_open(
    path: *const c_char,
    definition: *const c_char,
    error: *mut *mut c_char,
) -> *mut WorkflowHandle {
    run(error, null_mut(), || {
        let definition: Progress = parse(unsafe { utf8(definition)? })?;
        definition.validate()?;
        let store = WorkflowStore::open(Path::new(unsafe { utf8(path)? }))?;
        Workflow::open(SqliteJournal(store), definition)
            .map(|workflow| Box::into_raw(Box::new(WorkflowHandle(workflow))))
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_workflow_close(handle: *mut WorkflowHandle) {
    if !handle.is_null() {
        drop(unsafe { Box::from_raw(handle) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_workflow_snapshot(
    handle: *mut WorkflowHandle,
    error: *mut *mut c_char,
) -> *mut c_char {
    run(error, null_mut(), || {
        Ok(cstring(encode(unsafe { workflow(handle)? }.progress())?)?.into_raw())
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_workflow_recover(
    handle: *mut WorkflowHandle,
    error: *mut *mut c_char,
) -> i32 {
    run(error, -1, || {
        unsafe { workflow(handle)? }.recover()?;
        Ok(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_workflow_cancel(
    handle: *mut WorkflowHandle,
    error: *mut *mut c_char,
) -> i32 {
    run(error, -1, || {
        unsafe { workflow(handle)? }.cancel()?;
        Ok(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_workflow_reconcile(
    handle: *mut WorkflowHandle,
    step_id: *const c_char,
    status: i32,
    result: *const c_char,
    error: *mut *mut c_char,
) -> i32 {
    run(error, -1, || {
        let value = parse(unsafe { utf8(result)? })?;
        let outcome = match status {
            0 => Outcome::Succeeded(value),
            1 => Outcome::Failed(value),
            _ => return Err("Invalid reconciliation status".into()),
        };
        unsafe { workflow(handle)? }.reconcile(unsafe { utf8(step_id)? }, outcome)?;
        Ok(0)
    })
}

#[no_mangle]
pub unsafe extern "C" fn omnix_workflow_run_next(
    handle: *mut WorkflowHandle,
    dispatch: Option<Dispatch>,
    context: *mut c_void,
    stop: *const StopToken,
    error: *mut *mut c_char,
) -> i32 {
    run(error, -1, || {
        let cancel = &unsafe { stop.as_ref() }.ok_or("Missing stop token")?.0;
        let mut host = Host {
            callback: dispatch.ok_or("Missing workflow executor")?,
            context,
            stop,
        };
        Ok(i32::from(
            unsafe { workflow(handle)? }.run_next(&mut host, cancel)?,
        ))
    })
}

#[no_mangle]
pub extern "C" fn omnix_workflow_stop_new() -> *mut StopToken {
    Box::into_raw(Box::new(StopToken(AtomicBool::new(false))))
}

#[no_mangle]
pub unsafe extern "C" fn omnix_workflow_stop_request(stop: *const StopToken) {
    if let Some(stop) = unsafe { stop.as_ref() } {
        stop.0.store(true, Ordering::Release);
    }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_workflow_stop_requested(stop: *const StopToken) -> i32 {
    i32::from(unsafe { stop.as_ref() }.is_some_and(|stop| stop.0.load(Ordering::Acquire)))
}

#[no_mangle]
pub unsafe extern "C" fn omnix_workflow_stop_free(stop: *mut StopToken) {
    if !stop.is_null() {
        drop(unsafe { Box::from_raw(stop) });
    }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_workflow_string_free(value: *mut c_char) {
    if !value.is_null() {
        drop(unsafe { CString::from_raw(value) });
    }
}
