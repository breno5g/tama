package dev.breno5g.tama

import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.util.Log
import org.json.JSONObject
import java.util.Locale

/** Turns speech into text and text into speech, with what the phone has. `onSaid` gets JSON for the page. */
class Voice(private val context: Context, private val onSaid: (JSONObject) -> Unit) {
    private var recognizer: SpeechRecognizer? = null
    private var speaker: TextToSpeech? = null

    /** Android stops at each pause: it goes on until the user stops, or says nothing. */
    private var isWanted = false

    fun tell(kind: String, text: String = "") = onSaid(JSONObject().put("kind", kind).put("text", text))

    /** Offline, unless the user accepted a service that may send the audio elsewhere. */
    fun listen(language: String, isOnlineAllowed: Boolean) {
        cancelListening()
        val isOffline = SpeechRecognizer.isOnDeviceRecognitionAvailable(context)
        val next = when {
            isOffline && !isOnlineAllowed -> SpeechRecognizer.createOnDeviceSpeechRecognizer(context)
            !SpeechRecognizer.isRecognitionAvailable(context) -> return tell("no_service")
            !isOnlineAllowed -> return tell("no_offline")
            else -> SpeechRecognizer.createSpeechRecognizer(context)
        }
        val request = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE, language)
            .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
        recognizer = next
        isWanted = true
        next.setRecognitionListener(Listener(next, request))
        next.startListening(request)
    }

    /** What was already said still arrives. */
    fun stopListening() {
        isWanted = false
        recognizer?.stopListening()
    }

    fun cancelListening() {
        isWanted = false
        recognizer?.destroy()
        recognizer = null
    }

    private inner class Listener(private val source: SpeechRecognizer, private val request: Intent) : RecognitionListener {
        override fun onPartialResults(results: Bundle) = hear("partial", results)

        override fun onResults(results: Bundle) {
            if (source !== recognizer) return
            hear("final", results)
            if (isWanted) source.startListening(request) else end("end")
        }

        override fun onError(error: Int) {
            if (source !== recognizer) return
            when (error) {
                SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> end("end")
                SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED, SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE -> end("no_offline")
                SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> end("no_permission")
                SpeechRecognizer.ERROR_NETWORK, SpeechRecognizer.ERROR_NETWORK_TIMEOUT -> end("network")
                else -> {
                    Log.w("tama", "dictation error $error")
                    end("error", error.toString())
                }
            }
        }

        private fun hear(kind: String, results: Bundle) {
            val text = results.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()
            if (source === recognizer && text.isNotBlank()) tell(kind, text)
        }

        private fun end(kind: String, text: String = "") {
            cancelListening()
            tell(kind, text)
        }

        override fun onReadyForSpeech(params: Bundle?) = Unit
        override fun onBeginningOfSpeech() = Unit
        override fun onRmsChanged(rmsdB: Float) = Unit
        override fun onBufferReceived(buffer: ByteArray?) = Unit
        override fun onEndOfSpeech() = Unit
        override fun onEvent(eventType: Int, params: Bundle?) = Unit
    }

    fun speak(text: String, language: String) {
        hush()
        var starting: TextToSpeech? = null
        starting = TextToSpeech(context) { status ->
            val voice = starting
            // Another text, or silence, was asked for meanwhile.
            if (voice == null || voice !== speaker) return@TextToSpeech
            val isReady = status == TextToSpeech.SUCCESS && voice.setLanguage(Locale.forLanguageTag(language)) >= TextToSpeech.LANG_AVAILABLE
            if (!isReady) {
                hush()
                return@TextToSpeech tell("no_voice")
            }
            val parts = speechParts(text, TextToSpeech.getMaxSpeechInputLength() - 1)
            voice.setOnUtteranceProgressListener(Progress(voice, parts.lastIndex.toString()))
            parts.forEachIndexed { index, part -> voice.speak(part, TextToSpeech.QUEUE_ADD, null, index.toString()) }
        }
        speaker = starting
    }

    fun hush() {
        speaker?.shutdown()
        speaker = null
    }

    private inner class Progress(private val source: TextToSpeech, private val last: String) : UtteranceProgressListener() {
        override fun onStart(id: String) = Unit
        override fun onDone(id: String) {
            if (id == last) finish()
        }

        @Deprecated("Deprecated in Java")
        override fun onError(id: String) = finish()

        // Called from another thread.
        private fun finish() = context.mainExecutor.execute {
            if (source !== speaker) return@execute
            hush()
            tell("spoken")
        }
    }

    fun close() {
        cancelListening()
        hush()
    }
}

/** Android refuses a long text at once: cut at the end of a line, of a sentence or of a word. */
fun speechParts(text: String, limit: Int): List<String> {
    val parts = mutableListOf<String>()
    var rest = text.trim()
    while (rest.length > limit) {
        val start = rest.take(limit)
        val end = listOf("\n", ". ", " ").map { start.lastIndexOf(it) + it.length }.firstOrNull { it > limit / 2 } ?: limit
        parts += rest.take(end).trim()
        rest = rest.drop(end).trim()
    }
    return (parts + rest).filter { it.isNotEmpty() }
}
