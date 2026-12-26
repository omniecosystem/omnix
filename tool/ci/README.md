# Choosing CI checks

Quality and Dart SDK distribution have different responsibilities. Quality
exercises source and integrations. Distribution builds and tests precompiled
bridges using published crates. A manual dispatch of either workflow runs
its complete matrix. Use both before a release that changes shared contracts.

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
