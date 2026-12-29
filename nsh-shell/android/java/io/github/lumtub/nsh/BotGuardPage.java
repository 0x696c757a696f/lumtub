package io.github.lumtub.nsh;

import android.annotation.SuppressLint;
import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CountDownLatch;
import org.json.JSONArray;
import org.json.JSONException;

/**
 * The hidden page Google's BotGuard runs in for a PO token, as the Flutter app's BotGuardPage.kt: {@link #run}
 * evaluates an async function body and answers the string it returns, {@link #close} destroys the page. The page is
 * about:blank and never loads anything; ext/lumtub-native's po_token.rs makes every request. It is made only when a
 * token is needed and closed right after, so it holds no memory while videos play. A renderer the system kills fails
 * the waiting call instead of taking the app down with it. The page gets no bridge to the app: each answer is left in
 * the page and read back by polling it.
 */
public final class BotGuardPage {
    /** How long a script may take before the call fails. */
    private static final long LIMIT_MS = 25_000;

    /** The answer of one script: a value or a failure. */
    private static final class Answer {
        final CountDownLatch done = new CountDownLatch(1);
        String value;
        String error;

        void finish(String value, String error) {
            if (done.getCount() == 0) return;
            this.value = value;
            this.error = error;
            done.countDown();
        }
    }

    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static final Map<Integer, Answer> WAITING = new HashMap<>();

    // The fields below are read and written on the main thread only.
    private static WebView view;
    /** Scripts asked for before the blank page finished loading. */
    private static List<String> queued;
    private static int next;

    private BotGuardPage() {}

    /**
     * Runs the async function body {@code script} in the page and answers the string it returns; blocks, so never call
     * it on the main thread. Throws with the reason when the page fails or does not answer.
     */
    public static String run(final Context context, final String script) {
        final Answer answer = new Answer();
        MAIN.post(() -> start(context.getApplicationContext(), script, answer));
        try {
            if (!answer.done.await(LIMIT_MS + 5_000, java.util.concurrent.TimeUnit.MILLISECONDS)) {
                throw new IllegalStateException("The BotGuard page did not answer in time");
            }
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
            throw new IllegalStateException("Interrupted");
        }
        if (answer.error != null) throw new IllegalStateException(answer.error);
        return answer.value;
    }

    /** Fails what is waiting and destroys the page. */
    public static void close() {
        MAIN.post(() -> end("closed"));
    }

    @SuppressLint("SetJavaScriptEnabled")
    private static WebView page(Context context) {
        if (view != null) return view;
        WebView made = new WebView(context);
        made.getSettings().setJavaScriptEnabled(true);
        made.getSettings().setAllowFileAccess(false);
        made.getSettings().setAllowContentAccess(false);
        made.getSettings().setBlockNetworkLoads(true);
        queued = new ArrayList<>();
        made.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView page, String url) {
                if (page != view || queued == null) return;
                List<String> ready = queued;
                queued = null;
                for (String call : ready) page.evaluateJavascript(call, null);
            }

            // The page stays the blank one it was made with.
            @Override
            public boolean shouldOverrideUrlLoading(WebView page, WebResourceRequest request) {
                return true;
            }

            // Without this the system ends Lumtub with the renderer.
            @Override
            public boolean onRenderProcessGone(WebView page, RenderProcessGoneDetail detail) {
                if (page == view) end("The BotGuard page's renderer was ended");
                else page.destroy();
                return true;
            }
        });
        made.loadUrl("about:blank");
        view = made;
        return made;
    }

    private static void start(Context context, String script, Answer answer) {
        WebView page;
        try {
            page = page(context);
        } catch (RuntimeException e) {
            // No WebView on this device (some TV boxes, AOSP builds).
            answer.finish(null, "No WebView: " + e.getMessage());
            return;
        }
        int id = next++;
        WAITING.put(id, answer);
        String keep = "(a) => { (globalThis.lumtubAnswers ||= {})[" + id + "] = a; }";
        String call = "(async () => {\n" + script + "\n})().then("
                + "(v) => (" + keep + ")({ok: true, value: String(v)}),"
                + "(e) => (" + keep + ")({ok: false, value: String(e && e.message || e)})); void 0;";
        // A script run before the page loaded would be wiped by the load.
        if (queued != null) queued.add(call);
        else page.evaluateJavascript(call, null);
        poll(id, page, System.currentTimeMillis() + LIMIT_MS);
    }

    /** Answers {@code id} from what the page left for it, or looks again soon. */
    private static void poll(final int id, final WebView page, final long until) {
        if (WAITING.get(id) == null || page != view) return;
        String read = "(() => { const a = globalThis.lumtubAnswers && globalThis.lumtubAnswers[" + id + "];"
                + " if (!a) return null; delete globalThis.lumtubAnswers[" + id + "]; return [a.ok, a.value]; })()";
        page.evaluateJavascript(read, json -> {
            // evaluateJavascript answers the value as JSON: here [ok, value] or null.
            JSONArray reply = null;
            try {
                reply = json == null ? null : new JSONArray(json);
            } catch (JSONException e) {
                // Not an answer yet.
            }
            Answer answer = WAITING.get(id);
            if (answer == null) return;
            if (reply != null) {
                WAITING.remove(id);
                String value = reply.optString(1);
                if (reply.optBoolean(0)) answer.finish(value, null);
                else answer.finish(null, value);
            } else if (System.currentTimeMillis() > until) {
                // A page that never answers (an old WebView, say) fails the call.
                WAITING.remove(id);
                answer.finish(null, "The BotGuard page did not answer in 25 s");
            } else {
                MAIN.postDelayed(() -> poll(id, page, until), 50);
            }
        });
    }

    private static void end(String why) {
        for (Answer answer : WAITING.values()) answer.finish(null, why);
        WAITING.clear();
        queued = null;
        WebView old = view;
        view = null;
        if (old != null) old.destroy();
    }
}
