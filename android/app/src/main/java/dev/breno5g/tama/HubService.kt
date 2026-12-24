package dev.breno5g.tama

import android.annotation.SuppressLint
import android.app.AlarmManager
import android.app.Application
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.RemoteInput
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.Network
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.util.concurrent.Executors
import java.util.concurrent.Semaphore
import java.util.concurrent.TimeUnit

class TamaApp : Application() {
    override fun onCreate() {
        super.onCreate()
        Notifier.createChannels(this)
    }
}

/** Keeps the connection to the hub, and sends the answers given in notifications. */
class HubService : Service() {
    private lateinit var notifier: Notifier
    private lateinit var wakeLock: PowerManager.WakeLock
    private val answers = Executors.newSingleThreadExecutor()
    private val retryNow = Semaphore(0)
    private var follower: Thread? = null

    @Volatile private var following: Pairing? = null
    @Volatile private var connection: HttpURLConnection? = null
    @Volatile private var aliveAt = 0L
    @Volatile private var status = R.string.connecting

    private val networkCallback = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) = reconnect()
    }

    override fun onCreate() {
        super.onCreate()
        notifier = Notifier(this)
        wakeLock = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "tama:hub")
            .apply { setReferenceCounted(false) }
        getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(networkCallback)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        startForeground(Notifier.CONNECTION_ID, notifier.connection(status))
        val pairing = Pairing.load(this) ?: run {
            stopSelf()
            return START_NOT_STICKY
        }
        if (intent?.action == ANSWER) answer(pairing, intent) else notifier.refresh()
        if (pairing != following) {
            follower?.interrupt()
            connection?.disconnect()
            following = pairing
            follower = Thread({ follow(pairing) }, "hub").apply { start() }
        } else if (SystemClock.elapsedRealtime() - aliveAt > HubClient.NOTICES_SILENCE_MS) {
            reconnect()
        }
        scheduleCheck()
        return START_STICKY
    }

    override fun onDestroy() {
        getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(networkCallback)
        follower?.interrupt()
        connection?.disconnect()
        answers.shutdown()
        notifier.close()
        super.onDestroy()
    }

    override fun onBind(intent: Intent?) = null

    private fun follow(pairing: Pairing) {
        val client = HubClient(pairing)
        var retryMs = FIRST_RETRY_MS
        while (!Thread.currentThread().isInterrupted) {
            try {
                val opened = client.openNotices().also { connection = it }
                client.follow(opened, onAlive = {
                    // Enough to finish handling what woke the phone up.
                    wakeLock.acquire(AWAKE_MS)
                    aliveAt = SystemClock.elapsedRealtime()
                    retryMs = FIRST_RETRY_MS
                    setStatus(R.string.connected)
                }, onNotices = {
                    notifier.show(it)
                    UsageWidget.refreshSometimes(this)
                })
            } catch (_: Unauthorized) {
                setStatus(R.string.unauthorized)
                return
            } catch (e: Exception) {
                // Any other failure, a malformed message included, is retried.
                Log.w(TAG_LOG, "connection lost: $e")
            } finally {
                connection?.disconnect()
            }
            if (following != pairing) return
            try {
                // A short drop is not worth a word.
                if (!retryNow.tryAcquire(retryMs, TimeUnit.MILLISECONDS)) retryMs = minOf(retryMs * 2, LAST_RETRY_MS)
                if (retryMs > FIRST_RETRY_MS) setStatus(R.string.connecting)
                retryNow.drainPermits()
            } catch (_: InterruptedException) {
                return
            }
        }
    }

    private fun setStatus(latest: Int) {
        if (status == latest) return
        status = latest
        getSystemService(NotificationManager::class.java).notify(Notifier.CONNECTION_ID, notifier.connection(latest))
    }

    private fun reconnect() {
        retryNow.release()
        // Closing it makes the follower's read fail; not on the main thread, where sockets may not be touched.
        connection?.let { stale -> Thread { stale.disconnect() }.start() }
    }

    /** While the phone sleeps no timer runs, so an alarm notices a connection that died silently. */
    private fun scheduleCheck() {
        val check = PendingIntent.getForegroundService(this, 0, Intent(this, HubService::class.java), PendingIntent.FLAG_IMMUTABLE)
        val at = SystemClock.elapsedRealtime() + CHECK_EVERY_MS
        getSystemService(AlarmManager::class.java).setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, at, check)
    }

    private fun answer(pairing: Pairing, intent: Intent) {
        val tag = intent.getStringExtra(TAG) ?: return
        val path = intent.getStringExtra(PATH) ?: return
        val id = intent.getIntExtra(ID, 0)
        val typed = RemoteInput.getResultsFromIntent(intent)?.getCharSequence(REPLY)?.toString()?.trim()
        val question = intent.getStringExtra(QUESTION)
        val body = when {
            typed.isNullOrEmpty() -> JSONObject(intent.getStringExtra(BODY) ?: return)
            question != null -> JSONObject().put("decision", "answer").put("answers", JSONObject().put(question, typed))
            else -> JSONObject().put("text", typed)
        }
        notifier.answering(tag, id, isTyped = !typed.isNullOrEmpty())
        wakeLock.acquire(ANSWER_AWAKE_MS)
        answers.execute {
            val failure = try {
                HubClient(pairing).post(path, body)?.let(::explain)
            } catch (e: IOException) {
                Log.w(TAG_LOG, "answer not confirmed: $e")
                getString(R.string.error_offline)
            }
            notifier.answered(tag, id, typed ?: intent.getStringExtra(LABEL).orEmpty(), failure)
        }
    }

    private fun explain(reason: String) = when (reason) {
        "already answered" -> getString(R.string.error_gone)
        "waiting" -> getString(R.string.error_waiting)
        "dialog" -> getString(R.string.error_dialog)
        "gone", "no_terminal" -> getString(R.string.error_terminal)
        "not_working" -> getString(R.string.error_not_working)
        "still_working" -> getString(R.string.error_still_working)
        "no_session" -> getString(R.string.error_no_session)
        "unconfirmed" -> getString(R.string.error_unconfirmed)
        else -> getString(R.string.error_other, reason)
    }

    companion object {
        const val ANSWER = "dev.breno5g.tama.ANSWER"
        const val PATH = "path"
        const val BODY = "body"
        const val QUESTION = "question"
        const val LABEL = "label"
        const val REPLY = "reply"
        const val TAG = "tag"
        const val ID = "id"
        private const val TAG_LOG = "tama"
        private const val FIRST_RETRY_MS = 2_000L
        private const val LAST_RETRY_MS = 60_000L
        private const val AWAKE_MS = 5_000L
        private const val ANSWER_AWAKE_MS = 35_000L
        private const val CHECK_EVERY_MS = 10 * 60 * 1000L

        fun start(context: Context) {
            if (Pairing.load(context) != null) context.startForegroundService(Intent(context, HubService::class.java))
        }
    }
}

/** After a reboot or an update. Not exported, and starting twice is harmless, so the action is not checked. */
@SuppressLint("UnsafeProtectedBroadcastReceiver")
class StartReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) = HubService.start(context)
}
