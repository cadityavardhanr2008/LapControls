package app.lapcontrols

import android.annotation.SuppressLint
import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.graphics.Color
import android.media.AudioManager
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.KeyEvent
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import org.json.JSONException
import org.json.JSONObject
import org.json.JSONTokener

/** The whole app: the panel, full screen, with the screen kept on. Every setting belongs to the Mac app. */
class MainActivity : Activity() {
    private lateinit var web: WebView
    private var keyboard = 0f
    private lateinit var route: Route
    private lateinit var device: Device

    @SuppressLint("SetJavaScriptEnabled") // only the panel packed into this app is ever loaded
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        fastest()
        route = Route(this)
        device = Device(this) { facts -> runOnUiThread { web.evaluateJavascript("window.lapDevice?.($facts)", null) } }
        web = WebView(this).apply {
            setBackgroundColor(Color.TRANSPARENT)
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.textZoom = 100 // the tiles size their own text to the screen
            settings.allowFileAccess = false // assets stay readable
            settings.mediaPlaybackRequiresUserGesture = false // a timer may ring in an untouched panel
            isVerticalScrollBarEnabled = false
            isHorizontalScrollBarEnabled = false
            overScrollMode = View.OVER_SCROLL_NEVER
            if (Build.VERSION.SDK_INT >= 30) setOnApplyWindowInsetsListener { view, insets -> // the keyboard covers the panel; what needs to stay above it asks how high it is
                val high = insets.getInsets(WindowInsets.Type.ime()).bottom / resources.displayMetrics.density
                evaluateJavascript("document.documentElement.style.setProperty('--keyboard', '${high}px')", null)
                if (high == 0f && keyboard > 0f) evaluateJavascript("document.activeElement?.blur()", null) // closed with Back, so nobody types any more
                keyboard = high
                view.onApplyWindowInsets(insets)
            }
            webViewClient = object : WebViewClient() {
                override fun onPageFinished(view: WebView, url: String) {
                    device.introduce()
                    link()
                }

                /** Nothing here leads anywhere else. The panel itself, and no page inside it, may ask for something this way. */
                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                    if (request.isForMainFrame && request.url.scheme == "lap") {
                        val (what, value) = request.url.schemeSpecificPart.split('?', limit = 2).takeIf { it.size == 2 } ?: return true
                        try { device.order(what, JSONTokener(value).nextValue()) } catch (_: JSONException) { }
                    }
                    return true
                }

                override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                    recreate() // Android may take the panel's memory while the app is in the background
                    return true
                }
            }
            loadUrl("file:///android_asset/panel/index.html")
        }
        setContentView(web)
    }

    /** Many screens stay at 60 pictures a second until an app asks for all they can do. */
    private fun fastest() {
        @Suppress("DEPRECATION") val screen = windowManager.defaultDisplay
        val now = screen.mode
        val best = screen.supportedModes.filter { it.physicalWidth == now.physicalWidth && it.physicalHeight == now.physicalHeight }.maxByOrNull { it.refreshRate } ?: return
        window.attributes = window.attributes.apply { preferredDisplayModeId = best.modeId }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        if (intent.component?.shortClassName !in setOf(".Link", ".Open")) return // opened from the home screen: keep the Mac we have
        setIntent(intent)
        link()
    }

    /** Sends the panel to the computer it knows. Only adb can open ".Link" and introduce one, see the manifest. Any page can open ".Open", so then the person decides. */
    private fun link() {
        val given = intent
        when (given.component?.shortClassName) {
            ".Link" -> route.learn(given)
            ".Open" -> if (route.knows(given)) route.learn(given) else ask(given)
        }
        val me = JSONObject().put("name", Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME) ?: Build.MODEL).put("was", route.was)
        route.key?.let { web.evaluateJavascript("window.lapMe = $me; window.lapLink?.(${route.port}, '$it')", null) }
    }

    private fun ask(given: Intent) {
        setIntent(Intent()) // one question for each scan
        val address = given.getStringExtra("address").orEmpty().take(40)
        AlertDialog.Builder(this)
            .setTitle("Connect to your computer?")
            .setMessage("Say yes only if you just scanned the code in LapControls on your own computer. Its address is $address.")
            .setPositiveButton("Connect") { _, _ -> route.learn(given); link() }
            .setNegativeButton("No", null)
            .show()
    }

    /** The panel decides what the volume keys do. What it leaves alone changes this device's own volume. */
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val up = when (event.keyCode) {
            KeyEvent.KEYCODE_VOLUME_UP -> true
            KeyEvent.KEYCODE_VOLUME_DOWN -> false
            else -> return super.dispatchKeyEvent(event)
        }
        if (event.action == KeyEvent.ACTION_DOWN) web.evaluateJavascript("window.lapKey?.($up)") { used ->
            val way = if (up) AudioManager.ADJUST_RAISE else AudioManager.ADJUST_LOWER
            if (used != "true") getSystemService(AudioManager::class.java).adjustStreamVolume(AudioManager.STREAM_MUSIC, way, AudioManager.FLAG_SHOW_UI)
        }
        return true
    }

    override fun onResume() {
        super.onResume()
        web.onResume()
    }

    override fun onPause() {
        web.onPause() // stops the animations when nobody can see them
        super.onPause()
    }

    override fun onDestroy() {
        device.close()
        web.destroy()
        route.close()
        super.onDestroy()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideBars()
    }

    private fun hideBars() {
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false)
            window.insetsController?.run {
                hide(WindowInsets.Type.systemBars())
                systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            }
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or View.SYSTEM_UI_FLAG_FULLSCREEN or
                View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION or View.SYSTEM_UI_FLAG_LAYOUT_STABLE
        }
    }
}
