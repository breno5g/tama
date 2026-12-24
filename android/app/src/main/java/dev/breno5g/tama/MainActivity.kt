package dev.breno5g.tama

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import android.util.Log
import android.view.Gravity
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.FrameLayout
import android.widget.TextView
import android.widget.Toast

/** Pairs the phone and shows the hub's page until the native screens exist. */
class MainActivity : Activity() {
    private lateinit var frame: FrameLayout
    private var page: WebView? = null
    private var chosenFiles: ValueCallback<Array<Uri>>? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        frame = FrameLayout(this)
        frame.setOnApplyWindowInsetsListener { view, insets ->
            val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime())
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            WindowInsets.CONSUMED
        }
        setContentView(frame)
        window.setDecorFitsSystemWindows(false)
        val darkIcons = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
        window.insetsController?.setSystemBarsAppearance(if (resources.configuration.isNightModeActive) 0 else darkIcons, darkIcons)
        show(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        show(intent)
    }

    // The manifest opts out of predictive back, which would need to know beforehand whether the page can go back.
    @SuppressLint("GestureBackNavigation")
    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        val page = page
        if (page?.canGoBack() == true) page.goBack() else moveTaskToBack(true)
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode != CHOOSE_FILES) return
        val several = data?.clipData?.let { clip -> List(clip.itemCount) { clip.getItemAt(it).uri } }
        // The page waits for an answer, also when nothing was chosen.
        chosenFiles?.onReceiveValue((several ?: listOfNotNull(data?.data)).toTypedArray())
        chosenFiles = null
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, results: IntArray) {
        askToStayConnected()
    }

    private fun show(intent: Intent) {
        val link = intent.data?.takeIf { it.scheme == "tama" }
        // Handled once: turning the screen or coming back must not ask again.
        setIntent(Intent())
        if (link != null) return confirmPairing(link.toString())
        val pairing = Pairing.load(this) ?: return showHowToPair()
        HubService.start(this)
        open(pairing, intent.getStringExtra(SESSION))
        askPermissions()
    }

    // Any page can open a tama:// link, so the user confirms the address.
    private fun confirmPairing(link: String) {
        val pairing = Pairing.parse(link)
        if (pairing == null) {
            Toast.makeText(this, R.string.bad_link, Toast.LENGTH_LONG).show()
            return show(Intent())
        }
        if (pairing == Pairing.load(this)) return show(Intent())
        AlertDialog.Builder(this)
            .setTitle(R.string.pair_title)
            .setMessage(getString(R.string.pair_message, pairing.address))
            .setNegativeButton(R.string.cancel) { _, _ -> show(Intent()) }
            .setPositiveButton(R.string.pair) { _, _ ->
                Pairing.save(this, pairing)
                page = null
                show(Intent())
            }
            .setCancelable(false)
            .show()
    }

    private fun showHowToPair() {
        val text = TextView(this).apply {
            setText(R.string.how_to_pair)
            textSize = 18f
            gravity = Gravity.CENTER
            val margin = (24 * resources.displayMetrics.density).toInt()
            setPadding(margin, margin, margin, margin)
        }
        frame.removeAllViews()
        frame.addView(text)
    }

    private fun open(pairing: Pairing, sessionId: String?) {
        val isOpen = page != null
        val page = page ?: createPage(pairing).also {
            page = it
            frame.removeAllViews()
            frame.addView(it)
        }
        val destination = sessionId?.let { "/s/$it" }.orEmpty()
        if (!isOpen || sessionId != null) page.loadUrl(pairing.url("/#${pairing.token}$destination"))
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun createPage(pairing: Pairing) = WebView(this).apply {
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.allowFileAccess = false
        settings.allowContentAccess = false
        settings.userAgentString += " tama-app"
        webChromeClient = object : WebChromeClient() {
            override fun onShowFileChooser(view: WebView, answer: ValueCallback<Array<Uri>>, params: FileChooserParams): Boolean {
                chosenFiles?.onReceiveValue(null)
                chosenFiles = answer
                val chooser = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
                    .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                startActivityForResult(chooser, CHOOSE_FILES)
                return true
            }
        }
        webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                if (request.url.scheme == "http" && request.url.authority == pairing.address) return false
                openOutside(request.url)
                return true
            }
        }
    }

    private fun openOutside(url: Uri) {
        if (url.scheme != "https" && url.scheme != "http") return
        try {
            startActivity(Intent(Intent.ACTION_VIEW, url))
        } catch (e: ActivityNotFoundException) {
            Log.w("tama", "no app opens links", e)
        }
    }

    private fun askPermissions() {
        val needsAsking = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        if (needsAsking) requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 0) else askToStayConnected()
    }

    /** Without this Android cuts the network while the phone sleeps. Asked once. */
    @SuppressLint("BatteryLife")
    private fun askToStayConnected() {
        val asked = getSharedPreferences("setup", MODE_PRIVATE)
        val isExempt = getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(packageName)
        if (isExempt || asked.getBoolean("battery", false)) return
        asked.edit().putBoolean("battery", true).apply()
        startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.fromParts("package", packageName, null)))
    }

    companion object {
        const val SESSION = "session"
        private const val CHOOSE_FILES = 1
    }
}
