# Omnix SDKs

The Windows x64 Core C SDK and Android ARM64 Kotlin AAR are independent of
Flutter. Each archive records its source revision in `SDK.json`. Verify the
published `.sha256` files before using the artifacts.

| Target | SDK contents | Runtime and scope |
| --- | --- | --- |
| Windows x64 | Core C header, MSVC import library, DLL and C++ example | LiteRT-LM v0.17.1 CPU, text streaming |
| Android ARM64, API 31+ | Kotlin API, `libomnix_kotlin.so` and JNI shrinker rules | LiteRT-LM v0.17.1 CPU, Core text conversations |

Download the [Core SDKs](https://github.com/omniecosystem/omnix/releases/latest).
For local retrieval, follow the [Knowledge Windows quickstart](KNOWLEDGE-WINDOWS.md)
or the [Rust Knowledge example](../../examples/knowledge-rust/).
For a first text turn, use
[`gemma-4-E2B-it.litertlm`](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/blob/main/gemma-4-E2B-it.litertlm)
(2.59 GB), the CPU artifact used to qualify these SDKs. The sample builds can fetch and stage
the pinned LiteRT-LM distributions. The
[third-party notices](../../modules/omnix_core/THIRD_PARTY_NOTICES.md)
identify the native runtime provenance and redistribution terms. The Android
SDK uses Java 17 JVM bytecode.

## Install

The Windows ZIP contains a [standalone C++ example](WINDOWS.md). Its
`--check` mode verifies the binary can be loaded without a model.

For Android, use the AAR as a local file dependency with Kotlin 2.3.20 or
compatible Kotlin metadata support:

```kotlin
dependencies {
    implementation(files("libs/omnix-kotlin-0.1.0-android-arm64.aar"))
}
```

The [Android quickstart](../../examples/android-kotlin/README.md) walks through the standalone
Gradle app. When a release provides an Android example ZIP, its `libs/` directory
already contains the AAR. The sample's opt-in Gradle task downloads the pinned CPU runtime and Google's
corresponding runtime notices. It verifies and caches both archives in its
build directory.

```powershell
gradle -p examples/android-kotlin assembleDebug "-PomnixSdkAar=C:\artifacts\omnix-kotlin-0.1.0-android-arm64.aar" -PomnixFetchRuntime=true
```

For a build using local runtime libraries, pass
`-PomnixRuntimeDirectory=<jniLibs directory>` in place of `-PomnixFetchRuntime=true`.
Keep native libraries extracted. The standard AAR looks for `libLiteRtLm.so`
beside the JNI bridge. Applications with their own compatible build can provide
its absolute path explicitly in `RuntimeConfiguration.libraryPath`. LiteRT-LM
0.20.0 uses a different C ABI and requires a separate binding update.

The standalone instrumentation runner exercises SDK ABI loading, streamed text,
and a follow-up in the same conversation. Build with `assembleDebugAndroidTest`
as well as `assembleDebug`. Install the sample and its test APK on an ARM64
device, stage a compatible Gemma 4 E2B model as `qualification.litertlm` in
the sample's app-specific external files directory, and run:

```text
adb shell am instrument -w xyz.omniecosystem.omnix.sdk.example.test/xyz.omniecosystem.omnix.sdk.example.RuntimeSmoke
```

## Build the SDK artifacts

Use PowerShell 7 on Windows with Rust 1.98.1 and the MSVC x64 toolchain.
For Android, install Android SDK Platform 35, NDK 28.2.13676358, Gradle 8.14
and a Java SDK supported by the Android Gradle plugin. Install the Rust
`aarch64-linux-android` target for the pinned toolchain.

```powershell
pwsh -File tool/sdk/build-sdk.ps1 -Platform windows-x64 -Version 0.1.0 -OutputDirectory build/sdk/windows
pwsh -File tool/sdk/build-sdk.ps1 -Platform android-arm64 -Version 0.1.0 -OutputDirectory build/sdk/android
```

Each build writes the artifact and its SHA-256 sidecar. Rust and Dart
consumers can pin the same Git tag and use the [source integration paths](../../doc/ARCHITECTURE.md#language-api-layout).
