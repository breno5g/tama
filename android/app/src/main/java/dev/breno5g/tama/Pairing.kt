package dev.breno5g.tama

import android.content.Context
import android.util.Log
import java.security.GeneralSecurityException

/** The hub this phone talks to. The token lets it run commands on that computer. */
data class Pairing(val address: String, val token: String) {
    fun url(path: String) = "http://$address$path"

    companion object {
        private const val PLACE = """(100\.(\d{1,3})\.\d{1,3}\.\d{1,3}:\d{1,5})"""
        private const val TOKEN = "([0-9a-f]{64})"
        private val APP_LINK = Regex("tama://$PLACE/$TOKEN")

        /** What the QR code holds, which a browser also opens. */
        private val PAGE_LINK = Regex("http://$PLACE/#$TOKEN")

        /** Only Tailscale addresses (100.64.0.0/10): the connection has no encryption of its own. */
        fun parse(link: String): Pairing? {
            val (address, secondByte, token) = (APP_LINK.matchEntire(link) ?: PAGE_LINK.matchEntire(link))?.destructured ?: return null
            return Pairing(address, token).takeIf { secondByte.toInt() in 64..127 }
        }

        private fun preferences(context: Context) = context.getSharedPreferences("pairing", Context.MODE_PRIVATE)

        fun load(context: Context): Pairing? {
            val saved = preferences(context)
            val address = saved.getString("address", null) ?: return null
            // Versions before 0.2 kept it as it is.
            saved.getString("token", null)?.let { return Pairing(address, it) }
            val encrypted = saved.getString("encrypted_token", null) ?: return null
            return try {
                Pairing(address, Vault.decrypt(encrypted))
            } catch (e: GeneralSecurityException) {
                Log.e("tama", "the saved token cannot be read; pair again", e)
                null
            }
        }

        /** Whether the token is this phone's own, and not one shared with others. */
        fun isDevice(context: Context) = preferences(context).contains("encrypted_token")

        fun saveDevice(context: Context, pairing: Pairing) {
            val encrypted = Vault.encrypt(pairing.token)
            preferences(context).edit()
                .putString("address", pairing.address)
                .putString("encrypted_token", encrypted)
                .remove("token")
                .apply()
        }
    }
}
