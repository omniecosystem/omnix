# Omnix versioning

Use three integers for public releases. Storage starts at 0.2.0. Builds under review use an isolated workspace and a commit or artifact digest. Do not append a development suffix to the public version. Never reuse a version that either registry has accepted.

## Compatibility

| Change | Before 1.0 | From 1.0 |
| --- | --- | --- |
| Compatible bug fix or packaging correction | Patch | Patch |
| Compatible public feature | Minor | Minor |
| Breaking change | Minor with migration notes | Major with migration notes |

A user may adopt patch updates within 0.2.x without editing their app. Treat persisted formats, file ownership, supported toolchains, native ABI, feature defaults and documented behavior as part of the contract. Review migrations against existing data. Promote a module to 1.0.0 once its API and compatibility policy are ready for a long-term commitment.

## Release units

- Version each module independently. Pair the public Rust crate and Dart binding at the same version. Release both from one reviewed source commit. A binding-only fix also gets a coordinated patch. Leave unrelated modules and private build helpers alone.
- Pin the private Dart bridge to the exact Rust crate version. Keep app test overrides outside package manifests and out of distribution.
- Use module-scoped tags such as storage-v0.2.0. Existing tags and previously released packages stay immutable. Keep release files under releases/storage/0.2.0/. Identify the actual commit and checksums in the release record.
- Publish Rust first. Test the Dart bridge against crates.io without patches before publishing Dart. If interrupted, resume only missing steps after verifying the published contents. If a published artifact needs correction, advance to a new coordinated version.
- OmniAsk uses its own product version and platform build numbers. An SDK bump does not set the store version.

See [module standard](MODULE_STANDARD.md) for the independent consumer requirements.
