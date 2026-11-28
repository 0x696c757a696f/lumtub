package io.github.lumtub.lumtub

import android.annotation.SuppressLint
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.webkit.JavascriptInterface
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebView
import android.webkit.WebViewClient
import io.flutter.plugin.common.MethodChannel

/**
 * The hidden page lib/po_token.dart runs Google's BotGuard in, on the
 * `lumtub/botguard` channel: `run` evaluates an async function body and
 * answers the string it returns, `close` destroys the page. The page is
 * about:blank and never loads anything; the core makes every request.
 *
 * Made only when a PO token is needed and closed right after, so it holds
 * no memory while videos play. A renderer the system kills fails the
 * waiting call instead of taking the app down with it.
 */
class BotGuardPage(private val context: Context) {
    private var view: WebView? = null

    /** Scripts asked for before the blank page finished loading. */
    private var queued: MutableList<String>? = null
    private val waiting = mutableMapOf<Int, MethodChannel.Result>()
    private var next = 0
    private val main = Handler(Looper.getMainLooper())

    /** Called from the page's JavaScript, on a WebView thread. */
    private inner class Bridge {
        @JavascriptInterface
        fun done(id: Int, ok: Boolean, value: String) {
            main.post {
                val result = waiting.remove(id) ?: return@post
                if (ok) result.success(value) else result.error("botguard", value, null)
            }
        }
    }

    fun handle(method: String, arguments: Any?, result: MethodChannel.Result) {
        when (method) {
            "run" -> run((arguments as? Map<*, *>)?.get("script") as? String ?: "", result)
            "close" -> {
                close("closed")
                result.success(null)
            }
            else -> result.notImplemented()
        }
    }

    @SuppressLint("SetJavaScriptEnabled", "JavascriptInterface")
    private fun page(): WebView {
        view?.let { return it }
        val made = WebView(context.applicationContext)
        made.settings.javaScriptEnabled = true
        made.settings.allowFileAccess = false
        made.settings.allowContentAccess = false
        made.settings.blockNetworkLoads = true
        made.addJavascriptInterface(Bridge(), "lumtubBridge")
        queued = mutableListOf()
        made.webViewClient = object : WebViewClient() {
            override fun onPageFinished(view: WebView, url: String?) {
                if (view !== this@BotGuardPage.view) return
                val ready = queued ?: return
                queued = null
                for (call in ready) view.evaluateJavascript(call, null)
            }

            // Without this the system ends Lumtub with the renderer.
            override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
                if (view === this@BotGuardPage.view) {
                    this@BotGuardPage.view = null
                    close("The BotGuard page's renderer was ended")
                }
                view.destroy()
                return true
            }
        }
        made.loadUrl("about:blank")
        view = made
        return made
    }

    private fun run(script: String, result: MethodChannel.Result) {
        val page = runCatching { page() }.getOrElse {
            // No WebView on this device (some TV boxes, AOSP builds).
            return result.error("botguard", "No WebView: ${it.message}", null)
        }
        val id = next++
        waiting[id] = result
        val call = "(async () => {\n$script\n})().then(" +
            "(v) => lumtubBridge.done($id, true, String(v))," +
            "(e) => lumtubBridge.done($id, false, String(e && e.message || e)));"
        // A script run before the page loaded would be wiped by the load.
        queued?.add(call) ?: page.evaluateJavascript(call, null)
        // A page that never answers (an old WebView, say) fails the call.
        main.postDelayed({
            waiting.remove(id)?.error("botguard", "The BotGuard page did not answer in 25 s", null)
        }, 25_000)
    }

    /** Fails what is waiting with [why] and destroys the page. */
    fun close(why: String) {
        for (result in waiting.values) result.error("botguard", why, null)
        waiting.clear()
        queued = null
        view?.let {
            view = null
            it.destroy()
        }
    }
}
