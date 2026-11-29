import java.net.URI
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.security.MessageDigest

val runtimeVersion = "0.17.1-a"
val runtimeDigest = "745b89b606eb712a78f06aed41daca1370eae79b00e0a36054c8e775c0251768"
val runtimeUrl = "https://github.com/DenisovAV/flutter_edge_ai/releases/download/" +
    "native-v$runtimeVersion/litertlm-android_arm64.tar.gz"
val runtimeArchive = layout.buildDirectory.file("runtime-cache/litertlm-$runtimeVersion-$runtimeDigest.tar.gz")
val runtimeLibraries = setOf("libLiteRtLm.so", "libGemmaModelConstraintProvider.so")

fun verifyRuntimeArchive(archive: File, expected: String) {
    val digest = MessageDigest.getInstance("SHA-256")
    archive.inputStream().buffered().use { input ->
        val buffer = ByteArray(64 * 1024)
        while (true) {
            val size = input.read(buffer)
            if (size == -1) break
            digest.update(buffer, 0, size)
        }
    }
    val actual = java.util.HexFormat.of().formatHex(digest.digest())
    check(actual == expected) { "LiteRT-LM Android archive SHA-256 mismatch." }
}

fun download(name: String, url: String, digest: String, output: Provider<RegularFile>) = tasks.register(name) {
    inputs.property("url", url)
    inputs.property("sha256", digest)
    outputs.file(output)
    doLast {
        check(!gradle.startParameter.isOffline) { "A pinned LiteRT-LM download is missing from the cache." }
        val archive = output.get().asFile
        archive.parentFile.mkdirs()
        val temporary = Files.createTempFile(archive.parentFile.toPath(), "litertlm-", ".part")
        try {
            val connection = URI(url).toURL().openConnection()
            connection.connectTimeout = 30_000
            connection.readTimeout = 60_000
            connection.getInputStream().use { input ->
                Files.copy(input, temporary, StandardCopyOption.REPLACE_EXISTING)
            }
            verifyRuntimeArchive(temporary.toFile(), digest)
            Files.move(temporary, archive.toPath(), StandardCopyOption.REPLACE_EXISTING)
        } finally {
            Files.deleteIfExists(temporary)
        }
    }
}

val downloadRuntime = download("downloadLiteRtLm", runtimeUrl, runtimeDigest, runtimeArchive)
val noticeDigest = "a8aeaa6b128e9b0f1c7fe5e620932a7030cfff1ac9c0dc133d8c79711de5cf4d"
val noticeUrl = "https://dl.google.com/android/maven2/com/google/ai/edge/litertlm/" +
    "litertlm-android/0.17.1/litertlm-android-0.17.1.aar"
val noticeArchive = layout.buildDirectory.file("runtime-cache/google-litertlm-0.17.1-$noticeDigest.aar")
val downloadNotices = download("downloadLiteRtLmNotices", noticeUrl, noticeDigest, noticeArchive)

tasks.register<Sync>("stageLiteRtLm") {
    dependsOn(downloadRuntime)
    val files = runtimeArchive.map { archive -> tarTree(resources.gzip(archive.asFile)) }
    from(files) {
        include(runtimeLibraries.flatMap { listOf(it, "./$it") })
        eachFile { path = "arm64-v8a/$name" }
        includeEmptyDirs = false
    }
    into(layout.buildDirectory.dir("litertlm/jniLibs"))
    doFirst { verifyRuntimeArchive(runtimeArchive.get().asFile, runtimeDigest) }
    doLast {
        for (library in runtimeLibraries) {
            check(destinationDir.resolve("arm64-v8a/$library").isFile) {
                "LiteRT-LM archive is missing $library."
            }
        }
    }
}

tasks.register<Sync>("stageLiteRtLmNotices") {
    dependsOn(downloadNotices)
    from(noticeArchive.map { zipTree(it.asFile) }) {
        include("LICENSE", "THIRD_PARTY_NOTICE.txt")
    }
    into(layout.buildDirectory.dir("litertlm/assets/omnix-litertlm"))
    doFirst { verifyRuntimeArchive(noticeArchive.get().asFile, noticeDigest) }
}
