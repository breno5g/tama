package dev.breno5g.tama

import android.content.Context

/** The hub this phone talks to. The token lets it run commands on that computer. */
data class Pairing(val address: String, val token: String) {
    fun url(path: String) = "http://$address$path"

    companion object {
        private val LINK = Regex("""tama://(100\.(\d{1,3})\.\d{1,3}\.\d{1,3}:\d{1,5})/([0-9a-f]{64})""")

        /** Only Tailscale addresses (100.64.0.0/10): the connection has no encryption of its own. */
        fun parse(link: String): Pairing? {
            val (address, secondByte, token) = LINK.matchEntire(link)?.destructured ?: return null
            return Pairing(address, token).takeIf { secondByte.toInt() in 64..127 }
        }

        private fun preferences(context: Context) = context.getSharedPreferences("pairing", Context.MODE_PRIVATE)

        fun load(context: Context): Pairing? {
            val saved = preferences(context)
            return Pairing(saved.getString("address", null) ?: return null, saved.getString("token", null) ?: return null)
        }

        fun save(context: Context, pairing: Pairing) {
            preferences(context).edit().putString("address", pairing.address).putString("token", pairing.token).apply()
        }
    }
}
