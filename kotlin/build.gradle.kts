plugins { id("org.jetbrains.kotlin.jvm") }
repositories { mavenCentral() }
kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }
java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}
dependencies { testImplementation("junit:junit:4.13.2") }
tasks.test {
    providers.systemProperty("omnix.native.library").orNull?.let {
        systemProperty("omnix.native.library", it)
        inputs.file(it).withPropertyName("omnixNativeLibrary")
    }
}
