//! Trusted native-host SQLite entry point shared by Android and Flutter hosts.
use jni::{
    objects::{JClass, JString},
    sys::jstring,
    JNIEnv,
};
use omnix_storage::RelationalStore;
use std::path::Path;

#[no_mangle]
pub extern "system" fn Java_xyz_omniecosystem_omnix_storage_NativeSqlite_request(
    mut env: JNIEnv,
    _: JClass,
    path: JString,
    operation: JString,
    payload: JString,
) -> jstring {
    let result =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<String, ()> {
            let path: String = env.get_string(&path).map_err(|_| ())?.into();
            let operation: String = env.get_string(&operation).map_err(|_| ())?.into();
            let payload: String = env.get_string(&payload).map_err(|_| ())?.into();
            if path.len() > 4096
                || payload.len() > 1_048_576
                || !matches!(
                    operation.as_str(),
                    "batch"
                        | "query"
                        | "memory-init"
                        | "memory-project"
                        | "memory-neighborhood"
                        | "memory-delete"
                        | "memory-index"
                )
            {
                return Err(());
            }
            let mut store = RelationalStore::open(Path::new(&path)).map_err(|_| ())?;
            let output = store.request(&operation, &payload).map_err(|_| ())?;
            store.close().map_err(|_| ())?;
            Ok(output)
        }));
    match result {
        Ok(Ok(output)) => env
            .new_string(output)
            .map(|s| s.into_raw())
            .unwrap_or(std::ptr::null_mut()),
        _ => {
            // Never put SQL, parameters or private records in Java exceptions.
            let _ = env.throw_new(
                "java/lang/IllegalStateException",
                "Native SQLite request failed",
            );
            std::ptr::null_mut()
        }
    }
}
