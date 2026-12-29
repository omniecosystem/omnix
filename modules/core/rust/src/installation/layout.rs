// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::ModelSpec;
use sha2::{Digest, Sha256};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

impl ModelSpec {
    fn legacy_key(&self) -> String {
        format!("{}-{}-{}", self.sha256, self.role, self.filename)
    }

    // A short path component for validated ASCII filenames. The manifest
    // remains authoritative, including when two keys share a digest prefix.
    pub(super) fn key(&self) -> String {
        let stem = self
            .filename
            .rsplit_once('.')
            .map_or(self.filename.as_str(), |(s, _)| s);
        let label = &stem[..stem.len().min(24)];
        let digest = format!("{:x}", Sha256::digest(self.legacy_key()));
        format!("{label}-{}", &digest[..16])
    }

    // Never relocate a model behind the host's back. Saved paths can also
    // be in use by a running inference session or a previous SDK version.
    pub(super) fn directory(&self, root: &Path) -> Result<PathBuf, String> {
        let compact = root.join(self.key());
        let legacy = root.join(self.legacy_key());
        if !occupied(&legacy)? {
            return Ok(compact);
        }
        if occupied(&compact)? {
            return Err("Conflicting installation directories".into());
        }
        Ok(legacy)
    }
}

pub(super) fn occupied(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err("Cannot inspect installation directory".into()),
    }
}
