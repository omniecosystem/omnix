# Omnix developer preview SDKs

The Windows x64 Core C SDK and Android ARM64 Kotlin AAR are independent of
Flutter. Each archive records its source revision in `SDK.json`. Verify the
published `.sha256` files before using the artifacts.

| Target | Preview contents | Runtime and scope |
| --- | --- | --- |
| Windows x64 | Core C header, MSVC import library, DLL and C++ example | LiteRT-LM v0.17.1 CPU, text streaming |
| Android ARM64, API 31+ | Kotlin API, `libomnix_kotlin.so` and JNI shrinker rules | LiteRT-LM, Core conversation API |

Supply a compatible LiteRT-LM distribution and model separately. The
[third-party notices](../../modules/omnix_core/THIRD_PARTY_NOTICES.md)
identify the native runtime provenance and redistribution terms. The Android
preview keeps the released feature set to Core and uses Java 17 JVM bytecode.

## Install

The Windows ZIP contains a [standalone C++ example](WINDOWS.md). Its
`--check` mode verifies the binary can be loaded without a model.

For Android, use the AAR as a local file dependency with Kotlin 2.3.20 or
compatible Kotlin metadata support:

```kotlin
dependencies {
    implementation(files("libs/omnix-kotlin-0.1.0-dev.3-android-arm64.aar"))
}
```

The [Android example](android-example/) is an isolated Gradle app. It imports
the binary AAR and can select a local model and stream a text turn. Keep the
runtime libraries extracted so that the native loader can find its sibling
dependencies. See the [Android runtime build instructions](../LITERTLM_ANDROID_BUILD.md)
for obtaining the ARM64 C-API runtime with the pinned source and build profile.
If you already have the pinned rewind archive, stage it with:

```powershell
pwsh -File tool/sdk/stage-runtime.ps1 -Platform android-arm64 -Archive C:\artifacts\litertlm-android-opencl-0.18.0-rewind.tar.gz -Destination C:\artifacts\android-runtime
gradle -p tool/sdk/android-example assembleDebug "-PomnixSdkAar=C:\artifacts\omnix-kotlin-0.1.0-dev.3-android-arm64.aar" "-PomnixRuntimeDirectory=C:\artifacts\android-runtime\lib"
```

Use the example APK for device qualification. The example verifies JNI
loading even when built without the optional runtime directory. A model turn
requires both the external runtime and a model accessible to the app.

## Build the SDK artifacts

Use PowerShell 7 on Windows with Rust 1.98.1 and the MSVC x64 toolchain.
For Android, install Android SDK Platform 35, NDK 28.2.13676358, Gradle 8.14
and a Java SDK supported by the Android Gradle plugin. Install the Rust
`aarch64-linux-android` target for the pinned toolchain.

```powershell
pwsh -File tool/sdk/build-sdk.ps1 -Platform windows-x64 -Version 0.1.0-dev.3 -OutputDirectory build/sdk/windows
pwsh -File tool/sdk/build-sdk.ps1 -Platform android-arm64 -Version 0.1.0-dev.3 -OutputDirectory build/sdk/android
```

Each build writes the artifact and its SHA-256 sidecar. Rust and Dart
consumers can pin the same Git tag and use the [source integration paths](../../doc/ARCHITECTURE.md#language-api-layout).
