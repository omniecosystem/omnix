# Run a local text turn on Android

Use JDK 17, Gradle 8.14, Android SDK Platform 35, and NDK 28.2.13676358.
Set `ANDROID_HOME` or set `sdk.dir` in `local.properties`. Use an ARM64 phone
running Android 12 or newer.

1. Verify the sample ZIP against its SHA-256 sidecar and extract it. The
   project includes the released Omnix Kotlin AAR in `libs/`.
2. From the extracted directory, build the sample:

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
