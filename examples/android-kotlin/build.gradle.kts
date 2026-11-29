plugins {
    id("com.android.application") version "8.13.2"
    id("org.jetbrains.kotlin.android") version "2.3.20"
}

val sdkAar = providers.gradleProperty("omnixSdkAar")
    .map { file(it) }
    .getOrElse(file("libs/omnix-kotlin.aar"))
check(sdkAar.isFile) { "Save the Omnix Kotlin AAR to libs/omnix-kotlin.aar or set -PomnixSdkAar." }

val localRuntimeDirectory = providers.gradleProperty("omnixRuntimeDirectory").orNull
val fetchRuntime = providers.gradleProperty("omnixFetchRuntime")
    .map(String::toBoolean)
    .getOrElse(localRuntimeDirectory == null)
check(localRuntimeDirectory == null || !fetchRuntime) { "Choose an existing runtime or automatic download." }
if (fetchRuntime) {
    apply(from = "runtime.gradle.kts")
}

android {
    namespace = "xyz.omniecosystem.omnix.sdk.example"
    compileSdk = 35
    ndkVersion = "28.2.13676358"
    defaultConfig {
        applicationId = "xyz.omniecosystem.omnix.sdk.example"
        testInstrumentationRunner = "xyz.omniecosystem.omnix.sdk.example.RuntimeSmoke"
        minSdk = 31
        targetSdk = 35
        versionCode = 1
        versionName = "1"
        ndk { abiFilters += "arm64-v8a" }
    }
    packaging.jniLibs.useLegacyPackaging = true
    localRuntimeDirectory?.let { directory ->
        sourceSets.named("main") { jniLibs.srcDir(file(directory)) }
    }
    if (fetchRuntime) {
        sourceSets.named("main") {
            jniLibs.srcDir(layout.buildDirectory.dir("litertlm/jniLibs"))
            assets.srcDir(layout.buildDirectory.dir("litertlm/assets"))
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

if (fetchRuntime) tasks.named("preBuild") { dependsOn("stageLiteRtLm", "stageLiteRtLmNotices") }

kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

dependencies { implementation(files(sdkAar)) }
