package dev.breno5g.tama

import android.content.ComponentName
import android.content.Context
import android.content.pm.PackageManager

/** The pet on the icon of the app and on its notifications. Android remembers it, as which launcher entry is on. */
enum class AppIcon(private val entry: String, private val isDefault: Boolean, val notification: Int) {
    OWL("MainActivity", true, R.drawable.ic_notification),
    CAT("CatIcon", false, R.drawable.ic_notification_cat);

    private fun component(context: Context) = ComponentName(context.packageName, "dev.breno5g.tama.$entry")

    private fun isOn(context: Context) = when (context.packageManager.getComponentEnabledSetting(component(context))) {
        PackageManager.COMPONENT_ENABLED_STATE_DEFAULT -> isDefault
        PackageManager.COMPONENT_ENABLED_STATE_ENABLED -> true
        else -> false
    }

    companion object {
        fun current(context: Context) = entries.lastOrNull { it.isOn(context) } ?: OWL

        fun use(context: Context, icon: AppIcon) {
            if (current(context) == icon) return
            val turn = { each: AppIcon, state: Int ->
                context.packageManager.setComponentEnabledSetting(each.component(context), state, PackageManager.DONT_KILL_APP)
            }
            // The new one first: with none on, the launcher would take the app for removed.
            turn(icon, PackageManager.COMPONENT_ENABLED_STATE_ENABLED)
            entries.filter { it != icon }.forEach { turn(it, PackageManager.COMPONENT_ENABLED_STATE_DISABLED) }
        }
    }
}
