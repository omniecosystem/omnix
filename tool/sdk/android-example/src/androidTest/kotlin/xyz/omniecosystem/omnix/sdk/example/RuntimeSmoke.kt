package xyz.omniecosystem.omnix.sdk.example

import android.app.Activity
import android.app.Instrumentation
import android.os.Bundle
import xyz.omniecosystem.omnix.ConversationConfiguration
import xyz.omniecosystem.omnix.ConversationEvent
import xyz.omniecosystem.omnix.OmnixConversation
import xyz.omniecosystem.omnix.OmnixRuntime
import xyz.omniecosystem.omnix.RuntimeConfiguration
import java.io.File

class RuntimeSmoke : Instrumentation() {
    private lateinit var arguments: Bundle

    override fun onCreate(arguments: Bundle) {
        this.arguments = arguments
        start()
    }

    override fun onStart() {
        val result = Bundle()
        try {
            val model = File(checkNotNull(targetContext.getExternalFilesDir(null)), "qualification.litertlm")
            check(model.isFile) { "Stage qualification.litertlm in the sample's app-specific external files directory." }
            val explicitRuntime = arguments.getString("runtimeLibrary")?.let {
                File(targetContext.applicationInfo.nativeLibraryDir, it).absolutePath
            }
            result.putInt("abi", OmnixRuntime.verifyAbi())
            OmnixRuntime(RuntimeConfiguration(libraryPath = explicitRuntime, contextTokens = 2048)).use { runtime ->
                runtime.openConversation(ConversationConfiguration(model.absolutePath, outputTokens = 48)).use { chat ->
                    val first = turn(chat, "My favorite color is violet. Reply with just OK.")
                    val followUp = turn(chat, "What is my favorite color? Answer with one word.")
                    check(followUp.contains("violet", ignoreCase = true)) { "Follow-up lost conversation context: $followUp" }
                    result.putString("stream", "First reply: $first. Follow-up: $followUp")
                }
            }
            finish(Activity.RESULT_OK, result)
        } catch (error: Exception) {
            result.putString("error", error.stackTraceToString())
            finish(Activity.RESULT_CANCELED, result)
        }
    }

    private fun turn(chat: OmnixConversation, prompt: String): String {
        val text = StringBuilder()
        var completed = false
        chat.send(prompt) { event ->
            when (event.kind) {
                ConversationEvent.Kind.TEXT -> text.append(event.text.orEmpty())
                ConversationEvent.Kind.COMPLETED -> completed = true
                else -> Unit
            }
            true
        }
        check(completed && text.isNotBlank()) { "The turn did not stream text and complete." }
        return text.toString().trim()
    }
}
