package dev.breno5g.tama

import android.content.Context
import android.view.LayoutInflater
import android.view.View
import android.widget.Button
import android.widget.FrameLayout
import android.widget.TextView

/** What a phone without access shows: how to get it, and what went wrong the last time. */
class PairingScreen(context: Context, private val onScan: () -> Unit, private val onPaste: () -> Unit) {
    val view: View = LayoutInflater.from(context).inflate(R.layout.pairing, FrameLayout(context), false)
    private val message = view.findViewById<TextView>(R.id.message)
    private val primary = view.findViewById<Button>(R.id.primary)
    private val secondary = view.findViewById<Button>(R.id.secondary)

    /** With [onRetry], trying the same code again comes first, and reading another one second. */
    fun ask(text: Int, isFailure: Boolean, onRetry: (() -> Unit)?) {
        say(text, if (isFailure) R.color.failed else R.color.text_muted, canAct = true)
        primary.setText(if (onRetry == null) R.string.scan else R.string.retry)
        primary.setOnClickListener { (onRetry ?: onScan)() }
        secondary.setText(if (onRetry == null) R.string.paste_link else R.string.scan_other)
        secondary.setOnClickListener { (if (onRetry == null) onPaste else onScan)() }
    }

    fun wait(text: Int) = say(text, R.color.text_muted, canAct = false)

    private fun say(text: Int, color: Int, canAct: Boolean) {
        message.setText(text)
        message.setTextColor(view.context.getColor(color))
        for (button in listOf(primary, secondary)) {
            button.isEnabled = canAct
            button.alpha = if (canAct) 1f else 0.4f
        }
    }
}
