# Android Matter host and SDK resolver

## Native Android app

From an Android application module's `build.gradle.kts`, apply the host
explicitly. Point this at an Omnix checkout and set Java 17, minSdk 26 or
higher, and the `arm64-v8a` ABI in your app's Android configuration. Set
`android.useAndroidX=true` in the app project's `gradle.properties`.

```kotlin
val matterDir = rootProject.file("../omnix/modules/omnix_nexus/android")
extra["omnixMatterAndroidDir"] = matterDir
apply(from = matterDir.resolve("matter_host.gradle"))
```

Set `OMNIX_MATTER_ANDROID_AAR` to the pinned source-built AAR if it is not
staged in the checkout or user cache. The helper adds the reusable Java host,
verified SDK AAR, pinned runtime dependencies and Omnix shrinking rules to the
app. It includes no fixture sources or trust roots. Use the Java host directly
from Kotlin or Java without Flutter, A2A, inference or an Omnix JNI build.
Controller initialization, trust and verified pairing persistence stay with
the app. See [HOST.md](HOST.md) for the native and Dart entry points.

## SDK resolution

This is an opt-in build helper, not an Android plugin or a cross-platform
controller implementation. Applying `matter_sdk.gradle` alone does not download
anything or enable Matter. The [aggregate Dart example](../../../dart-api/example/)
explicitly invokes its resolver.

For the reusable SDK command host, verified-pairing catalogue provider,
Descriptor discovery, JNI keep rules and Dart queries, see [HOST.md](HOST.md).
Including those sources does not initialize a controller or commission devices.

`matter-sdk.json` pins the official-source qualification AAR, source revision,
checksum and Java runtime dependencies. Resolution order is:

1. `OMNIX_MATTER_ANDROID_AAR` (explicit path; must match the pin).
2. The caller's local source-build AAR (reused directly, without copying).
3. The verified Gradle-user-home cache at `omnix/matter/android-arm64`.
4. `OMNIX_MATTER_ANDROID_URL`, or the manifest's release URL.

The release URL is intentionally null until a qualified artifact is published.
Without a local artifact, verified cache or URL, the helper fails with setup
instructions. It does not silently fetch a third-party reference build.

Download admission requires direct HTTPS without credentials or redirects.
Downloads are size/time bounded and protected by a cache lock; a temporary file
is checksum-verified before atomic promotion. Existing invalid artifacts fail
instead of being overwritten. Remote fetching still requires qualification.

The Dart example's Kotlin Gradle script applies only the resolver and calls
`omnixResolveMatterSdk` with `manifest` and `localAar`, then uses
`omnixMatterRuntimeDependencies` for Java dependencies.

Run local/offline admission checks from `example/android`:

```powershell
.\gradlew.bat -p ../../tool/matter_android_sdk/resolver_test verifyResolver --console=plain
```

Release gates remain: clean rebuild/provenance verification, complete third-party
notices and dependency inventory, a published immutable binary and remote-cache
qualification. Only Android arm64 software-light control is qualified today.
