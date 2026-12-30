# Flutter conversation demo

Stream a reply, stop a turn and check whether the conversation still
remembers a detail from an earlier turn. See [native_demo.dart](lib/native_demo.dart).

For a new app, start with the [package quickstart](../README.md). This
repository example tests extra runtime configurations and includes Windows
and Android runners. Its build requirements differ from the default package.

## Run the Windows demo

The Windows runner includes both LiteRT-LM and llama.cpp. Install Flutter,
Rust 1.93.1, CMake and the Visual Studio C++ desktop tools. From this directory,
point the demo at a trusted LiteRT-LM or GGUF model already on disk.

```powershell
flutter pub get
Remove-Item Env:OMNIX_CORE_TEST_LIBRARY -ErrorAction SilentlyContinue
$env:OMNIX_CORE_TEST_MODEL = "C:\models\gemma-4-E2B-it.litertlm"
flutter run -d windows
```

Select **Run local demo**. To try llama.cpp, set `OMNIX_CORE_TEST_MODEL` to
a compatible GGUF file and run again. Core selects the runtime from the
model header.

To check the packaged app, keep the variable set and run

```powershell
flutter drive --driver=test_driver/integration_test.dart --target=integration_test/native_demo_test.dart -d windows
```

Run `flutter test` for widget tests without a model.

## Android test configuration

The Android runner uses `xyz.omniecosystem.omnix_core_example`. Its
[build configuration](pubspec.yaml) enables the embedding engine and
expects a local LiteRT-LM archive. The PowerShell variables above apply
to the Windows demo. Use the package quickstart for standard Android chat.
