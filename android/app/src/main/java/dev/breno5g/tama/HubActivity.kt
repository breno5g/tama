package dev.breno5g.tama

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.app.DownloadManager
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentValues
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.PowerManager
import android.provider.MediaStore
import android.provider.Settings
import android.util.Base64
import android.util.Log
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import android.view.WindowManager
import android.view.WindowInsetsController
import android.webkit.URLUtil
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Button
import android.widget.FrameLayout
import android.widget.Toast
import com.google.mlkit.common.MlKitException
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import org.json.JSONException
import org.json.JSONObject
import java.io.IOException
import java.security.GeneralSecurityException

/** Pairs the phone and shows the hub's page until the native screens exist. */
class HubActivity : Activity() {
    private lateinit var frame: FrameLayout
    private var page: WebView? = null
    private lateinit var unlock: Button
    private var isAsking = false
    private var isRegistering = false
    private val pairingScreen by lazy { PairingScreen(this, onScan = ::scan, onPaste = ::pasteLink) }

    /** The PC took the access of this phone away. */
    private var isCutOff = false

    /** What to open once unlocked and registered. */
    private var pending: Intent? = null
    private var chosenFiles: ValueCallback<Array<Uri>>? = null
    private var photo: Uri? = null
    private val voice = Voice(this) { said -> page?.evaluateJavascript("voiceFromApp($said)", null) }

    /** What to dictate once the microphone is allowed. */
    private var dictation: Uri? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        frame = FrameLayout(this)
        frame.setOnApplyWindowInsetsListener { view, insets ->
            val bars = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime())
            view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            WindowInsets.CONSUMED
        }
        unlock = Button(this).apply {
            setText(R.string.unlock)
            setOnClickListener { enter() }
        }
        val root = FrameLayout(this)
        root.addView(frame)
        root.addView(unlock, FrameLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT, Gravity.CENTER))
        setContentView(root)
        window.setDecorFitsSystemWindows(false)
        val darkIcons = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
        window.insetsController?.setSystemBarsAppearance(if (resources.configuration.isNightModeActive) 0 else darkIcons, darkIcons)
        pending = intent
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        // onStart follows if the app was not on screen.
        pending = intent
        if (!AppLock.isLocked(this)) showPending()
    }

    override fun onStart() {
        super.onStart()
        enter()
    }

    override fun onStop() {
        isOnScreen = false
        // Shows the requests kept quiet while the app was open.
        if (Choices(this).inApp == Choices.InApp.OFF) HubService.start(this)
        AppLock.left()
        voice.stopListening()
        super.onStop()
    }

    override fun onDestroy() {
        voice.close()
        super.onDestroy()
    }

    private fun enter() {
        val isLocked = AppLock.isLocked(this)
        // Invisible, not covered: screen readers would still read what is behind.
        frame.visibility = if (isLocked) View.INVISIBLE else View.VISIBLE
        unlock.visibility = if (isLocked) View.VISIBLE else View.GONE
        hideFromRecents()
        if (!isLocked) {
            AppLock.entered()
            isOnScreen = true
            return showPending()
        }
        if (isAsking) return
        isAsking = true
        AppLock.ask(this) { isUnlocked ->
            isAsking = false
            if (isUnlocked) {
                AppLock.entered()
                enter()
            }
        }
    }

    private fun hideFromRecents() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) setRecentsScreenshotEnabled(!AppLock.isOn(this))
    }

    /** Asked in both directions: turning it on proves that it works on this phone. */
    private fun toggleLock() {
        if (!AppLock.isPossible(this)) return Toast.makeText(this, R.string.no_screen_lock, Toast.LENGTH_LONG).show()
        AppLock.ask(this) { isUnlocked ->
            if (!isUnlocked) return@ask
            val isOn = !AppLock.isOn(this)
            AppLock.set(this, isOn)
            AppLock.entered()
            hideFromRecents()
            Toast.makeText(this, if (isOn) R.string.lock_on else R.string.lock_off, Toast.LENGTH_LONG).show()
        }
    }

    private fun showPending() {
        if (isRegistering) return
        val next = pending ?: return
        pending = null
        show(next)
    }

    // The manifest opts out of predictive back, which would need to know beforehand whether the page can go back.
    @SuppressLint("GestureBackNavigation")
    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        val page = page
        if (page == null) {
            moveTaskToBack(true)
            return
        }
        val canGoBack = page.canGoBack()
        page.evaluateJavascript("window.stepBack?.($canGoBack)") { isHandled ->
            when {
                isHandled == "true" -> Unit
                // Neither does an older hub answer, nor a page that did not load.
                isHandled != "false" && canGoBack -> page.goBack()
                else -> moveTaskToBack(true)
            }
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == TAKE_PHOTO) return usePhoto(resultCode == RESULT_OK)
        if (requestCode != CHOOSE_FILES) return
        val several = data?.clipData?.let { clip -> List(clip.itemCount) { clip.getItemAt(it).uri } }
        // The page waits for an answer, also when nothing was chosen.
        chosenFiles?.onReceiveValue((several ?: listOfNotNull(data?.data)).toTypedArray())
        chosenFiles = null
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, results: IntArray) {
        if (requestCode == USE_MICROPHONE) return dictate(dictation ?: return, isAsked = true)
        askToStayConnected()
    }

    private fun show(intent: Intent) {
        // Only the system opens the alias, for the user: a link of a website must not turn the microphone on.
        val shortcut = intent.data?.takeIf { intent.component?.className == SHORTCUT }?.let { shortcutPlace(it.toString()) }
        val link = intent.data?.takeIf { it.scheme == "tama" && shortcut == null }
        // Handled once: turning the screen or coming back must not ask again.
        setIntent(Intent())
        if (link != null && link.host != "open") return confirmPairing(link.toString())
        val pairing = Pairing.load(this) ?: return askToPair()
        val place = shortcut ?: link?.let { linkedPlace(it.toString()) }
            ?: placeOf(Choices(this).tap, intent.getStringExtra(SESSION), intent.getStringExtra(ITEM))
        if (!Pairing.isDevice(this)) {
            return register(pairing) { failure ->
                // The shared token still works, and is changed the next time.
                if (failure != null) Log.w("tama", "still using the shared token", failure)
                start(Pairing.load(this) ?: pairing, place)
            }
        }
        start(pairing, place)
    }

    private fun start(pairing: Pairing, place: String?) {
        HubService.start(this)
        open(pairing, place)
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
            .setPositiveButton(R.string.pair) { _, _ -> pair(pairing) }
            .setCancelable(false)
            .show()
    }

    private fun pair(pairing: Pairing): Unit = register(pairing) { failure ->
        val reason = if (failure is Unauthorized) R.string.used_code else R.string.pair_failed
        when {
            failure == null -> {
                isCutOff = false
                page = null
                show(Intent())
            }
            // The access it already had still works.
            Pairing.load(this) != null && !isCutOff -> {
                Toast.makeText(this, reason, Toast.LENGTH_LONG).show()
                show(Intent())
            }
            failure is Unauthorized -> askToPair(reason, isFailure = true)
            else -> askToPair(reason, isFailure = true, onRetry = { pair(pairing) })
        }
    }

    private fun askToPair(message: Int = R.string.how_to_pair, isFailure: Boolean = false, onRetry: (() -> Unit)? = null) {
        showPairingScreen()
        pairingScreen.ask(message, isFailure, onRetry)
    }

    private fun showPairingScreen() {
        page = null
        if (pairingScreen.view.parent != null) return
        frame.removeAllViews()
        frame.addView(pairingScreen.view)
    }

    private fun scan() {
        val options = GmsBarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).enableAutoZoom().build()
        GmsBarcodeScanning.getClient(this, options).startScan()
            .addOnSuccessListener { pairWith(it.rawValue, R.string.other_code) }
            .addOnFailureListener { failure ->
                val code = (failure as? MlKitException)?.errorCode
                Log.w("tama", "QR code scanner: $code", failure)
                // Leaving with the back gesture comes as INTERNAL.
                if (code == MlKitException.CODE_SCANNER_CANCELLED || code == MlKitException.INTERNAL) return@addOnFailureListener
                if (!isDestroyed) askToPair(R.string.no_scanner, isFailure = true)
            }
    }

    private fun pasteLink() {
        val clip = getSystemService(ClipboardManager::class.java).primaryClip
        pairWith(clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(this)?.toString(), R.string.no_link_copied)
    }

    /** Not confirmed as a link of another app is: the user just chose it. */
    private fun pairWith(link: String?, otherwise: Int) {
        if (isDestroyed || isRegistering) return
        val pairing = Pairing.parse(link.orEmpty().trim()) ?: return askToPair(otherwise, isFailure = true)
        pair(pairing)
    }

    /** Gets this phone a token of its own, which can be revoked without cutting off the others. */
    private fun register(pairing: Pairing, onDone: (Exception?) -> Unit) {
        isRegistering = true
        if (page == null) {
            showPairingScreen()
            pairingScreen.wait(R.string.connecting_first)
        }
        val name = Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME) ?: Build.MODEL
        Thread {
            val failure = try {
                Pairing.saveDevice(this, HubClient(pairing).register(name))
                null
            } catch (e: IOException) {
                e
            } catch (e: JSONException) {
                e
            } catch (e: GeneralSecurityException) {
                e
            }
            runOnUiThread {
                isRegistering = false
                if (isDestroyed) return@runOnUiThread
                onDone(failure)
                showPending()
            }
        }.start()
    }

    private fun open(pairing: Pairing, place: String?) {
        val isOpen = page != null
        val page = page ?: createPage(pairing).also {
            page = it
            frame.removeAllViews()
            frame.addView(it)
        }
        // Another place closes the board.
        if (place != null) stayAwake(false)
        if (!isOpen || place != null) page.loadUrl(pairing.url("/#${pairing.token}${place.orEmpty()}"))
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun createPage(pairing: Pairing) = WebView(this).apply {
        settings.javaScriptEnabled = true
        settings.domStorageEnabled = true
        settings.allowFileAccess = false
        settings.allowContentAccess = false
        settings.userAgentString += " tama-app/10"
        setDownloadListener { url, _, disposition, type, _ -> download(url, disposition, type) }
        webChromeClient = object : WebChromeClient() {
            override fun onShowFileChooser(view: WebView, answer: ValueCallback<Array<Uri>>, params: FileChooserParams): Boolean {
                chosenFiles?.onReceiveValue(null)
                chosenFiles = answer
                if (params.isCaptureEnabled) {
                    takePhoto()
                    return true
                }
                val chooser = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
                    .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                startActivityForResult(chooser, CHOOSE_FILES)
                return true
            }
        }
        webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                // A previewed site in a frame browses by itself, but may not reach for the app or for other apps.
                if (!request.isForMainFrame) return request.url.scheme != "http" && request.url.scheme != "https"
                if (request.url.scheme == "http" && request.url.authority == pairing.address) return false
                when (request.url.toString()) {
                    LOCK_LINK -> toggleLock()
                    PAIR_LINK -> {
                        isCutOff = true
                        askToPair(R.string.cut_off, isFailure = true)
                    }
                    PASTE_LINK -> paste(view)
                    PASTE_IMAGE_LINK -> pasteImage(view)
                    else -> when {
                        request.url.scheme != APP_SCHEME -> openOutside(request.url)
                        request.url.host == "choices" -> choose(view, request.url)
                        request.url.host == "icon" -> choiceOf<AppIcon>(request.url.getQueryParameter("pet"))?.let(::useIcon)
                        request.url.host == "awake" -> stayAwake(request.url.getQueryParameter("on") == "true")
                        request.url.host == "copy" -> copy(request.url.getQueryParameter("text").orEmpty())
                        else -> useVoice(request.url)
                    }
                }
                return true
            }
        }
    }

    /** The hub's link works without the token for a few minutes, so Android's own downloader can take it. */
    private fun download(url: String, disposition: String, type: String) {
        // Android does not read names with accents by itself.
        val sent = disposition.substringAfter("filename*=UTF-8''", "").takeIf { it.isNotEmpty() }?.let(Uri::decode)
        val name = sent?.replace('/', '_') ?: URLUtil.guessFileName(url, disposition, type)
        val request = DownloadManager.Request(Uri.parse(url))
            .setTitle(name)
            .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
            .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name)
        getSystemService(DownloadManager::class.java).enqueue(request)
        Toast.makeText(this, getString(R.string.downloading, name), Toast.LENGTH_SHORT).show()
    }

    /** Android only lets the page read the clipboard over HTTPS, so the app hands it over when asked. */
    private fun paste(view: WebView) {
        val clip = getSystemService(ClipboardManager::class.java).primaryClip
        val text = clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(this)?.toString().orEmpty()
        view.evaluateJavascript("pasteFromApp(${JSONObject.quote(text)})", null)
    }

    /** Kept in the gallery, so it is not lost if Android closes this app while the camera is open. */
    private fun takePhoto() {
        val about = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, "tama-${System.currentTimeMillis()}.jpg")
            put(MediaStore.Images.Media.MIME_TYPE, "image/jpeg")
        }
        val place = contentResolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, about)
        photo = place
        val camera = Intent(MediaStore.ACTION_IMAGE_CAPTURE).putExtra(MediaStore.EXTRA_OUTPUT, place)
            .addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION or Intent.FLAG_GRANT_READ_URI_PERMISSION)
        camera.clipData = ClipData.newRawUri("", place)
        try {
            startActivityForResult(camera, TAKE_PHOTO)
        } catch (e: ActivityNotFoundException) {
            Log.w("tama", "no camera app", e)
            Toast.makeText(this, R.string.no_camera, Toast.LENGTH_LONG).show()
            usePhoto(false)
        }
    }

    private fun usePhoto(isTaken: Boolean) {
        val place = photo
        photo = null
        if (!isTaken && place != null) contentResolver.delete(place, null, null)
        chosenFiles?.onReceiveValue(listOfNotNull(place.takeIf { isTaken }).toTypedArray())
        chosenFiles = null
    }

    private fun pasteImage(view: WebView) {
        val clip = getSystemService(ClipboardManager::class.java).primaryClip
        val image = clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.uri
        Thread {
            val type = image?.let(contentResolver::getType)?.takeIf { it.startsWith("image/") }
            val bytes = try {
                if (type == null) null else contentResolver.openInputStream(image)?.use { it.readBytes() }
            } catch (e: IOException) {
                Log.w("tama", "copied image", e)
                null
            } catch (e: SecurityException) {
                Log.w("tama", "copied image", e)
                null
            }
            val data = bytes?.takeIf { it.size <= COPIED_IMAGE_BYTES }?.let { Base64.encodeToString(it, Base64.NO_WRAP) }.orEmpty()
            runOnUiThread { view.evaluateJavascript("imageFromApp(${JSONObject.quote(type.orEmpty())}, '$data')", null) }
        }.start()
    }

    private fun stayAwake(isOn: Boolean) =
        if (isOn) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)

    private fun copy(text: String) =
        getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("tama", text))

    /** Saves what the page sent, if anything, and tells it what is chosen. */
    private fun choose(view: WebView, request: Uri) {
        val choices = Choices(this)
        choiceOf<Choices.InApp>(request.getQueryParameter("in_app"))?.let { choices.inApp = it }
        choiceOf<Choices.Tap>(request.getQueryParameter("tap"))?.let { choices.tap = it }
        val chosen = JSONObject().put("in_app", choices.inApp.name.lowercase()).put("tap", choices.tap.name.lowercase())
        view.evaluateJavascript("choicesFromApp($chosen)", null)
    }

    private fun useIcon(icon: AppIcon) {
        AppIcon.use(this, icon)
        // Shows its lasting notification again, with the new icon.
        HubService.start(this)
    }

    private fun useVoice(request: Uri) {
        when (request.host) {
            "dictate" -> dictate(request, isAsked = false)
            "dictate-stop" -> voice.stopListening()
            "dictate-cancel" -> voice.cancelListening()
            "speak" -> voice.speak(request.getQueryParameter("text").orEmpty(), request.getQueryParameter("language").orEmpty())
            "hush" -> voice.hush()
        }
    }

    private fun dictate(request: Uri, isAsked: Boolean) {
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            voice.listen(request.getQueryParameter("language").orEmpty(), request.getQueryParameter("online") == "true")
        } else if (isAsked) {
            voice.tell("no_permission")
        } else {
            dictation = request
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), USE_MICROPHONE)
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
        const val ITEM = "item"

        /** Unlocked, too: behind the lock nothing can be read. */
        @Volatile var isOnScreen = false
            private set
        private const val CHOOSE_FILES = 1
        private const val TAKE_PHOTO = 2
        private const val USE_MICROPHONE = 3
        private const val LOCK_LINK = "tama-app:lock"
        private const val PAIR_LINK = "tama-app:pair"
        private const val PASTE_LINK = "tama-app:paste"
        private const val PASTE_IMAGE_LINK = "tama-app:paste-image"
        private const val APP_SCHEME = "tama-app"
        private const val COPIED_IMAGE_BYTES = 20 * 1024 * 1024
    }
}
