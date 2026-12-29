# Choosing CI checks

Quality and Dart SDK distribution have different responsibilities. Quality
exercises source and integrations. Distribution builds and tests precompiled
bridges using published crates. A manual dispatch of either workflow runs
its complete matrix. Use both before a release that changes shared contracts.

## Follow-up pushes

A single linear commit on a PR can reuse a successful workflow on the same
PR and base. The scope job checks the previous head and both parents of the
tested merge. Missing evidence, a changed base, a canceled run or a manual
dispatch keeps normal coverage. No binaries cross workflow runs.

- A Core Dart-only follow-up can reuse standalone Apple Rust coverage.
- Changes limited to Windows build helpers and their tests keep Core Quality
  and the Dart and Flutter consumers. A verified distribution run can then
  cover unchanged prebuilt assets. Edits to the shared hook require distribution.
- Apple simulator tests retry one stalled launch on CI after five minutes
  without a test start following the Xcode build. A reported failure exits
  immediately. Device compilation alone does not verify hardware inference.

## Reviewing a change

- Compare the complete proposed merge with its first parent. Include deletions
  and both sides of a rename. Unknown changes fall back to full coverage.
- Keep the dependency rules in `quality.py` aligned with the Cargo manifests.
  A local version edit can skip unrelated native tests. Registry dependency,
  source, checksum and feature edits retain the affected checks.
- Keep platform-only exceptions in `scope.py` paired with a dedicated consumer
  or archive test. Mixed edits need the union of checks.
- For a two-parent main push, `tested_merge.py` looks up a successful Quality
  PR run and verifies its tested Git tree and both parents. Missing evidence
  means the push runs its own checks. This never promotes a PR artifact.
- The Windows native job groups independently gated Rust suites to share setup.
  The workflow-native job handles the Dart callback and host integration.

Run `python -B -m unittest discover -s tool/ci` and
`python -B tool/sdk/dart/test_dart.py` from the repository root. Lint modified
workflows with actionlint. Inspect both scope logs before adding a new exception.
