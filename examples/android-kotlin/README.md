# Run a local text turn on Android

Use JDK 17, Android SDK Platform 35, and NDK 28.2.13676358.
Set `ANDROID_HOME` or set `sdk.dir` in `local.properties`. Use an ARM64 phone
running Android 12 or newer.

1. Download the Android example ZIP and its SHA-256 file from the
   [SDK release](https://github.com/omniecosystem/omnix/releases/tag/v0.1.0).
   Verify the checksum and extract the ZIP. It includes the Kotlin AAR.
   In a source checkout, verify the AAR’s own checksum and save it as
   `libs/omnix-kotlin.aar` instead.
2. From the sample directory, build the app:

   ```powershell
   .\gradlew.bat assembleDebug
   ```

   On macOS or Linux, run `sh ./gradlew assembleDebug`. The wrapper downloads
   Gradle and verifies its checksum. The build fetches and verifies the
   pinned LiteRT-LM CPU libraries and caches them for subsequent builds.
3. Copy the [verified Gemma 4 E2B model](https://github.com/omniecosystem/omnix/blob/main/tool/sdk/MODEL.md)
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
