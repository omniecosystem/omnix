plugins {
    id("com.android.library") version "8.13.2"
    id("org.jetbrains.kotlin.android") version "2.3.20"
}

android {
    namespace = "xyz.omniecosystem.omnix.sdk"
    compileSdk = 35
    ndkVersion = "28.2.13676358"
    defaultConfig {
        minSdk = 31
        consumerProguardFiles("consumer-rules.pro")
    }
    sourceSets.named("main") {
        jniLibs.srcDir(providers.gradleProperty("omnixJniDirectory"))
        assets.srcDir(providers.gradleProperty("omnixNoticeAssets"))
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) }
    sourceSets.named("main") { kotlin.srcDir("../../../kotlin/src/main/kotlin") }
}
