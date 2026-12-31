package app.lapcontrols

import android.app.Activity
import android.app.AlarmManager
import android.content.ActivityNotFoundException
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ActivityInfo
import android.database.ContentObserver
import android.graphics.Bitmap
import android.graphics.Canvas
import android.hardware.camera2.CameraAccessException
import android.hardware.camera2.CameraCharacteristics
import android.hardware.camera2.CameraManager
import android.media.AudioManager
import android.net.Uri
import android.os.BatteryManager
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.os.VibrationEffect
import android.os.Vibrator
import android.provider.Settings
import android.speech.tts.TextToSpeech
import android.util.Base64
import android.view.WindowManager
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.Closeable
import java.io.File
import java.util.Locale
import kotlin.concurrent.thread
import kotlin.math.roundToInt

/** What the panel may know about the device it runs on, and the few things it may ask of it. */
class Device(private val activity: Activity, private val tell: (JSONObject) -> Unit) : Closeable {
    private val packages = activity.packageManager
    private var battery: Intent? = null
    private var said = ""

    /** Which build this is, worked out from the app's own file as the Mac does it (print in devices.rs). */
    private val build by lazy { File(activity.packageCodePath).readBytes().fold(-3750763034362895579L) { sum, b -> (sum xor (b.toLong() and 255)) * 1099511628211L }.toString() }
    private var voice: TextToSpeech? = null

    private val changes = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == LOUDER) return own()
            if (intent.action == Intent.ACTION_BATTERY_CHANGED) battery = intent
            facts()
        }
    }

    private val sound = activity.getSystemService(AudioManager::class.java)
    private val cameras = activity.getSystemService(CameraManager::class.java)
    private var lamp: String? = null
    private var light = false
    private val shining = object : CameraManager.TorchCallback() {
        override fun onTorchModeChanged(camera: String, on: Boolean) {
            if (camera != lamp) return
            light = on
            own()
        }
    }

    /** The device's own brightness, which this app only changes for its own window. */
    private val dimming = object : ContentObserver(Handler(Looper.getMainLooper())) {
        override fun onChange(self: Boolean) = own()
    }

    init {
        activity.contentResolver.registerContentObserver(Settings.System.getUriFor(Settings.System.SCREEN_BRIGHTNESS), false, dimming)
        activity.registerReceiver(changes, IntentFilter(Intent.ACTION_BATTERY_CHANGED).apply {
            addAction(AlarmManager.ACTION_NEXT_ALARM_CLOCK_CHANGED)
            addAction(LOUDER)
        })
        News.changed = ::news
        lamp = try {
            cameras.cameraIdList.firstOrNull { cameras.getCameraCharacteristics(it).get(CameraCharacteristics.FLASH_INFO_AVAILABLE) == true }
        } catch (_: CameraAccessException) { null }
        if (lamp != null) cameras.registerTorchCallback(shining, null)
    }

    /** The panel has just loaded and knows nothing yet. */
    fun introduce() {
        said = ""
        facts()
        own()
        news()
    }

    /** What the page with the device's own controls shows. */
    private fun own() {
        val part = sound.getStreamVolume(AudioManager.STREAM_MUSIC) * 100 / sound.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
        tell(JSONObject().put("own", JSONObject().put("volume", part).put("bright", Settings.System.getInt(activity.contentResolver, Settings.System.SCREEN_BRIGHTNESS, 128) * 100 / 255).put("light", if (lamp == null) JSONObject.NULL else light)))
    }

    private fun facts() {
        val now = JSONObject().put("alarm", activity.getSystemService(AlarmManager::class.java).nextAlarmClock?.triggerTime ?: JSONObject.NULL)
        battery?.run {
            now.put("battery", getIntExtra(BatteryManager.EXTRA_LEVEL, 0) * 100 / getIntExtra(BatteryManager.EXTRA_SCALE, 100).coerceAtLeast(1))
            now.put("charging", getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0)
            now.put("app", build)
            now.put("heat", getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0) / 10)
        }
        if (now.toString() == said) return
        said = now.toString()
        tell(now)
    }

    private fun news() { News.waiting?.let { tell(JSONObject().put("news", JSONObject(it))) } }

    /** What the panel asks for by opening "lap:what?json", see app() in panel.js. */
    fun order(what: String, value: Any?) {
        when (what) {
            "brightness" -> activity.window.run { attributes = attributes.apply { screenBrightness = (value as? Number ?: return).toFloat() } }
            "keep" -> activity.window.run { WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON.let { if (value == true) addFlags(it) else clearFlags(it) } }
            "wake" -> wake()
            "volume" -> sound.setStreamVolume(AudioManager.STREAM_MUSIC, (((value as? Number ?: return).toDouble() / 100).coerceIn(0.0, 1.0) * sound.getStreamMaxVolume(AudioManager.STREAM_MUSIC)).roundToInt(), 0)
            "light" -> try { lamp?.let { cameras.setTorchMode(it, value == true) } } catch (_: CameraAccessException) { } // another app has the camera
            "turn" -> activity.requestedOrientation = when (value) {
                "wide" -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
                "tall" -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT
                else -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
            "settings" -> go(Intent(when (value) {
                "wifi" -> Settings.ACTION_WIFI_SETTINGS
                "bluetooth" -> Settings.ACTION_BLUETOOTH_SETTINGS
                else -> Settings.ACTION_DISPLAY_SETTINGS
            }))
            "apps" -> thread { apps() }
            "open" -> packages.getLaunchIntentForPackage("$value")?.let(::go)
            "browse" -> Uri.parse("$value").let { if (it.scheme == "https" || it.scheme == "http") go(Intent(Intent.ACTION_VIEW, it)) }
            "news" -> go(Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS))
            "vibrate" -> vibrate(value as? JSONArray ?: return)
            "speak" -> speak(value as? JSONObject ?: return)
            "hush" -> voice?.stop()
        }
    }

    private fun go(to: Intent) = try { activity.startActivity(to) } catch (_: ActivityNotFoundException) { }

    /** The screen comes back with the Mac. */
    private fun wake() {
        activity.setShowWhenLocked(true)
        @Suppress("DEPRECATION") // still the only way to turn on the screen of an app that is already open
        val light = PowerManager.SCREEN_BRIGHT_WAKE_LOCK or PowerManager.ACQUIRE_CAUSES_WAKEUP
        activity.getSystemService(PowerManager::class.java).newWakeLock(light, "lapcontrols:wake").acquire(2000)
    }

    private fun vibrate(times: JSONArray) {
        if (times.length() !in 1..20) return
        val waits = longArrayOf(0) + LongArray(times.length()) { times.optLong(it).coerceIn(0, 2000) }
        @Suppress("DEPRECATION") // the replacement needs Android 12
        (activity.getSystemService(Context.VIBRATOR_SERVICE) as Vibrator).vibrate(VibrationEffect.createWaveform(waits, -1))
    }

    private fun speak(say: JSONObject) {
        val ready = voice ?: return run { voice = TextToSpeech(activity) { if (it == TextToSpeech.SUCCESS) speak(say) } }
        say.optString("lang").takeIf { it.isNotEmpty() }?.let { ready.language = Locale.forLanguageTag(it) }
        ready.speak(say.optString("text").take(1000), TextToSpeech.QUEUE_ADD, null, "lapcontrols")
    }

    private fun apps() {
        val open = packages.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0)
        val all = open.filter { it.activityInfo.packageName != activity.packageName }.map { it.loadLabel(packages).toString() to it }.sortedBy { it.first.lowercase() }
        val list = JSONArray()
        for ((name, app) in all) {
            val icon = Bitmap.createBitmap(96, 96, Bitmap.Config.ARGB_8888)
            app.loadIcon(packages).run { setBounds(0, 0, 96, 96); draw(Canvas(icon)) }
            @Suppress("DEPRECATION")
            val kind = if (Build.VERSION.SDK_INT >= 30) Bitmap.CompressFormat.WEBP_LOSSY else Bitmap.CompressFormat.WEBP
            val bytes = ByteArrayOutputStream().also { icon.compress(kind, 80, it) }.toByteArray()
            list.put(JSONObject().put("id", app.activityInfo.packageName).put("name", name).put("icon", "data:image/webp;base64," + Base64.encodeToString(bytes, Base64.NO_WRAP)))
        }
        tell(JSONObject().put("apps", list))
    }

    override fun close() {
        News.changed = null
        voice?.shutdown()
        cameras.unregisterTorchCallback(shining)
        activity.contentResolver.unregisterContentObserver(dimming)
        activity.unregisterReceiver(changes)
    }

    private companion object {
        /** Not in Android's own list of names, but sent by every version. */
        const val LOUDER = "android.media.VOLUME_CHANGED_ACTION"
    }
}
