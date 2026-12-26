// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

struct Distribution {
    url: &'static str,
    sha256: &'static str,
    libraries: &'static str,
}

const APPLE_CPU: &str = "libLiteRtLm.dylib\nlibGemmaModelConstraintProvider.dylib";

fn distribution(target: &str) -> Option<Distribution> {
    let (url, sha256, libraries) = match target {
        "x86_64-pc-windows-msvc" => (
            "https://github.com/DenisovAV/flutter_gemma/releases/download/native-v0.17.1-a/litertlm-windows_x86_64.tar.gz",
            "e505e247b07313c05bbc957b7c33c82f6adb6c6c78eecae03a590319c7d049e2",
            include_str!("litertlm_windows_cpu.txt"),
        ),
        "aarch64-apple-darwin" => (
            "https://github.com/DenisovAV/flutter_edge_ai/releases/download/native-v0.18.0-h/litertlm-macos_arm64.tar.gz",
            "f95b27723324217f41a5b0b7aa04a24755e237f75b64ed37d852da8c249bfb67",
            APPLE_CPU,
        ),
        "aarch64-apple-ios" => (
            "https://github.com/DenisovAV/flutter_edge_ai/releases/download/native-v0.18.0-h/litertlm-ios_arm64.tar.gz",
            "5d673601ef4691da74adee13e09230969399f41f7983aab9e305014663faaed1",
            APPLE_CPU,
        ),
        "aarch64-apple-ios-sim" => (
            "https://github.com/DenisovAV/flutter_edge_ai/releases/download/native-v0.18.0-h/litertlm-ios_sim_arm64.tar.gz",
            "739ca01a86b369b6542dba29c7003d6a51374c356032cce8aa2633001365e3f5",
            APPLE_CPU,
        ),
        _ => return None,
    };
    Some(Distribution {
        url,
        sha256,
        libraries,
    })
}

mod native_staging;

pub fn prepare() -> Result<(), Box<dyn std::error::Error>> {
    for name in [
        "OMNIX_CORE_LITERTLM_ARCHIVE",
        "OMNIX_CORE_LITERTLM_HOST_PACKAGING",
        "OMNIX_CORE_LITERTLM_ANDROID_LIBRARY",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    println!("cargo:rerun-if-changed=build_support/litertlm_bundle.rs");
    println!("cargo:rerun-if-changed=build_support/litertlm_windows_cpu.txt");
    // Flutter's verified Native Assets hook owns installation for that host.
    // No inference-time downloads, and no download for excluded runtimes.
    if std::env::var_os("OMNIX_CORE_LITERTLM_HOST_PACKAGING").is_some() {
        return Ok(());
    }
    let target = std::env::var("TARGET")?;
    let Some(bundle) = distribution(&target) else {
        return Ok(());
    };
    let out = PathBuf::from(std::env::var_os("OUT_DIR").ok_or("OUT_DIR missing")?);
    let archive = out.join(format!("litertlm-{}.tar.gz", bundle.sha256));
    if let Some(local) = std::env::var_os("OMNIX_CORE_LITERTLM_ARCHIVE") {
        let local = PathBuf::from(local);
        verify(&local, bundle.sha256)?;
        println!("cargo:rerun-if-changed={}", local.display());
        fs::copy(local, &archive)?;
    } else if !archive.is_file() {
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(30))
            .timeout(Duration::from_secs(300))
            .build()?;
        let mut response = client.get(bundle.url).send()?.error_for_status()?;
        let temporary = out.join("litertlm.download");
        let result = (|| -> Result<(), Box<dyn std::error::Error>> {
            io::copy(&mut response, &mut fs::File::create(&temporary)?)?;
            verify(&temporary, bundle.sha256)?;
            fs::rename(&temporary, &archive)?;
            Ok(())
        })();
        if temporary.exists() {
            fs::remove_file(temporary)?;
        }
        result?;
    }
    verify(&archive, bundle.sha256)?;
    let extracted = out.join("litertlm");
    fs::create_dir_all(&extracted)?;
    // Extraction only occurs after the pinned digest
    // passes; no untrusted archive is passed to an external executable.
    if !Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&extracted)
        .status()?
        .success()
    {
        return Err("Cannot extract verified LiteRT-LM archive; tar is required".into());
    }
    if bundle
        .libraries
        .lines()
        .any(|name| !extracted.join(name).is_file())
    {
        return Err("LiteRT-LM archive is incomplete".into());
    }
    // OUT_DIR = <target>/<profile>/build/<package>/out, including --target.
    let profile = out
        .ancestors()
        .nth(3)
        .ok_or("Unexpected Cargo output layout")?;
    // iOS hosts must wrap and sign the staged libraries in their app bundle.
    let destinations = if target.starts_with("aarch64-apple-ios") {
        vec![profile.join("omnix-ios-runtime")]
    } else {
        vec![
            profile.to_path_buf(),
            profile.join("examples"),
            profile.join("deps"),
        ]
    };
    for destination in destinations {
        fs::create_dir_all(&destination)?;
        // Keep upstream names so native dependencies resolve beside the runtime.
        // This Cargo distribution contains CPU libraries only; GPU/NPU builds
        // require a separate compatible native distribution.
        for name in bundle.libraries.lines() {
            native_staging::stage_library(&extracted.join(name), &destination.join(name))?;
        }
    }
    Ok(())
}

fn verify(path: &Path, expected: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut file = fs::File::open(path)?;
    let mut digest = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    if format!("{:x}", digest.finalize()) != expected {
        return Err("LiteRT-LM checksum mismatch; refusing native delivery".into());
    }
    Ok(())
}
