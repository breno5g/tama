package dev.breno5g.tama

import android.app.Activity
import android.content.Context
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import android.os.CancellationSignal
import android.os.SystemClock

/** Asks for the fingerprint, face or PIN when the app opens, if the user turned it on. */
object AppLock {
    private const val AUTHENTICATORS = Authenticators.BIOMETRIC_WEAK or Authenticators.DEVICE_CREDENTIAL

    /** Enough to choose a file or read a message in another app. */
    const val GRACE_MS = 60_000L

    private var isUnlocked = false
    private var leftAt: Long? = null

    private fun preferences(context: Context) = context.getSharedPreferences("lock", Context.MODE_PRIVATE)

    fun isOn(context: Context) = preferences(context).getBoolean("on", false)

    fun set(context: Context, on: Boolean) = preferences(context).edit().putBoolean("on", on).apply()

    /** Without a screen lock there would be no way in. */
    fun isPossible(context: Context) =
        context.getSystemService(BiometricManager::class.java).canAuthenticate(AUTHENTICATORS) == BiometricManager.BIOMETRIC_SUCCESS

    fun isLocked(context: Context) =
        isOn(context) && isPossible(context) && mustAsk(isUnlocked, leftAt, SystemClock.elapsedRealtime())

    fun mustAsk(isUnlocked: Boolean, leftAt: Long?, now: Long) =
        !isUnlocked || (leftAt != null && now - leftAt > GRACE_MS)

    fun entered() {
        isUnlocked = true
        leftAt = null
    }

    fun left() {
        if (leftAt == null) leftAt = SystemClock.elapsedRealtime()
    }

    fun ask(activity: Activity, onDone: (Boolean) -> Unit) {
        val callback = object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) = onDone(true)
            override fun onAuthenticationError(code: Int, message: CharSequence) = onDone(false)
        }
        BiometricPrompt.Builder(activity)
            .setTitle(activity.getString(R.string.unlock_title))
            .setAllowedAuthenticators(AUTHENTICATORS)
            .build()
            .authenticate(CancellationSignal(), activity.mainExecutor, callback)
    }
}
