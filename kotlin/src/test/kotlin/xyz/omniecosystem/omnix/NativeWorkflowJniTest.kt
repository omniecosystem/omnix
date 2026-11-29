package xyz.omniecosystem.omnix

import java.nio.file.Files
import java.util.concurrent.CompletableFuture
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

class NativeWorkflowJniTest {
    @Test
    fun catalogueAndWorkflowShareTheRustDatabase() {
        assumeTrue(System.getProperty("omnix.native.library") != null)
        assertTrue(OmnixWorkflow.isAvailable())
        val directory = Files.createTempDirectory("omnix-jni-workflow")
        val path = directory.resolve("workflow.sqlite").toString()
        val definition = """
            {"id":"sample","version":1,"cancelled":false,"steps":[
                {"id":"step","executor":"host_test","input":{},"retry":"SafeToRepeat",
                 "state":"Pending","output":null}
            ]}
        """.trimIndent()
        val registration = """
            {"tools":[{"name":"host_test","description":"Return a test receipt",
              "parameters":{"type":"object","properties":{},"required":[],"additionalProperties":false}}],
             "skills":[],"selectedSkills":[],"grants":["host_test"]}
        """.trimIndent()
        var dispatched = 0
        val tools: (String) -> CompletableFuture<String> = { request ->
            dispatched++
            val id = checkNotNull(Regex("\"requestId\":\"([0-9]+)\"").find(request)).groupValues[1]
            CompletableFuture.completedFuture(
                """{"requestId":"$id","result":{"status":"succeeded","value":"Écran"}}"""
            )
        }
        try {
            assertTrue(OmnixWorkflow.taskCommand(path, """{"operation":"list"}""").contains("tasks"))
            val workflow = OmnixWorkflow.open(path, definition, registration, tools = tools)
            val saved = workflow.use {
                assertTrue(it.progress().contains("Pending"))
                it.runUntilBlocked()
            }
            assertTrue(saved.contains("Succeeded"))
            assertTrue(saved.contains("Écran"))
            workflow.close()
            assertThrows(IllegalStateException::class.java) { workflow.progress() }
            OmnixWorkflow.open(path, definition, registration, tools = tools).use {
                assertEquals(saved, it.progress())
            }
            assertEquals(1, dispatched)
        } finally {
            Files.list(directory).use { files -> files.forEach { Files.delete(it) } }
            Files.delete(directory)
        }
    }
}
