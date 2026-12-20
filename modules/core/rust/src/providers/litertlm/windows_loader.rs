// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Windows GPU components must be registered before loading LiteRT-LM.

use super::{failure, library_error, resident_library, CoreError};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

fn companion_paths(runtime: &Path) -> Result<Vec<PathBuf>, CoreError> {
    let directory = runtime
        .parent()
        .ok_or_else(|| failure("native-library-directory"))?;
    let base = ["libLiteRt.dll", "LiteRt.dll"]
        .into_iter()
        .map(|name| directory.join(name))
        .find(|path| path.is_file());
    // Prefer the pinned bundle's name; older bundles use the unprefixed alias.
    let mut paths: Vec<_> = base.into_iter().collect();
    for name in [
        "libLiteRtTopKWebGpuSampler.dll",
        "libLiteRtWebGpuAccelerator.dll",
    ] {
        let path = directory.join(name);
        if path.is_file() {
            paths.push(path);
        }
    }
    // Older monolithic and CPU-only bundles need not ship GPU companions.
    Ok(paths)
}

pub(super) unsafe fn preload(runtime: &Path) -> Result<(), CoreError> {
    static LIBRARIES: OnceLock<Mutex<BTreeMap<PathBuf, Arc<Vec<libloading::Library>>>>> =
        OnceLock::new();
    resident_library(LIBRARIES.get_or_init(Default::default), runtime, || {
        companion_paths(runtime)?
            .into_iter()
            .map(|path| {
                // Absolute sibling paths only; exclude the working directory from
                // dependency lookup. Keep registrations mapped for process lifetime,
                // including between engine closes and subsequent session creation.
                libloading::os::windows::Library::load_with_flags(&path, 0x00000100 | 0x00001000)
                    .map(Into::into)
                    .map_err(library_error)
            })
            .collect()
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn companions_are_ordered_and_restricted_to_runtime_directory() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory =
            std::env::temp_dir().join(format!("omnix-loader-{}-{stamp}", std::process::id()));
        std::fs::create_dir(&directory).unwrap();
        let runtime = directory.join("LiteRtLm.dll");
        assert!(companion_paths(&runtime).unwrap().is_empty());
        let names = [
            "libLiteRt.dll",
            "libLiteRtTopKWebGpuSampler.dll",
            "libLiteRtWebGpuAccelerator.dll",
        ];
        for name in names.iter().rev() {
            std::fs::write(directory.join(name), []).unwrap();
        }
        assert_eq!(
            companion_paths(&runtime).unwrap(),
            names.map(|name| directory.join(name))
        );
        std::fs::rename(
            directory.join("libLiteRt.dll"),
            directory.join("LiteRt.dll"),
        )
        .unwrap();
        assert_eq!(
            companion_paths(&runtime).unwrap()[0],
            directory.join("LiteRt.dll")
        );
        std::fs::write(directory.join("libLiteRt.dll"), []).unwrap();
        assert_eq!(
            companion_paths(&runtime).unwrap()[0],
            directory.join("libLiteRt.dll")
        );
        std::fs::remove_dir_all(&directory).unwrap();
    }
}
