package dev.breno5g.tama

import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

class Unauthorized : IOException("the hub refused the token")

class HubClient(private val pairing: Pairing) {
    private val connectTimeoutMs = 10_000

    // Sending a message waits for Claude Code to take it.
    private val answerTimeoutMs = 20_000

    fun openNotices(): HttpURLConnection = connect("/api/notices").apply { readTimeout = NOTICES_SILENCE_MS.toInt() }

    /** Calls [onNotices] for each update and [onAlive] for anything received, until the connection ends. */
    fun follow(connection: HttpURLConnection, onAlive: () -> Unit, onNotices: (Notices) -> Unit) {
        if (connection.responseCode == HttpURLConnection.HTTP_UNAUTHORIZED) throw Unauthorized()
        if (connection.responseCode != HttpURLConnection.HTTP_OK) throw IOException("HTTP ${connection.responseCode}")
        onAlive()
        connection.inputStream.bufferedReader().forEachLine { line ->
            onAlive()
            if (line.startsWith("data: ")) onNotices(Notices.parse(line.removePrefix("data: ")))
        }
    }

    /** Changes the token of the pairing for one of this phone's own. */
    fun register(name: String): Pairing {
        val connection = connect("/api/devices")
        try {
            connection.readTimeout = connectTimeoutMs
            send(connection, JSONObject().put("name", name))
            if (connection.responseCode == HttpURLConnection.HTTP_UNAUTHORIZED) throw Unauthorized()
            if (connection.responseCode != HttpURLConnection.HTTP_OK) throw IOException("HTTP ${connection.responseCode}")
            val answer = connection.inputStream.bufferedReader().use { it.readText() }
            return pairing.copy(token = JSONObject(answer).getString("token"))
        } finally {
            connection.disconnect()
        }
    }

    private fun send(connection: HttpURLConnection, body: JSONObject) {
        connection.requestMethod = "POST"
        connection.doOutput = true
        connection.setRequestProperty("Content-Type", "application/json")
        connection.outputStream.use { it.write(body.toString().toByteArray()) }
    }

    /** An image of the computer. */
    fun image(path: String) = get("/api/files?dir=/&path=${URLEncoder.encode(path, "UTF-8")}")

    fun get(path: String): ByteArray {
        val connection = connect(path)
        try {
            connection.readTimeout = answerTimeoutMs
            if (connection.responseCode != HttpURLConnection.HTTP_OK) throw IOException("HTTP ${connection.responseCode}")
            return connection.inputStream.use { it.readBytes() }
        } finally {
            connection.disconnect()
        }
    }

    /** Returns null when it worked, or the hub's reason. */
    fun post(path: String, body: JSONObject): String? {
        val connection = connect(path)
        try {
            connection.readTimeout = answerTimeoutMs
            send(connection, body)
            if (connection.responseCode in 200..299) return null
            val answer = connection.errorStream?.bufferedReader()?.use { it.readText() }.orEmpty()
            val reason = runCatching { JSONObject(answer).getString("error") }.getOrDefault("")
            return reason.ifEmpty { "HTTP ${connection.responseCode}" }
        } finally {
            connection.disconnect()
        }
    }

    private fun connect(path: String) = (URL(pairing.url(path)).openConnection() as HttpURLConnection).apply {
        connectTimeout = connectTimeoutMs
        setRequestProperty("Authorization", "Bearer ${pairing.token}")
    }

    companion object {
        /** The hub speaks at least every 4 minutes; longer silence means a dead connection. */
        const val NOTICES_SILENCE_MS = 9 * 60 * 1000L
    }
}
