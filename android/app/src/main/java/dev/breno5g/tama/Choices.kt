package dev.breno5g.tama

import android.content.Context

/** What the user chose about notifications on this phone. */
class Choices(context: Context) {
    /** With the app on screen: as always, without a sound, or none. */
    enum class InApp { ALERT, QUIET, OFF }

    /** What tapping a notification opens. */
    enum class Tap { CHAT, ITEM }

    private val saved = context.getSharedPreferences("choices", Context.MODE_PRIVATE)

    var inApp: InApp
        get() = choiceOf<InApp>(saved.getString("in_app", null)) ?: InApp.ALERT
        set(choice) = saved.edit().putString("in_app", choice.name).apply()

    var tap: Tap
        get() = choiceOf<Tap>(saved.getString("tap", null)) ?: Tap.CHAT
        set(choice) = saved.edit().putString("tap", choice.name).apply()
}

inline fun <reified T : Enum<T>> choiceOf(name: String?): T? = enumValues<T>().find { it.name.equals(name, ignoreCase = true) }

private val LINKED = Regex("""tama://open(/[sp]/[\w-]+|/t/[^/?#]+(/\d+)?)""")

/** From tama://open/s/<session>, /p/<pane> or /t/<tmux session>/<window>. It only shows something, so any app may ask. */
fun linkedPlace(link: String) = LINKED.matchEntire(link)?.groupValues?.get(1)

const val SHORTCUT = "dev.breno5g.tama.Shortcut"

/** What the shortcuts of the app icon open. */
fun shortcutPlace(link: String) = link.removePrefix("tama://shortcut").takeIf { it in setOf("/last", "/dictate", "/board") }

/** Where the page goes after a tap. What belongs to no session only exists in the list. */
fun placeOf(tap: Choices.Tap, sessionId: String?, itemId: String?) = when {
    itemId != null && (tap == Choices.Tap.ITEM || sessionId == null) -> "/n/$itemId"
    sessionId != null -> "/s/$sessionId"
    else -> null
}
