package dev.breno5g.tama

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.RemoteInput
import android.content.Context
import android.content.Intent
import android.graphics.drawable.Icon
import android.net.Uri
import android.os.Bundle
import org.json.JSONObject

/** Turns notices into notifications, and only alerts once for each. */
class Notifier(private val context: Context) {
    private val manager = context.getSystemService(NotificationManager::class.java)
    private val seen = context.getSharedPreferences("seen", Context.MODE_PRIVATE)
    private val shownRequests = mutableMapOf<String, Request>()
    private val shownFinished = mutableMapOf<String, Finished>()
    private val shownWorking = mutableMapOf<String, Working>()
    private val shownJobs = mutableMapOf<String, Job>()
    private val answeredTags = mutableSetOf<String>()

    fun connection(text: Int): Notification = Notification.Builder(context, CONNECTION)
        .setSmallIcon(R.drawable.ic_notification)
        .setContentTitle(context.getString(text))
        .setContentIntent(open(null))
        .setOngoing(true)
        .build()

    @Synchronized
    fun show(notices: Notices) {
        val requests = notices.requests.associateBy { it.id }
        (activeTags(REQUEST_ID) - requests.keys).forEach { remove(it, REQUEST_ID) }
        requests.filterKeys { it !in shownRequests }.values.forEach { post(it) }
        shownRequests.replaceWith(requests)

        val working = notices.working.associateBy { it.sessionId }
        (activeTags(WORKING_ID) - working.keys).forEach { remove(it, WORKING_ID) }
        // Compared whole: a new turn of the same session restarts the clock.
        working.filter { (tag, turn) -> shownWorking[tag] != turn }.values.forEach { post(it) }
        shownWorking.replaceWith(working)

        val finished = notices.finished.associateBy { it.tag }
        (activeTags(FINISHED_ID) - finished.keys).forEach { remove(it, FINISHED_ID) }
        val visible = activeTags(FINISHED_ID) - answeredTags
        finished.filter { (tag, turn) -> tag in visible && shownFinished[tag] != turn }.values.forEach { post(it) }
        shownFinished.replaceWith(finished)
        unseen(SEEN_FINISHED, finished).forEach { post(it) }

        val jobs = notices.jobs.associateBy { it.id }
        (activeTags(JOB_ID) - jobs.keys).forEach { remove(it, JOB_ID) }
        jobs.filter { (tag, job) -> shownJobs[tag] != job }.values.forEach { post(it) }
        shownJobs.replaceWith(jobs)

        val alerts = notices.alerts.associateBy { it.id }
        (activeTags(ALERT_ID) - alerts.keys).forEach { remove(it, ALERT_ID) }
        unseen(SEEN_ALERTS, alerts).forEach { post(it) }
    }

    /** Remembered across restarts, or every reconnection would alert again. */
    private fun <T> unseen(key: String, current: Map<String, T>): List<T> {
        val before = seen.getStringSet(key, null)
        if (before == current.keys) return emptyList()
        seen.edit().putStringSet(key, current.keys.toSet()).apply()
        // On the first connection everything is old news.
        return if (before == null) emptyList() else current.filterKeys { it !in before }.values.toList()
    }

    /** Replaces the buttons while the answer travels; Android keeps a reply spinning until this. */
    @Synchronized
    fun answering(tag: String, id: Int, isTyped: Boolean) {
        if (isTyped) answeredTags += tag
        update(tag, id, context.getString(R.string.sending), withActions = false)
    }

    @Synchronized
    fun answered(tag: String, id: Int, answer: String, failure: String?) {
        if (failure == null && id == REQUEST_ID) return remove(tag, id)
        update(tag, id, failure ?: context.getString(R.string.sent, answer), withActions = failure != null)
    }

    private fun update(tag: String, id: Int, status: String, withActions: Boolean) {
        // Withdrawn in the meantime: nothing left to update.
        when (id) {
            REQUEST_ID -> shownRequests[tag]?.let { post(it, status, withActions) }
            WORKING_ID -> shownWorking[tag]?.let { post(it, status, withActions) }
            else -> shownFinished[tag]?.let { post(it, status, withActions) }
        } ?: remove(tag, id)
    }

    /**
     * Right after a reply typed in a notification, Android marks it to stay on
     * screen and ignores `cancel`. An update clears the mark, and the timeout
     * makes Android itself remove it.
     */
    private fun remove(tag: String, id: Int) {
        val shown = manager.activeNotifications.find { it.tag == tag && it.id == id }?.notification ?: return
        // Android gives every notification a timeout of days: only this one means it is already leaving.
        if (shown.timeoutAfter == ANSWERED_LINGER_MS) return
        if (!answeredTags.remove(tag)) return manager.cancel(tag, id)
        val last = Notification.Builder.recoverBuilder(context, shown)
            .setActions()
            .setSubText(context.getString(R.string.answered))
            .setTimeoutAfter(ANSWERED_LINGER_MS)
        manager.notify(tag, id, last.build())
    }

    private fun post(request: Request, status: String? = null, withActions: Boolean = true) {
        val (title, text) = when (val ask = request.ask) {
            is Ask.Permission -> context.getString(R.string.wants_permission, request.project, request.tool) to ask.detail
            is Ask.Question -> context.getString(R.string.asks, request.project) to
                (listOf(ask.text) + ask.options.map { "• $it" }).joinToString("\n")
            is Ask.Plan -> context.getString(R.string.has_plan, request.project) to ask.text
            Ask.OpenToRead -> context.getString(R.string.wants_permission, request.project, request.tool) to
                context.getString(R.string.open_to_read)
        }
        val builder = builder(REQUESTS, title, text, R.string.hidden_request, request.sessionId.ifEmpty { null }, status)
        if (withActions) actions(request).forEach(builder::addAction)
        manager.notify(request.id, REQUEST_ID, builder.build())
    }

    private fun post(finished: Finished, status: String? = null, withActions: Boolean = true) {
        val title = context.getString(if (finished.hasFailed) R.string.failed else R.string.finished, finished.project)
        val builder = builder(FINISHED, title, finished.message, R.string.hidden_finished, finished.sessionId, status)
        if (withActions && finished.canReply) {
            val target = Target(finished.tag, FINISHED_ID, "/api/sessions/${finished.sessionId}/message")
            builder.addAction(reply(target, listOfNotNull(finished.suggestion), editsChoice = true))
        }
        if (withActions) builder.addAction(mute(finished.tag, FINISHED_ID, finished.sessionId))
        manager.notify(finished.tag, FINISHED_ID, builder.build())
    }

    private fun post(working: Working, status: String? = null, withActions: Boolean = true) {
        val title = context.getString(R.string.working, working.project)
        val builder = ongoing(
            builder(WORKING, title, working.prompt, R.string.hidden_working, working.sessionId, status),
            working.startedAt,
        )
        if (withActions) {
            val target = Target(working.sessionId, WORKING_ID, "/api/sessions/${working.sessionId}/stop")
            builder.addAction(button(target, R.string.stop, JSONObject()))
            builder.addAction(mute(working.sessionId, WORKING_ID, working.sessionId))
        }
        manager.notify(working.sessionId, WORKING_ID, builder.build())
    }

    private fun post(alert: Alert) {
        val name = alert.title ?: alert.origin ?: context.getString(R.string.app_name)
        val title = if (alert.isError) context.getString(R.string.alert_error, name) else name
        val channel = if (alert.isSilent) SILENT else ALERTS
        val origin = alert.origin.takeIf { alert.title != null }
        manager.notify(alert.id, ALERT_ID, builder(channel, title, alert.text, R.string.hidden_alert, null, origin).build())
    }

    private fun post(job: Job) {
        val status = job.percent?.let { "$it%" }
        val builder = builder(WORKING, job.title, job.text, R.string.hidden_job, null, status)
            .setProgress(100, job.percent ?: 0, job.percent == null)
        manager.notify(job.id, JOB_ID, ongoing(builder, job.startedAt).build())
    }

    private fun ongoing(builder: Notification.Builder, startedAt: Long) = builder
        .setOngoing(true)
        // The phone counts by itself: no message has to wake it up.
        .setUsesChronometer(true)
        .setShowWhen(true)
        .setWhen(startedAt * 1000)
        // Android 16 may show it in the status bar and first on the lock screen.
        .addExtras(Bundle().apply { putBoolean("android.requestPromotedOngoing", true) })

    private fun mute(tag: String, id: Int, sessionId: String) =
        button(Target(tag, id, "/api/sessions/$sessionId/mute"), R.string.mute, JSONObject().put("is_muted", true))

    private fun builder(channel: String, title: String, text: String, hidden: Int, sessionId: String?, status: String?): Notification.Builder {
        val base = { Notification.Builder(context, channel).setSmallIcon(R.drawable.ic_notification) }
        return base()
            .setContentTitle(title)
            .setContentText(text)
            .setStyle(Notification.BigTextStyle().bigText(text))
            .setSubText(status)
            .setContentIntent(open(sessionId))
            .setOnlyAlertOnce(true)
            .setAutoCancel(channel != REQUESTS && channel != WORKING)
            .setCategory(if (channel == REQUESTS) Notification.CATEGORY_CALL else Notification.CATEGORY_STATUS)
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setPublicVersion(base().setContentTitle(context.getString(hidden)).build())
    }

    private data class Target(val tag: String, val id: Int, val path: String)

    private fun actions(request: Request): List<Notification.Action> {
        val target = Target(request.id, REQUEST_ID, "/api/requests/${request.id}")
        return when (val ask = request.ask) {
            is Ask.Permission -> listOf(
                button(target, R.string.deny, JSONObject().put("decision", "deny")),
                button(target, R.string.allow, JSONObject().put("decision", "allow")),
            )
            is Ask.Question -> listOf(reply(target, ask.options, ask.text))
            is Ask.Plan, Ask.OpenToRead -> emptyList()
        }
    }

    private fun button(target: Target, label: Int, body: JSONObject): Notification.Action {
        val name = context.getString(label)
        val intent = answerIntent(target, name).putExtra(HubService.BODY, body.toString())
        return action(name, PendingIntent.getForegroundService(context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)).build()
    }

    private fun reply(target: Target, choices: List<String>, question: String? = null, editsChoice: Boolean = false): Notification.Action {
        val name = context.getString(R.string.reply)
        val intent = answerIntent(target, name).putExtra(HubService.QUESTION, question)
        // Mutable so Android can add the typed text; the intent is explicit.
        val pending = PendingIntent.getForegroundService(context, 0, intent, PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        val input = RemoteInput.Builder(HubService.REPLY).setLabel(name).setChoices(choices.toTypedArray())
            .setEditChoicesBeforeSending(
                if (editsChoice) RemoteInput.EDIT_CHOICES_BEFORE_SENDING_ENABLED else RemoteInput.EDIT_CHOICES_BEFORE_SENDING_AUTO,
            )
            .build()
        return action(name, pending).addRemoteInput(input).build()
    }

    // Answering runs things on the computer, so a locked phone asks to be unlocked first.
    private fun action(name: String, intent: PendingIntent) =
        Notification.Action.Builder(null as Icon?, name, intent).setAuthenticationRequired(true)

    // The data makes each PendingIntent distinct: extras do not count.
    private fun answerIntent(target: Target, name: String) = Intent(context, HubService::class.java)
        .setAction(HubService.ANSWER)
        .setData(Uri.fromParts("answer", target.path, "${target.id}"))
        .putExtra(HubService.PATH, target.path)
        .putExtra(HubService.LABEL, name)
        .putExtra(HubService.TAG, target.tag)
        .putExtra(HubService.ID, target.id)

    private fun open(sessionId: String?): PendingIntent {
        val intent = Intent(context, MainActivity::class.java)
            .setData(sessionId?.let { Uri.fromParts("session", it, null) })
            .putExtra(MainActivity.SESSION, sessionId)
        return PendingIntent.getActivity(context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }

    private fun activeTags(id: Int) = manager.activeNotifications.filter { it.id == id }.mapNotNull { it.tag }.toSet()

    companion object {
        const val CONNECTION_ID = 1
        const val REQUEST_ID = 2
        const val FINISHED_ID = 3
        const val WORKING_ID = 4
        const val JOB_ID = 5
        const val ALERT_ID = 6
        private const val CONNECTION = "connection"
        private const val REQUESTS = "requests"
        private const val FINISHED = "finished"
        private const val WORKING = "working"
        private const val ALERTS = "alerts"
        private const val SILENT = "silent"
        private const val SEEN_FINISHED = "finished"
        private const val SEEN_ALERTS = "alerts"
        private const val ANSWERED_LINGER_MS = 1_500L

        fun createChannels(context: Context) {
            context.getSystemService(NotificationManager::class.java).createNotificationChannels(
                listOf(
                    NotificationChannel(REQUESTS, context.getString(R.string.channel_requests), NotificationManager.IMPORTANCE_HIGH),
                    NotificationChannel(FINISHED, context.getString(R.string.channel_finished), NotificationManager.IMPORTANCE_DEFAULT),
                    NotificationChannel(ALERTS, context.getString(R.string.channel_alerts), NotificationManager.IMPORTANCE_DEFAULT),
                    NotificationChannel(SILENT, context.getString(R.string.channel_silent), NotificationManager.IMPORTANCE_LOW),
                    NotificationChannel(WORKING, context.getString(R.string.channel_working), NotificationManager.IMPORTANCE_LOW),
                    NotificationChannel(CONNECTION, context.getString(R.string.channel_connection), NotificationManager.IMPORTANCE_MIN),
                ),
            )
        }
    }
}

private fun <K, V> MutableMap<K, V>.replaceWith(other: Map<K, V>) {
    clear()
    putAll(other)
}
