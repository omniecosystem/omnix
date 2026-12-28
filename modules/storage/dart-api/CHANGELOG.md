## 0.5.0

- Use Dart FFI with the public Storage C ABI for SQLite and Qdrant Edge.
- Bundle graph and conversation snapshot support with SQLite.
- Replace the embedded Rust build and Android Gradle wrapper with verified
  native assets. See the README for upgrade instructions.

## 0.4.0

- Add precompiled SQLite libraries for Apple Silicon Macs, ARM64 iPhones and Apple Silicon iOS simulators.
- Preserve the SQLite schema and existing Rust API. This release aligns the Rust and Dart versions.

## 0.3.0

- Use SQLite by default in standalone Dart and Flutter applications.
- Fetch a verified precompiled SQLite bridge for Windows x64 and Android ARM64 (API 31+). Additional profiles still compile from source.
- **Breaking for Android Java and Kotlin callers** - register the optional `NativeSqlite` helper explicitly as described in the README. Dart clients need no Gradle changes.
- Preserve the SQLite file format and existing application schemas.

## 0.2.0

- Run SQLite or Qdrant Edge independently, or select both in one Flutter app.
- Add typed graph projections and optional conversation snapshots for SQLite.
- Keep the SQLite transport interface available for custom hosts and tests.
- Move the SQLite execution journal to the Workflow module.
