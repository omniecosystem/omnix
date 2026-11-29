plugins {
    id("com.android.application") version "8.13.2"
    id("org.jetbrains.kotlin.android") version "2.3.20"
}

val sdkAar = providers.gradleProperty("omnixSdkAar").map { file(it) }.get()
check(sdkAar.isFile) { "Set -PomnixSdkAar to the downloaded Omnix AAR." }

android {
    namespace = "xyz.omniecosystem.omnix.sdk.example"
    compileSdk = 35
    ndkVersion = "28.2.13676358"
    defaultConfig {
        applicationId = "xyz.omniecosystem.omnix.sdk.example"
        minSdk = 31
        targetSdk = 35
        versionCode = 1
        versionName = "1"
        ndk { abiFilters += "arm64-v8a" }
    }
    packaging.jniLibs.useLegacyPackaging = true
    providers.gradleProperty("omnixRuntimeDirectory").orNull?.let { directory ->
        sourceSets.named("main") { jniLibs.srcDir(file(directory)) }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

dependencies { implementation(files(sdkAar)) }
