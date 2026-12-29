// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::*;
fn fixture() -> (Staging, PathBuf, ModelSpec) {
    let root = Staging(std::env::temp_dir().join(format!(
        "omnix-install-test-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )));
    fs::create_dir_all(&root.0).unwrap();
    let source = root.0.join("source.litertlm");
    fs::write(&source, b"LITERTLMfixture").unwrap();
    let spec = ModelSpec {
        filename: "test.litertlm".into(),
        sha256: format!("{:x}", Sha256::digest(b"LITERTLMfixture")),
        bytes: 15,
        role: "chat".into(),
    };
    (root, source, spec)
}
#[test]
fn removal_deletes_only_owned_artifacts_and_preserves_adopted_source() {
    let (root, source, spec) = fixture();
    let store = root.0.join("models");
    let cancel = AtomicBool::new(false);
    adopt_file(&store, spec.clone(), &source, &cancel).unwrap();
    assert!(remove(&store, spec.clone()).unwrap().is_some());
    assert!(source.exists());
    assert!(list(&store).unwrap().is_empty());
    let record = install(
        &store,
        spec.clone(),
        source.to_str().unwrap(),
        false,
        None,
        &cancel,
        |_| {},
    )
    .unwrap();
    assert!(remove(&store, spec).unwrap().is_none());
    assert!(!Path::new(&record.path).exists());
    assert!(source.exists());
}
#[test]
fn adoption_verifies_without_copying_and_survives_restart() {
    let (root, source, spec) = fixture();
    let store = root.0.join("models");
    let cancel = AtomicBool::new(false);
    let record = adopt_file(&store, spec.clone(), &source, &cancel).unwrap();
    assert_eq!(Path::new(&record.path), source.canonicalize().unwrap());
    assert!(!store.join(spec.key()).join(&spec.filename).exists());
    assert_eq!(list(&store).unwrap()[0].path, record.path);
    assert_eq!(
        adopt_file(&store, spec, &source, &cancel).unwrap().path,
        record.path
    );
    assert_eq!(fs::read(&source).unwrap(), b"LITERTLMfixture");
    fs::remove_file(&source).unwrap();
    assert!(list(&store).unwrap().is_empty());
}
#[test]
fn adoption_rejects_corruption_cancellation_and_identity_conflicts() {
    let (root, source, spec) = fixture();
    let store = root.0.join("models");
    let mut bad = spec.clone();
    bad.sha256 = "0".repeat(64);
    assert!(adopt_file(&store, bad, &source, &AtomicBool::new(false)).is_err());
    assert!(adopt_file(&store, spec.clone(), &source, &AtomicBool::new(true)).is_err());
    assert!(adopt_file(
        &store,
        spec.clone(),
        Path::new("relative"),
        &AtomicBool::new(false)
    )
    .is_err());
    assert!(!store.exists());
    let installed = install(
        &store,
        spec.clone(),
        source.to_str().unwrap(),
        false,
        None,
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap();
    assert!(adopt_file(&store, spec, &source, &AtomicBool::new(false)).is_err());
    assert_eq!(list(&store).unwrap()[0].path, installed.path);
    assert!(source.exists());
}
#[test]
fn platform_transfer_recovers_and_publishes_without_copy() {
    let (root, source, spec) = fixture();
    let store = root.0.join("models");
    let transfer = reserve_transfer(&store, spec.clone()).unwrap();
    fs::write(&transfer.path, fs::read(&source).unwrap()).unwrap();
    assert!(list(&store).unwrap().is_empty());
    assert_eq!(pending_transfers(&store).unwrap()[0].id, transfer.id);
    let installed = complete_transfer(&store, &transfer.id, &AtomicBool::new(false)).unwrap();
    assert!(!Path::new(&transfer.path).exists());
    assert!(source.exists());
    assert_eq!(fs::read(installed.path).unwrap(), b"LITERTLMfixture");
    assert!(pending_transfers(&store).unwrap().is_empty());
    assert_eq!(list(&store).unwrap().len(), 1);
    assert!(reserve_transfer(&store, spec).is_err());
}
#[test]
fn platform_failure_preserves_partial_and_never_installs() {
    let (root, _, spec) = fixture();
    let store = root.0.join("models");
    let transfer = reserve_transfer(&store, spec).unwrap();
    fs::write(&transfer.path, b"partial").unwrap();
    assert!(complete_transfer(&store, &transfer.id, &AtomicBool::new(false)).is_err());
    assert_eq!(fs::read(&transfer.path).unwrap(), b"partial");
    fs::write(&transfer.path, b"LITERTLMcorrupt").unwrap();
    assert!(complete_transfer(&store, &transfer.id, &AtomicBool::new(false)).is_err());
    fs::write(&transfer.path, b"LITERTLMfixture").unwrap();
    assert!(complete_transfer(&store, &transfer.id, &AtomicBool::new(true)).is_err());
    assert!(Path::new(&transfer.path).exists());
    assert!(list(&store).unwrap().is_empty());
    assert!(complete_transfer(&store, "../escape", &AtomicBool::new(false)).is_err());
}
#[test]
fn publication_conflict_preserves_other_reservation() {
    let (root, _, spec) = fixture();
    let store = root.0.join("models");
    let first = reserve_transfer(&store, spec.clone()).unwrap();
    let second = reserve_transfer(&store, spec).unwrap();
    fs::write(&first.path, b"LITERTLMfixture").unwrap();
    fs::write(&second.path, b"LITERTLMfixture").unwrap();
    complete_transfer(&store, &first.id, &AtomicBool::new(false)).unwrap();
    assert!(complete_transfer(&store, &second.id, &AtomicBool::new(false)).is_err());
    assert!(Path::new(&second.path).exists());
    assert_eq!(list(&store).unwrap().len(), 1);
    assert_eq!(pending_transfers(&store).unwrap().len(), 1);
}
#[test]
fn import_persists_and_reuses_verified_file() {
    let (root, source, spec) = fixture();
    let store = root.0.join("models");
    let cancel = AtomicBool::new(false);
    let record = install(
        &store,
        spec.clone(),
        source.to_str().unwrap(),
        false,
        None,
        &cancel,
        |_| {},
    )
    .unwrap();
    assert!(source.exists());
    assert_eq!(list(&store).unwrap().len(), 1);
    assert_eq!(
        install(&store, spec, "unused", false, None, &cancel, |_| {})
            .unwrap()
            .path,
        record.path
    );
}
#[test]
fn failures_never_publish_or_remove_source() {
    let (root, source, mut spec) = fixture();
    let store = root.0.join("models");
    spec.sha256 = "0".repeat(64);
    assert!(install(
        &store,
        spec,
        source.to_str().unwrap(),
        false,
        None,
        &AtomicBool::new(false),
        |_| {}
    )
    .is_err());
    assert!(source.exists());
    assert!(list(&store).unwrap().is_empty());
    assert_eq!(fs::read_dir(&store).unwrap().count(), 0);
}
#[test]
fn cancellation_cleans_only_its_staging() {
    let (root, source, spec) = fixture();
    let store = root.0.join("models");
    let cancel = AtomicBool::new(false);
    assert!(install(
        &store,
        spec,
        source.to_str().unwrap(),
        false,
        None,
        &cancel,
        |_| {
            cancel.store(true, Ordering::Release);
        }
    )
    .is_err());
    assert!(source.exists());
    assert!(list(&store).unwrap().is_empty());
}
#[test]
fn traversal_and_bad_container_rejected() {
    let (root, source, mut spec) = fixture();
    spec.filename = "../test.litertlm".into();
    assert!(spec.validate().is_err());
    spec.filename = "test.gguf".into();
    assert!(install(
        &root.0.join("models"),
        spec,
        source.to_str().unwrap(),
        false,
        None,
        &AtomicBool::new(false),
        |_| {}
    )
    .is_err());
}
#[test]
fn insecure_network_source_rejected_without_request() {
    let (root, _, spec) = fixture();
    assert!(install(
        &root.0.join("models"),
        spec,
        "http://example.invalid/model",
        true,
        None,
        &AtomicBool::new(false),
        |_| {}
    )
    .unwrap_err()
    .contains("HTTPS"));
}
#[test]
fn truncated_import_is_never_listed() {
    let (root, source, mut spec) = fixture();
    spec.bytes += 1;
    let store = root.0.join("models");
    assert!(install(
        &store,
        spec,
        source.to_str().unwrap(),
        false,
        None,
        &AtomicBool::new(false),
        |_| {}
    )
    .is_err());
    assert!(list(&store).unwrap().is_empty());
}
#[test]
fn same_size_corruption_fails_reuse_without_overwrite() {
    let (root, source, spec) = fixture();
    let store = root.0.join("models");
    let cancel = AtomicBool::new(false);
    let record = install(
        &store,
        spec.clone(),
        source.to_str().unwrap(),
        false,
        None,
        &cancel,
        |_| {},
    )
    .unwrap();
    fs::write(&record.path, b"LITERTLMcorrupt").unwrap();
    assert!(install(
        &store,
        spec,
        source.to_str().unwrap(),
        false,
        None,
        &cancel,
        |_| {}
    )
    .is_err());
    assert_eq!(fs::read(&record.path).unwrap(), b"LITERTLMcorrupt");
}
#[test]
fn abandoned_staging_and_relative_roots_are_not_ready() {
    let (root, _, _) = fixture();
    fs::create_dir(root.0.join(".install-abandoned")).unwrap();
    assert!(list(&root.0).unwrap().is_empty());
    assert!(list(Path::new("relative-model-store")).is_err());
}
#[test]
fn host_reservations_are_isolated_from_legacy_recovery_and_publish_atomically() {
    let (root, source, spec) = fixture();
    let legacy = reserve_transfer(&root.0, spec.clone()).unwrap();
    let native = reserve_transfer_for_host(&root.0, spec.clone(), "android-worker").unwrap();
    assert_eq!(
        pending_transfers(&root.0)
            .unwrap()
            .iter()
            .map(|r| &r.id)
            .collect::<Vec<_>>(),
        vec![&legacy.id]
    );
    assert_eq!(
        pending_transfers_for_host(&root.0, "android-worker").unwrap()[0].id,
        native.id
    );
    assert!(pending_transfers_for_host(&root.0, "another-host")
        .unwrap()
        .is_empty());
    assert!(reserve_transfer_for_host(&root.0, spec.clone(), "../invalid").is_err());
    fs::copy(&source, &native.path).unwrap();
    let installed = complete_transfer(&root.0, &native.id, &AtomicBool::new(false)).unwrap();
    assert_eq!(fs::read(&installed.path).unwrap(), b"LITERTLMfixture");
    assert!(pending_transfers_for_host(&root.0, "android-worker")
        .unwrap()
        .is_empty());
    assert_eq!(list(&root.0).unwrap().len(), 1);
    assert_eq!(remove(&root.0, spec).unwrap(), None);
    assert_eq!(fs::read(&source).unwrap(), b"LITERTLMfixture");
    assert_eq!(pending_transfers(&root.0).unwrap().len(), 1);
    assert!(fs::read_dir(&root.0).unwrap().all(|entry| !entry
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with(".reserve-")));
}

#[test]
fn malformed_host_records_are_excluded_from_recovery() {
    let (root, _, spec) = fixture();
    let native = reserve_transfer_for_host(&root.0, spec, "android-worker").unwrap();
    let owner = Path::new(&native.path)
        .parent()
        .unwrap()
        .join("transfer-owner.json");
    fs::write(owner, b"invalid-json").unwrap();
    assert!(pending_transfers(&root.0).unwrap().is_empty());
    assert!(pending_transfers_for_host(&root.0, "android-worker")
        .unwrap()
        .is_empty());
}

#[test]
fn moved_link_can_be_recovered_or_downloaded() {
    let (root, source, spec) = fixture();
    let store = root.0.join("models");
    let cancel = AtomicBool::new(false);
    adopt_file(&store, spec.clone(), &source, &cancel).unwrap();
    let moved = root.0.join("moved.litertlm");
    fs::rename(&source, &moved).unwrap();
    adopt_file(&store, spec.clone(), &moved, &cancel).unwrap();
    fs::remove_file(&moved).unwrap();
    reserve_transfer(&store, spec).unwrap();
    assert!(list(&store).unwrap().is_empty());
}

#[test]
fn changed_external_file_keeps_its_registration() {
    let (root, source, spec) = fixture();
    let store = root.0.join("models");
    let cancel = AtomicBool::new(false);
    adopt_file(&store, spec.clone(), &source, &cancel).unwrap();
    let replacement = root.0.join("replacement.litertlm");
    fs::copy(&source, &replacement).unwrap();
    fs::write(&source, b"modified").unwrap();
    assert!(adopt_file(&store, spec.clone(), &replacement, &cancel).is_err());
    assert!(reserve_transfer(&store, spec.clone()).is_err());
    assert!(store.join(spec.key()).join("external.json").is_file());
    assert_eq!(fs::read(source).unwrap(), b"modified");
}

#[test]
fn compact_keys_bound_paths_and_distinguish_roles_and_long_filenames() {
    let (_root, _, mut spec) = fixture();
    spec.filename = format!("{}a.litertlm", "m".repeat(110));
    spec.validate().unwrap();
    let first = spec.key();
    assert_eq!(first.len(), 41);
    spec.role = "embedding".into();
    assert_ne!(first, spec.key());
    spec.role = "chat".into();
    spec.filename = spec.filename.replace("a.", "b.");
    assert_ne!(first, spec.key());
}

#[test]
fn existing_owned_and_linked_models_keep_their_legacy_paths() {
    for linked in [true, false] {
        let (root, source, spec) = fixture();
        let store = root.0.join("models");
        let cancel = AtomicBool::new(false);
        let acquire = || {
            if linked {
                adopt_file(&store, spec.clone(), &source, &cancel)
            } else {
                install(
                    &store,
                    spec.clone(),
                    source.to_str().unwrap(),
                    false,
                    None,
                    &cancel,
                    |_| {},
                )
            }
        };
        acquire().unwrap();
        let compact = store.join(spec.key());
        let legacy = store.join(format!("{}-chat-test.litertlm", spec.sha256));
        fs::rename(&compact, &legacy).unwrap();
        let before = list(&store).unwrap();
        assert_eq!(before.len(), 1);
        assert_eq!(acquire().unwrap().path, before[0].path);
        assert!(!compact.exists());
        assert!(reserve_transfer(&store, spec.clone()).is_err());
        assert_eq!(remove(&store, spec).unwrap().is_some(), linked);
        assert!(source.exists());
        assert!(!legacy.exists());
    }
}

#[test]
fn conflicting_layouts_and_mismatched_manifests_preserve_files() {
    let (root, source, spec) = fixture();
    let store = root.0.join("models");
    let cancel = AtomicBool::new(false);
    adopt_file(&store, spec.clone(), &source, &cancel).unwrap();
    let compact = store.join(spec.key());
    let legacy = store.join(format!("{}-chat-test.litertlm", spec.sha256));
    fs::create_dir(&legacy).unwrap();
    assert!(remove(&store, spec.clone()).is_err());
    assert!(adopt_file(&store, spec.clone(), &source, &cancel).is_err());
    fs::remove_dir(legacy).unwrap();
    let mut other = spec.clone();
    other.role = "embedding".into();
    fs::write(
        compact.join("installed.json"),
        serde_json::to_vec(&other).unwrap(),
    )
    .unwrap();
    assert!(remove(&store, spec.clone()).is_err());
    assert!(reserve_transfer(&store, spec).is_err());
    assert!(compact.join("external.json").exists());
    assert!(source.exists());
}
