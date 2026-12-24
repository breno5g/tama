package dev.breno5g.tama

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.SystemClock
import android.util.Log
import android.widget.RemoteViews
import org.json.JSONArray
import org.json.JSONObject
import java.text.NumberFormat
import java.time.Instant
import java.time.ZoneId
import java.time.ZonedDateTime
import java.time.format.DateTimeFormatter
import java.util.Currency
import java.util.Locale

/** The limits of the plan and what today cost, on the home screen. */
class UsageWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        val pending = goAsync()
        Thread {
            try {
                update(context, manager)
            } finally {
                pending.finish()
            }
        }.start()
    }

    companion object {
        private const val AT_MOST_EVERY_MS = 2 * 60 * 1000L
        @Volatile private var refreshedAt = 0L

        /** Called when the hub has news, which is when the numbers change. */
        fun refreshSometimes(context: Context) {
            val now = SystemClock.elapsedRealtime()
            if (refreshedAt != 0L && now - refreshedAt < AT_MOST_EVERY_MS) return
            refreshedAt = now
            Thread { update(context, AppWidgetManager.getInstance(context) ?: return@Thread) }.start()
        }

        private fun update(context: Context, manager: AppWidgetManager) {
            val widget = ComponentName(context, UsageWidget::class.java)
            val ids = manager.getAppWidgetIds(widget)
            if (ids.isEmpty()) return
            val views = RemoteViews(context.packageName, R.layout.usage_widget)
            val again = Intent(context, UsageWidget::class.java).setAction(AppWidgetManager.ACTION_APPWIDGET_UPDATE)
                .putExtra(AppWidgetManager.EXTRA_APPWIDGET_IDS, ids)
            val flags = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
            views.setOnClickPendingIntent(R.id.widget, PendingIntent.getBroadcast(context, 0, again, flags))
            val pairing = Pairing.load(context)
            if (pairing == null) views.setTextViewText(R.id.seen, context.getString(R.string.widget_unpaired))
            else try {
                fill(context, views, HubClient(pairing))
            } catch (e: Exception) {
                // The last numbers stay.
                Log.w("tama", "widget: $e")
                views.setTextViewText(R.id.seen, context.getString(R.string.widget_offline))
                return manager.partiallyUpdateAppWidget(ids, views)
            }
            manager.updateAppWidget(ids, views)
        }

        private fun fill(context: Context, views: RemoteViews, hub: HubClient) {
            val now = ZonedDateTime.now()
            val limits = JSONObject(hub.get("/api/limits").decodeToString())
            val usage = JSONObject(hub.get("/api/usage?days=1&offset_secs=${now.offset.totalSeconds}").decodeToString())
            fun show(name: String, text: Int, bar: Int, known: Int, unknown: Int) {
                val window = limits.optJSONObject(name)
                val used = window?.getDouble("used_percentage")?.toInt() ?: 0
                val label = if (window == null) context.getString(unknown) else context.getString(known, used, moment(window.getLong("resets_at"), now))
                views.setTextViewText(text, label)
                views.setProgressBar(bar, 100, used, false)
            }
            show("five_hour", R.id.five_hour, R.id.five_hour_bar, R.string.widget_five_hour, R.string.widget_unknown_five_hour)
            show("seven_day", R.id.seven_day, R.id.seven_day_bar, R.string.widget_seven_day, R.string.widget_unknown_seven_day)
            val (cost, isWhole) = costOfToday(usage.getJSONArray("days"))
            val dollars = NumberFormat.getCurrencyInstance(Locale.forLanguageTag("pt-BR")).apply { currency = Currency.getInstance("USD") }
            views.setTextViewText(R.id.today, context.getString(if (isWhole) R.string.widget_today else R.string.widget_partial, dollars.format(cost)))
            views.setTextViewText(R.id.seen, context.getString(R.string.widget_at, now.format(HOUR)))
        }
    }
}

private val HOUR = DateTimeFormatter.ofPattern("HH:mm")
private val DAY = DateTimeFormatter.ofPattern("EEE HH:mm", Locale.forLanguageTag("pt-BR"))

/** The hour, with the day of the week when it is not today. */
fun moment(epochSecs: Long, now: ZonedDateTime, zone: ZoneId = now.zone): String {
    val at = Instant.ofEpochSecond(epochSecs).atZone(zone)
    return at.format(if (at.toLocalDate() == now.toLocalDate()) HOUR else DAY)
}

/** What today cost, and whether every model has a known price. */
fun costOfToday(days: JSONArray): Pair<Double, Boolean> {
    val today = (0 until days.length()).map(days::getJSONObject).filter { it.getInt("days_ago") == 0 }
    return today.sumOf { it.getDouble("cost") } to today.all { it.getBoolean("is_priced") }
}
