package io.github.lumtub.lumtub

import android.Manifest
import android.app.PictureInPictureParams
import android.content.ComponentName
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.media.MediaFormat
import android.media.MediaScannerConnection
import android.net.ConnectivityManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.util.Rational
import android.view.Display
import android.view.WindowManager
import androidx.annotation.RequiresApi
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.android.FlutterActivityLaunchConfigs.BackgroundMode
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

/**
 * The Android side of the shell channel the desktop runners answer
 * (lib/windows_shell.dart, lib/app_window.dart, lib/keep_awake.dart):
 * the media notification and lock screen controls (PlaybackService),
 * keeping the screen on, and the system's picture in picture.
 */
private const val LOCAL_NETWORK = "android.permission.ACCESS_LOCAL_NETWORK"
private const val WEB_SIGN_IN = 7341
private const val SAVE_FILE = 7342

class MainActivity : FlutterActivity() {
    private var channel: MethodChannel? = null

    /** Whether leaving the app now should go to picture in picture. */
    private var autoPip = false
    private var pipAspect = Rational(16, 9)

    /** Waiting for WebSignInActivity: answered with its file, or null. */
    private var signingIn: MethodChannel.Result? = null

    /** Waiting for the system's save picker: the bytes and who to answer. */
    private var saving: Pair<ByteArray, MethodChannel.Result>? = null

    /** Where PO tokens are made (lib/po_token.dart); a page only while one is. */
    private val botGuard by lazy { BotGuardPage(this) }

    /** What this activity gave PlaybackService; a newer activity may replace it. */
    private var playbackListener: ((String, Any?) -> Unit)? = null

    /** Gives the core's certificate check (rustls-platform-verifier) this app's context. */
    private external fun initTls(context: android.content.Context)

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        // Before Dart's first request; should it fail, the core reads
        // Android's certificate files instead.
        runCatching {
            System.loadLibrary("lumtub_core")
            initTls(applicationContext)
        }
        val channel = MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "lumtub/windows_shell")
        this.channel = channel
        val listener: (String, Any?) -> Unit = { method, argument -> runOnUiThread { channel.invokeMethod(method, argument) } }
        playbackListener = listener
        PlaybackService.listener = listener
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "lumtub/window_frame").setMethodCallHandler { call, result ->
            when (call.method) {
                "setDesktopGlass" -> result.success(
                    setDesktopGlass(call.argument<Boolean>("on") ?: false, call.argument<Boolean>("dark") ?: false, call.argument<Boolean>("blur") ?: false),
                )
                else -> result.notImplemented()
            }
        }
        channel.setMethodCallHandler { call, result ->
            if (call.method == "askLocalNetwork") return@setMethodCallHandler askLocalNetwork(result)
            if (call.method == "audioDescriptionRequested") {
                // Android 13's accessibility setting for described sound.
                val manager = getSystemService(ACCESSIBILITY_SERVICE) as? android.view.accessibility.AccessibilityManager
                return@setMethodCallHandler result.success(Build.VERSION.SDK_INT >= 33 && manager?.isAudioDescriptionRequested == true)
            }
            if (call.method == "captionsRequested") {
                // Settings › Accessibility › Caption preferences.
                val captions = getSystemService(CAPTIONING_SERVICE) as? android.view.accessibility.CaptioningManager
                return@setMethodCallHandler result.success(captions?.isEnabled == true)
            }
            if (call.method == "downloadsFolder") {
                return@setMethodCallHandler downloadsFolder((call.arguments as? Map<*, *>)?.get("ask") == true, result)
            }
            if (call.method == "scanMedia") {
                // The gallery and file managers list a new file once it is scanned.
                MediaScannerConnection.scanFile(applicationContext, arrayOf(call.arguments as String), null, null)
                return@setMethodCallHandler result.success(null)
            }
            if (call.method == "microphone") return@setMethodCallHandler askMicrophone((call.arguments as? Map<*, *>)?.get("on") == true, result)
            if (call.method == "relaunch") {
                // The new task outlives this process, which Dart ends next.
                val launch = packageManager.getLaunchIntentForPackage(packageName)?.component
                    ?: return@setMethodCallHandler result.error("relaunch", "No launch activity", null)
                startActivity(Intent.makeRestartActivityTask(launch))
                return@setMethodCallHandler result.success(null)
            }
            if (call.method == "webSignIn") {
                signingIn?.success(null)
                signingIn = result
                @Suppress("DEPRECATION")
                startActivityForResult(Intent(this, WebSignInActivity::class.java), WEB_SIGN_IN)
                return@setMethodCallHandler
            }
            if (call.method == "saveFile") {
                saving?.second?.success(false)
                saving = Pair(call.argument<ByteArray>("bytes") ?: ByteArray(0), result)
                val pick = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                    .setType(call.argument<String>("mime") ?: "application/octet-stream")
                    .putExtra(Intent.EXTRA_TITLE, call.argument<String>("name"))
                @Suppress("DEPRECATION")
                startActivityForResult(pick, SAVE_FILE)
                return@setMethodCallHandler
            }
            if (call.method == "hwDecoders") {
                // Listing the codecs loads every codec plugin; kept off the UI thread.
                Thread {
                    val answer = runCatching { hardwareDecoders() }
                    runOnUiThread { answer.fold({ result.success(it) }, { result.error("hwDecoders", it.message ?: it.toString(), null) }) }
                }.start()
                return@setMethodCallHandler
            }
            if (call.method == "installApk") {
                // Copying the APK into the installer takes a moment.
                Thread {
                    val done = runCatching { ApkInstaller.install(applicationContext, call.arguments as String) }
                    runOnUiThread { done.fold({ result.success(null) }, { result.error("install", it.message ?: it.toString(), null) }) }
                }.start()
                return@setMethodCallHandler
            }
            result.success(handle(call))
        }
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "lumtub/botguard").setMethodCallHandler { call, result ->
            botGuard.handle(call.method, call.arguments, result)
        }
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "lumtub/python").setMethodCallHandler { call, result ->
            if (call.method != "prepare") return@setMethodCallHandler result.notImplemented()
            // Unpacking the first time takes a few seconds: not on the UI thread.
            Thread {
                val answer = runCatching { PythonSetup.prepare(applicationContext) }
                runOnUiThread {
                    answer.fold({ result.success(it) }, { result.error("python", it.toString(), null) })
                }
            }.start()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        PlaybackService.createChannel(this)
        // The emulator test (android/packaging/smoke.sh) has the app make
        // its own folder on shared storage, so what adb puts in it is
        // readable by the app; a folder adb makes there is not.
        if (intent?.getBooleanExtra("lumtub_smoke_folder", false) == true) getExternalFilesDir("smoke")
        // The wallpaper is there from the first frame, before Dart asks.
        if (glassAtStart) showWallpaper(true, blur = getSharedPreferences("window", MODE_PRIVATE).getBoolean("glassBlur", true))
    }

    /**
     * A see-through Flutter view costs a texture view instead of a surface
     * view, so the app only starts see-through when it was see-through
     * when last closed; switching it on takes effect at the next start.
     */
    private val glassAtStart by lazy { getSharedPreferences("window", MODE_PRIVATE).getBoolean("glass", false) }

    override fun getBackgroundMode(): BackgroundMode = if (glassAtStart) BackgroundMode.transparent else BackgroundMode.opaque

    /** Shows the home screen's wallpaper where Flutter leaves the app clear, blurred where the system can. */
    private fun setDesktopGlass(on: Boolean, dark: Boolean, blur: Boolean): Map<String, Boolean> {
        getSharedPreferences("window", MODE_PRIVATE).edit().putBoolean("glass", on).putBoolean("glassBlur", blur).apply()
        val shown = on && glassAtStart
        val blurred = if (shown) showWallpaper(true, blur) else {
            showWallpaper(false, false)
            window.setBackgroundDrawable(ColorDrawable(if (dark) Color.BLACK else Color.WHITE))
            false
        }
        return mapOf("shown" to shown, "blurred" to blurred, "restart" to (on != glassAtStart))
    }

    private fun showWallpaper(on: Boolean, blur: Boolean): Boolean {
        if (on) {
            window.setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
            window.addFlags(WindowManager.LayoutParams.FLAG_SHOW_WALLPAPER)
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_SHOW_WALLPAPER)
        }
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return false
        val blurred = on && blur && windowManager.isCrossWindowBlurEnabled
        window.setBackgroundBlurRadius(if (blurred) 48 else 0)
        return blurred
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == SAVE_FILE) return saved(if (resultCode == RESULT_OK) data?.data else null)
        if (requestCode != WEB_SIGN_IN) return
        val path = if (resultCode == RESULT_OK) data?.getStringExtra(WebSignInActivity.PATH) else null
        signingIn?.success(path)
        signingIn = null
    }

    /** Writes the bytes waiting in [saving] to [uri], off the UI thread. */
    private fun saved(uri: Uri?) {
        val (bytes, result) = saving ?: return
        saving = null
        if (uri == null) return result.success(false)
        Thread {
            val done = runCatching { contentResolver.openOutputStream(uri, "wt")!!.use { it.write(bytes) } }
            runOnUiThread { done.fold({ result.success(true) }, { result.error("saveFile", it.message ?: it.toString(), null) }) }
        }.start()
    }

    /**
     * Shows the chosen icon (classic, tabor or gold) on the home screen by
     * turning on its launcher alias and off the others; the launcher may
     * take a moment to redraw it.
     */
    private fun setAppIcon(icon: String?) {
        val want = when (icon) {
            "tabor" -> "TaborIcon"
            "gold" -> "GoldIcon"
            else -> "ClassicIcon"
        }
        for (name in listOf("ClassicIcon", "TaborIcon", "GoldIcon", "SunlightIcon")) {
            val component = ComponentName(this, "${MainActivity::class.java.name.substringBeforeLast('.')}.$name")
            val state = if (name == want) PackageManager.COMPONENT_ENABLED_STATE_ENABLED else PackageManager.COMPONENT_ENABLED_STATE_DISABLED
            val current = packageManager.getComponentEnabledSetting(component)
            val on = current == PackageManager.COMPONENT_ENABLED_STATE_ENABLED ||
                (current == PackageManager.COMPONENT_ENABLED_STATE_DEFAULT && name == "ClassicIcon")
            if (on == (name == want)) continue
            try {
                packageManager.setComponentEnabledSetting(component, state, PackageManager.DONT_KILL_APP)
            } catch (e: Exception) {
                // An older build without the alias: keep the icon it has.
            }
        }
    }

    /**
     * The tallest 16:9 picture a hardware decoder takes for H.264, VP9 and
     * AV1 (0 for none), as the desktop builds ask their GPU: the automatic
     * codecs follow the answer.
     */
    private fun hardwareDecoders(): Map<String, Any> {
        val codecs = MediaCodecList(MediaCodecList.REGULAR_CODECS).codecInfos.filter { !it.isEncoder && isHardware(it) }
        fun tallest(mime: String): Int {
            var best = 0
            for (info in codecs) {
                if (mime !in info.supportedTypes) continue
                val video = runCatching { info.getCapabilitiesForType(mime).videoCapabilities }.getOrNull() ?: continue
                for (height in intArrayOf(720, 1080, 1440, 2160, 4320)) {
                    val width = height * 16 / 9
                    if (height > best && (video.isSizeSupported(width, height) || video.isSizeSupported(height, width))) best = height
                }
            }
            return best
        }
        val chip = if (Build.VERSION.SDK_INT >= 31) " ${Build.SOC_MANUFACTURER} ${Build.SOC_MODEL}" else ""
        return mapOf(
            "adapter" to "${Build.MANUFACTURER} ${Build.MODEL}$chip MediaCodec",
            "h264" to tallest(MediaFormat.MIMETYPE_VIDEO_AVC),
            "vp9" to tallest(MediaFormat.MIMETYPE_VIDEO_VP9),
            "av1" to tallest(MediaFormat.MIMETYPE_VIDEO_AV1),
        )
    }

    private fun isHardware(info: MediaCodecInfo): Boolean {
        if (Build.VERSION.SDK_INT >= 29) return info.isHardwareAccelerated
        val name = info.name.lowercase()
        return !name.startsWith("omx.google.") && !name.startsWith("c2.android.") && !name.contains(".sw.")
    }

    private fun handle(call: MethodCall): Any? {
        when (call.method) {
            "setMetadata" -> {
                val title = call.argument<String>("title") ?: ""
                val artist = call.argument<String>("artist") ?: ""
                val thumbnail = call.argument<String>("thumbnail") ?: ""
                PlaybackService.update(this) { it.copy(title = title, artist = artist, thumbnail = thumbnail) }
            }
            "setStatus" -> {
                val status = call.arguments as? String ?: "stopped"
                if (status == "playing") askForNotifications()
                PlaybackService.update(this) { it.copy(status = status) }
            }
            "setButtons" -> {
                val next = call.argument<Boolean>("next") ?: false
                val previous = call.argument<Boolean>("previous") ?: false
                PlaybackService.update(this) { it.copy(next = next, previous = previous) }
            }
            "setTimeline" -> {
                val position = (call.argument<Number>("position") ?: 0).toLong()
                val duration = (call.argument<Number>("duration") ?: 0).toLong()
                PlaybackService.update(this) { it.copy(position = position, duration = duration) }
            }
            "holdForSignIn" -> if (call.arguments == true) SignInService.start(this) else SignInService.stop(this)
            "setKeepAwake" -> {
                if (call.arguments == true) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
            }
            "setAutoPip" -> {
                autoPip = call.arguments == true
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) setPictureInPictureParams(pipParams())
            }
            "enterPip" -> {
                pipAspect = rationalOf((call.argument<Number>("aspect") ?: 16.0 / 9).toDouble())
                return enterPip()
            }
            "setPipAspect" -> {
                pipAspect = rationalOf((call.arguments as? Number ?: 16.0 / 9).toDouble())
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) setPictureInPictureParams(pipParams())
            }
            "exitPip" -> {
                // Bringing the task forward again ends the system's window.
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N && isInPictureInPictureMode) {
                    startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_REORDER_TO_FRONT))
                }
            }
            "isTv" -> return packageManager.hasSystemFeature(PackageManager.FEATURE_LEANBACK) ||
                !packageManager.hasSystemFeature(PackageManager.FEATURE_TOUCHSCREEN)
            "openUrl" -> {
                try {
                    startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(call.arguments as String)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                } catch (e: Exception) {
                    // No browser installed: nothing to open it with.
                }
            }
            "shareText" -> {
                val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, call.arguments as String)
                startActivity(Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
            }
            "moveToBack" -> moveTaskToBack(true)
            "setAppIcon" -> setAppIcon(call.arguments as? String)
            "setFrameRate" -> fitFrameRate((call.arguments as? Number)?.toDouble() ?: 0.0)
            // The caption size set in Android's accessibility settings, as
            // ExoPlayer reads it: only while captions are turned on there.
            "captionScale" -> return (getSystemService(CAPTIONING_SERVICE) as android.view.accessibility.CaptioningManager)
                .let { if (it.isEnabled) it.fontScale.toDouble() else 1.0 }
            // Battery saver, or a phone hot enough that Android slows it.
            "powerSaving" -> return (getSystemService(POWER_SERVICE) as android.os.PowerManager).let {
                it.isPowerSaveMode || (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q && it.currentThermalStatus >= android.os.PowerManager.THERMAL_STATUS_SEVERE)
            }
            "isMetered" -> return (getSystemService(CONNECTIVITY_SERVICE) as ConnectivityManager).isActiveNetworkMetered
            // Whether Android's battery optimisation leaves Lumtub alone;
            // phone makers' own savers close optimised apps playing in the
            // background despite the media service.
            "batteryUnrestricted" -> return Build.VERSION.SDK_INT < Build.VERSION_CODES.M ||
                (getSystemService(POWER_SERVICE) as android.os.PowerManager).isIgnoringBatteryOptimizations(packageName)
            // Android's own question for this app; its list of apps where
            // a phone maker left that out.
            "askBatteryUnrestricted" -> {
                if (Build.VERSION.SDK_INT < Build.VERSION_CODES.M) return false
                val ask = Intent(android.provider.Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName"))
                val list = Intent(android.provider.Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
                for (intent in listOf(ask, list)) {
                    try {
                        startActivity(intent)
                        return true
                    } catch (e: Exception) {
                        // Not on this phone: the next way.
                    }
                }
                return false
            }
        }
        return null
    }

    /** The screen's mode before Lumtub asked for another. */
    private var ownMode: Display.Mode? = null

    /**
     * Asks for a display mode of the same size whose refresh rate the
     * video's [fps] divides (24 Hz for a film), the fewest repeats first;
     * none when the screen's own mode already fits or nothing does.
     */
    private fun fitFrameRate(fps: Double) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.M) return
        @Suppress("DEPRECATION")
        val display = (if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) display else windowManager.defaultDisplay) ?: return
        if (window.attributes.preferredDisplayModeId == 0) ownMode = display.mode
        val own = ownMode ?: display.mode
        fun repeats(mode: Display.Mode): Int? {
            val ratio = mode.refreshRate / fps
            val whole = Math.round(ratio).toInt()
            return if (whole >= 1 && Math.abs(ratio - whole) < 0.01 * whole) whole else null
        }
        val id = when {
            fps < 1 -> 0
            repeats(own) != null -> 0
            else -> display.supportedModes
                .filter { it.physicalWidth == own.physicalWidth && it.physicalHeight == own.physicalHeight }
                .mapNotNull { mode -> repeats(mode)?.let { mode to it } }
                .minByOrNull { it.second }?.first?.modeId ?: 0
        }
        if (window.attributes.preferredDisplayModeId == id) return
        window.attributes = window.attributes.also { it.preferredDisplayModeId = id }
    }

    /** Android allows ratios from 1:2.39 to 2.39:1. */
    private fun rationalOf(aspect: Double): Rational {
        val clamped = aspect.coerceIn(1 / 2.39 + 0.01, 2.39 - 0.01)
        return Rational((clamped * 10000).toInt(), 10000)
    }

    @RequiresApi(Build.VERSION_CODES.O)
    private fun pipParams(): PictureInPictureParams {
        val builder = PictureInPictureParams.Builder().setAspectRatio(pipAspect)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            builder.setAutoEnterEnabled(autoPip).setSeamlessResizeEnabled(true)
        }
        return builder.build()
    }

    private fun enterPip(): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return false
        if (!packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)) return false
        return try {
            enterPictureInPictureMode(pipParams())
        } catch (e: IllegalStateException) {
            false
        }
    }

    override fun onUserLeaveHint() {
        super.onUserLeaveHint()
        // From Android 12 the system enters it itself (setAutoEnterEnabled).
        if (autoPip && Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && Build.VERSION.SDK_INT < Build.VERSION_CODES.S) enterPip()
    }

    override fun onPictureInPictureModeChanged(isInPictureInPictureMode: Boolean, newConfig: Configuration) {
        super.onPictureInPictureModeChanged(isInPictureInPictureMode, newConfig)
        channel?.invokeMethod("pip", isInPictureInPictureMode)
    }

    private var localNetworkAnswer: MethodChannel.Result? = null

    /**
     * From Android 17 an app reaches devices on the local network (TVs to
     * cast to) only once the user allows it; answers whether it may.
     */
    private fun askLocalNetwork(result: MethodChannel.Result) {
        if (Build.VERSION.SDK_INT < 37 || checkSelfPermission(LOCAL_NETWORK) == PackageManager.PERMISSION_GRANTED) {
            return result.success(true)
        }
        if (localNetworkAnswer != null) return result.success(false)
        localNetworkAnswer = result
        requestPermissions(arrayOf(LOCAL_NETWORK), 2)
    }

    private var microphoneAnswer: MethodChannel.Result? = null

    /** 跟读录音: whether the core may record now (asked [on] recording). */
    private fun askMicrophone(on: Boolean, result: MethodChannel.Result) {
        if (!on || checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            return result.success(true)
        }
        if (microphoneAnswer != null) return result.success(false)
        microphoneAnswer = result
        requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), 3)
    }

    private var storageAnswer: MethodChannel.Result? = null

    /**
     * Download/Lumtub, where downloads are seen by the gallery and file
     * managers, or null while the app may not write there. From Android 11
     * an app adds its own files to Download without any permission; before
     * that it needs storage access, asked for only when [ask].
     */
    private fun downloadsFolder(ask: Boolean, result: MethodChannel.Result) {
        @Suppress("DEPRECATION")
        val needsAccess = Build.VERSION.SDK_INT < Build.VERSION_CODES.R &&
            checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) != PackageManager.PERMISSION_GRANTED
        if (!needsAccess) return result.success(sharedDownloads())
        if (!ask || storageAnswer != null) return result.success(null)
        storageAnswer = result
        @Suppress("DEPRECATION")
        requestPermissions(arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), 4)
    }

    private fun sharedDownloads(): String? {
        @Suppress("DEPRECATION")
        val folder = java.io.File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "Lumtub")
        return if (folder.isDirectory || folder.mkdirs()) folder.absolutePath else null
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        val granted = grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED
        if (requestCode == 2) {
            localNetworkAnswer?.success(granted)
            localNetworkAnswer = null
        }
        if (requestCode == 4) {
            storageAnswer?.success(if (granted) sharedDownloads() else null)
            storageAnswer = null
        }
        if (requestCode == 3) {
            microphoneAnswer?.success(granted)
            microphoneAnswer = null
        }
    }

    private var askedForNotifications = false

    /** Android 13 shows the playback notification only once allowed. */
    private fun askForNotifications() {
        if (askedForNotifications || Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
        askedForNotifications = true
        if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
        }
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        // The page is only ever needed for a moment; memory comes first.
        botGuard.close("Memory is low")
    }

    override fun onDestroy() {
        botGuard.close("The activity ended")
        if (isFinishing) PlaybackService.stop(this)
        // A recreated activity may already have set its own.
        if (PlaybackService.listener === playbackListener) PlaybackService.listener = null
        super.onDestroy()
    }
}
