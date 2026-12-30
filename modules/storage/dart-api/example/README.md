# Flutter persistence demo

The **Run local demo** button writes a conversation snapshot to a temporary
SQLite file, closes it and verifies that the messages survive reopening.
The separate vector test exercises Qdrant Edge with synthetic vectors.
Each test cleans up its own temporary data.

## Run from source

This Windows and Android example uses the local package through a path
dependency. Follow the [contributor setup](https://github.com/omniecosystem/omnix/tree/main/modules/storage#dart-contributor-setup)
for native inputs. For a new app using the published package, follow the
[package quickstart](https://pub.dev/packages/omnix_storage) instead.

From this directory, run `flutter pub get`. For Windows x64, run
`flutter run -d windows` and select **Run local demo**. The Android runner
targets ARM64 on Android 12 or later and uses the application ID
`xyz.omniecosystem.omnix_storage_example`. Use a dedicated test device.

## Verify persistence on Windows

```powershell
flutter drive --driver=test_driver/integration_test.dart --target=integration_test/native_demo_test.dart -d windows
flutter drive --driver=test_driver/integration_test.dart --target=integration_test/vector_native_test.dart -d windows
```

The vector test checks that a visibility filter applies before ranking,
metadata survives reopening and deleted points stay deleted. Run
`flutter test` for widget tests with injected callbacks. Those tests
exercise progress, retries and disposal without loading native libraries.
