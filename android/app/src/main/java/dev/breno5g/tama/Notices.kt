package dev.breno5g.tama

import org.json.JSONArray
import org.json.JSONObject

/** What the hub says is worth a notification. */
data class Notices(
    val requests: List<Request>,
    val finished: List<Finished>,
    val working: List<Working>,
    val alerts: List<Alert>,
    val jobs: List<Job>,
) {
    companion object {
        fun parse(json: String): Notices {
            val notices = JSONObject(json)
            return Notices(
                notices.getJSONArray("requests").objects().map(Request::parse),
                notices.getJSONArray("finished").objects().map(Finished::parse),
                notices.getJSONArray("working").objects().map(Working::parse),
                notices.getJSONArray("alerts").objects().map(Alert::parse),
                notices.getJSONArray("jobs").objects().map(Job::parse),
            )
        }
    }
}

data class Request(val id: String, val sessionId: String, val project: String, val tool: String, val ask: Ask) {
    companion object {
        fun parse(json: JSONObject) = Request(
            id = json.getString("id"),
            sessionId = json.getString("session_id"),
            project = projectName(json.getString("cwd")),
            tool = json.getString("tool_name"),
            ask = Ask.parse(json.getString("tool_name"), json.getJSONObject("tool_input")),
        )
    }
}

/** What can be answered without opening the session. */
sealed interface Ask {
    data class Permission(val detail: String) : Ask
    data class Question(val text: String, val options: List<String>) : Ask
    data class Plan(val text: String) : Ask

    /** Not everything fits in a notification, so nothing is answered from it. */
    data object OpenToRead : Ask

    companion object {
        // Android cuts longer text: "Permitir" must never sit under a command the user cannot see whole.
        private const val MAX_CHARS = 300
        private const val MAX_LINES = 6

        private fun fits(text: String) = text.length <= MAX_CHARS && text.lines().size <= MAX_LINES

        fun parse(tool: String, input: JSONObject): Ask = when (tool) {
            "AskUserQuestion" -> parseQuestion(input.getJSONArray("questions"))
            "ExitPlanMode" -> Plan(input.optString("plan"))
            else -> {
                val detail = if (tool == "Bash") input.getString("command") else input.toString(2)
                if (fits(detail)) Permission(detail) else OpenToRead
            }
        }

        private fun parseQuestion(questions: JSONArray): Ask {
            val question = questions.objects().singleOrNull() ?: return OpenToRead
            val options = question.optJSONArray("options")?.objects().orEmpty().map { it.getString("label") }
            val text = question.getString("question")
            return if (fits((listOf(text) + options).joinToString("\n"))) Question(text, options) else OpenToRead
        }
    }
}

data class Finished(
    val sessionId: String,
    val project: String,
    val hasFailed: Boolean,
    val message: String,
    val canReply: Boolean,
    val finishedAt: Long,
    /** The next prompt, as Claude Code suggests it a moment after the turn. */
    val suggestion: String?,
) {
    /** Each turn has its own notification. */
    val tag get() = "$sessionId@$finishedAt"

    companion object {
        fun parse(json: JSONObject) = Finished(
            sessionId = json.getString("session_id"),
            project = projectName(json.getString("cwd")),
            hasFailed = json.getString("status") == "failed",
            message = json.stringOrNull("last_message").orEmpty(),
            canReply = json.getBoolean("has_terminal"),
            finishedAt = json.getLong("finished_at"),
            suggestion = json.stringOrNull("suggestion"),
        )
    }
}

data class Working(val sessionId: String, val project: String, val prompt: String, val startedAt: Long) {
    companion object {
        fun parse(json: JSONObject) = Working(
            sessionId = json.getString("session_id"),
            project = projectName(json.getString("cwd")),
            prompt = json.stringOrNull("prompt").orEmpty(),
            startedAt = json.getLong("started_at"),
        )
    }
}

/** What a script said. */
data class Alert(
    val id: String,
    val title: String?,
    val origin: String?,
    val text: String,
    val isError: Boolean,
    val isSilent: Boolean,
    val url: String? = null,
    /** A file on the computer. */
    val image: String? = null,
) {
    companion object {
        fun parse(json: JSONObject) = Alert(
            id = json.getString("id"),
            title = json.stringOrNull("title"),
            origin = json.stringOrNull("origin"),
            text = json.getString("text"),
            isError = json.getBoolean("is_error"),
            isSilent = json.getBoolean("is_silent"),
            url = json.stringOrNull("url")?.takeIf { it.startsWith("https://") || it.startsWith("http://") },
            image = json.stringOrNull("image"),
        )
    }
}

/** A long task of a script. */
data class Job(val id: String, val title: String, val text: String, val percent: Int?, val startedAt: Long) {
    companion object {
        fun parse(json: JSONObject) = Job(
            id = json.getString("id"),
            title = json.getString("title"),
            text = json.stringOrNull("text").orEmpty(),
            percent = if (json.isNull("percent")) null else json.getInt("percent"),
            startedAt = json.getLong("started_at"),
        )
    }
}

fun projectName(cwd: String) = cwd.trimEnd('/').substringAfterLast('/').ifEmpty { cwd }

private fun JSONObject.stringOrNull(name: String) = if (isNull(name)) null else getString(name)

private fun JSONArray.objects() = List(length(), ::getJSONObject)
