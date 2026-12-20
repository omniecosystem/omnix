// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use std::path::Path;
type ArtifactIdentity = (std::path::PathBuf, u64, Option<std::time::SystemTime>);
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct LoadKey {
    model: ArtifactIdentity,
    runtime: Option<ArtifactIdentity>,
    context: u32,
    media: (bool, bool),
    cache: Option<std::path::PathBuf>,
}
fn artifact(path: &Path) -> Result<ArtifactIdentity, String> {
    if !path.is_absolute() || !path.is_file() {
        return Err("An existing absolute artifact path is required".into());
    }
    let path = path
        .canonicalize()
        .map_err(|_| "Artifact identity unavailable")?;
    let metadata = path
        .metadata()
        .map_err(|_| "Artifact identity unavailable")?;
    Ok((path, metadata.len(), metadata.modified().ok()))
}
pub(super) fn load_key(
    model: &Path,
    runtime: Option<&Path>,
    context: u32,
    images: bool,
    audio: bool,
    cache: Option<&Path>,
) -> Result<LoadKey, String> {
    let cache = cache
        .map(|value| {
            let path = std::path::Path::new(value);
            if !path.is_absolute() || !path.is_dir() {
                return Err("Cache directory must exist and be absolute");
            }
            path.canonicalize()
                .map_err(|_| "Cache identity unavailable")
        })
        .transpose()?;
    Ok(LoadKey {
        model: artifact(model)?,
        runtime: runtime.map(artifact).transpose()?,
        context,
        media: (images, audio),
        cache,
    })
}
#[cfg(test)]
mod ownership_key_tests {
    use super::*;
    #[test]
    fn all_current_engine_settings_participate_in_shared_identity() {
        let file = std::env::current_exe().unwrap();
        let path = file.as_path();
        let key = load_key(path, Some(path), 1024, false, false, None).unwrap();
        assert_eq!(
            key,
            load_key(path, Some(path), 1024, false, false, None).unwrap()
        );
        assert_ne!(
            key,
            load_key(path, Some(path), 2048, false, false, None).unwrap()
        );
        assert_ne!(
            key,
            load_key(path, Some(path), 1024, true, false, None).unwrap()
        );
        assert_ne!(
            key,
            load_key(path, Some(path), 1024, false, true, None).unwrap()
        );
        assert_ne!(key, load_key(path, None, 1024, false, false, None).unwrap());
        assert_ne!(
            key,
            load_key(path, Some(path), 1024, false, false, file.parent()).unwrap()
        );
        assert!(load_key(Path::new("relative"), None, 1024, false, false, None).is_err());
        assert!(load_key(
            path,
            Some(path),
            1024,
            false,
            false,
            Some(Path::new("relative"))
        )
        .is_err());
    }
}
