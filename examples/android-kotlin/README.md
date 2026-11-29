# Run a local text turn on Android

Use JDK 17, Gradle 8.14, Android SDK Platform 35, and NDK 28.2.13676358.
Set `ANDROID_HOME` or set `sdk.dir` in `local.properties`. Use an ARM64 phone
running Android 12 or newer.

1. From this directory in a source checkout, download the Kotlin AAR and its
   SHA-256 sidecar from the [SDK release](https://github.com/omniecosystem/omnix/releases/tag/v0.1.0).
   Verify the checksum and save the AAR as `libs/omnix-kotlin.aar`.
   If you have a packaged sample ZIP from SDK CI, verify its checksum and
   extract it instead. Its `libs/` directory already contains the AAR.
2. From the sample directory, build the app:

   ```text
   gradle assembleDebug "-PomnixFetchRuntime=true"
   ```

   Gradle fetches and verifies the pinned LiteRT-LM CPU libraries. It
   caches them for subsequent builds.
3. Copy [`gemma-4-E2B-it.litertlm`](https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/blob/main/gemma-4-E2B-it.litertlm)
   to the phone. The file is about 2.59 GB. Allow space for a second copy
   because the sample stages it temporarily in its own cache.
4. Install and open the sample with USB debugging enabled:

   ```text
   adb install -r build/outputs/apk/debug/omnix-android-example-debug.apk
   adb shell am start -n xyz.omniecosystem.omnix.sdk.example/.MainActivity
   ```

   The sample has its own application ID. Press **Select model and run**.
   A streamed answer to “What is a compiler?” confirms that the model
   and runtime load through the Kotlin SDK.

To build from an Omnix source checkout, pass the absolute path to the
downloaded AAR as `-PomnixSdkAar`.
