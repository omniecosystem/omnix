//! Synchronous SQLite boundary. Only the owning caller can close a handle.
use super::{boundary, utf8};
use omnix_storage::{RelationalStore, SqlError};
use std::{
    ffi::{c_char, CString},
    path::Path,
    ptr::null_mut,
};

pub struct Sqlite(RelationalStore);

fn status(error: &SqlError) -> i32 {
    match error {
        SqlError::Invalid(_) | SqlError::Wire(_) => -2,
        SqlError::RowLimitExceeded => -3,
        SqlError::Database(_) => -4,
        SqlError::Io(_) => -5,
        _ => -1,
    }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_sqlite_open(
    path: *const c_char,
    read_only: i32,
    out: *mut *mut Sqlite,
    error: *mut *mut c_char,
) -> i32 {
    let work = || {
        if out.is_null() {
            return Err(SqlError::Invalid("Missing database output"));
        }
        unsafe { out.write(null_mut()) };
        let path = Path::new(unsafe { utf8(path) }.map_err(SqlError::Wire)?);
        let db = match read_only {
            0 => RelationalStore::open(path)?,
            1 => RelationalStore::open_read_only(path)?,
            _ => return Err(SqlError::Invalid("Invalid access mode")),
        };
        unsafe { out.write(Box::into_raw(Box::new(Sqlite(db)))) };
        Ok(())
    };
    unsafe { boundary(error, status, work) }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_sqlite_request(
    handle: *mut Sqlite,
    operation: *const c_char,
    payload: *const c_char,
    out: *mut *mut c_char,
    error: *mut *mut c_char,
) -> i32 {
    let work = || {
        if out.is_null() {
            return Err(SqlError::Invalid("Missing result output"));
        }
        unsafe { out.write(null_mut()) };
        let db = unsafe { handle.as_mut() }.ok_or(SqlError::Invalid("Missing database"))?;
        let operation = unsafe { utf8(operation) }.map_err(SqlError::Wire)?;
        let payload = unsafe { utf8(payload) }.map_err(SqlError::Wire)?;
        let result = db.0.request_sql(operation, payload)?;
        let text = CString::new(result).map_err(|_| SqlError::Invalid("Invalid result"))?;
        unsafe { out.write(text.into_raw()) };
        Ok(())
    };
    unsafe { boundary(error, status, work) }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_sqlite_close(handle: *mut Sqlite, error: *mut *mut c_char) -> i32 {
    let work = || {
        if handle.is_null() {
            return Ok(());
        }
        unsafe { Box::from_raw(handle) }.0.close()
    };
    unsafe { boundary(error, status, work) }
}

#[no_mangle]
pub unsafe extern "C" fn omnix_sqlite_free(text: *mut c_char) {
    unsafe { super::omnix_storage_error_free(text) }
}
