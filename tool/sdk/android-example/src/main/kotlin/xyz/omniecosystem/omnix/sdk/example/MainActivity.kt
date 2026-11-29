package xyz.omniecosystem.omnix.sdk.example

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import xyz.omniecosystem.omnix.ConversationConfiguration
import xyz.omniecosystem.omnix.ConversationEvent
import xyz.omniecosystem.omnix.OmnixConversation
import xyz.omniecosystem.omnix.OmnixRuntime
import xyz.omniecosystem.omnix.RuntimeConfiguration
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

class MainActivity : Activity() {
    private val worker = Executors.newSingleThreadExecutor()
    private val cancelled = AtomicBoolean(false)
    private val activeChat = AtomicReference<OmnixConversation?>()
    private lateinit var selectModel: Button
    private lateinit var output: TextView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        output = TextView(this).apply {
            text = "Omnix JNI ABI ${OmnixRuntime.verifyAbi()}. Select a .litertlm model."
        }
        selectModel = Button(this).apply {
            text = "Select model and run"
            setOnClickListener {
                startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                    type = "*/*"
                    addCategory(Intent.CATEGORY_OPENABLE)
                }, 1)
            }
        }
        val cancel = Button(this).apply {
            text = "Cancel turn"
            setOnClickListener { cancelTurn() }
        }
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            addView(selectModel)
            addView(cancel)
            addView(output)
        })
    }

    @Suppress("DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != 1 || resultCode != RESULT_OK) return
        val uri = data?.data ?: return
        val runtime = File(applicationInfo.nativeLibraryDir, "liblitert-lm.so")
        if (!runtime.isFile) {
            output.text = "Package the external LiteRT-LM runtime with this example."
            return
        }
        selectModel.isEnabled = false
        cancelled.set(false)
        output.text = "Copying model into app cache…\n"
        worker.execute {
            var model: File? = null
            try {
                val staged = File.createTempFile("model-", ".litertlm", cacheDir)
                model = staged
                checkNotNull(contentResolver.openInputStream(uri)).use { input ->
                    staged.outputStream().use { input.copyTo(it) }
                }
                if (cancelled.get()) return@execute
                update { output.text = "" }
                OmnixRuntime(RuntimeConfiguration(libraryPath = runtime.absolutePath, contextTokens = 2048)).use { engine ->
                    engine.openConversation(ConversationConfiguration(staged.absolutePath, outputTokens = 48)).use { chat ->
                        activeChat.set(chat)
                        try {
                            if (cancelled.get()) return@execute
                            chat.send("Reply in one sentence. What is a compiler?") { event ->
                                if (event.kind == ConversationEvent.Kind.TEXT) update { output.append(event.text.orEmpty()) }
                                !cancelled.get()
                            }
                        } finally {
                            activeChat.set(null)
                        }
                    }
                }
            } catch (error: Exception) {
                update { output.text = error.message ?: "Omnix turn failed." }
            } finally {
                model?.delete()
                update { selectModel.isEnabled = true }
            }
        }
    }

    private fun update(action: () -> Unit) = runOnUiThread {
        if (!isDestroyed) action()
    }

    private fun cancelTurn() {
        cancelled.set(true)
        activeChat.get()?.cancel()
    }

    override fun onDestroy() {
        cancelTurn()
        worker.shutdown()
        super.onDestroy()
    }
}
