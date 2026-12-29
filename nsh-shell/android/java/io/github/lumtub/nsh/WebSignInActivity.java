package io.github.lumtub.nsh;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Color;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.webkit.CookieManager;
import android.webkit.WebResourceRequest;
import android.webkit.WebStorage;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.window.OnBackInvokedDispatcher;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;

/**
 * Google's sign-in to YouTube in a page of Lumtub's own, for the cookies members-only videos need: on Android no other
 * app's cookies can be read, as in the Flutter app's WebSignInActivity.kt. Only the sign-in is shown here; nothing is played in it.
 * Once YouTube shows signed in, the youtube.com cookies go to a file only this app can read (ext/lumtub-native's
 * account sign-in takes them and wipes it), and every cookie and bit of storage the page left is deleted. Started for a
 * result by ext/lumtub-native/src/android_phone.rs: {@link #PATH} of the result's intent is that file.
 */
public final class WebSignInActivity extends Activity {
    /** The result intent's extra: the file the cookies are in. */
    public static final String PATH = "path";

    private static final String FILE = "web-sign-in.txt";
    private static final String SIGN_IN = "https://accounts.google.com/ServiceLogin?service=youtube&passive=true"
            + "&continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue"
            + "%26next%3Dhttps%253A%252F%252Fm.youtube.com%252F";

    private WebView web;
    private boolean done;

    @SuppressLint("SetJavaScriptEnabled")
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // NSH's manifest takes the system's new back gesture, which no longer calls onBackPressed from Android 13 on.
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher()
                    .registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::back);
        }
        // One an earlier sign-in left when the app was closed under it.
        new File(getNoBackupFilesDir(), FILE).delete();
        final WebView view = new WebView(this);
        web = view;
        view.getSettings().setJavaScriptEnabled(true);
        view.getSettings().setDomStorageEnabled(true);
        // Google's pages only: nothing on the phone is theirs to read.
        view.getSettings().setAllowFileAccess(false);
        view.getSettings().setAllowContentAccess(false);
        // Google turns away pages that call themselves an app's web view; this one is only the sign-in, as in the
        // phone's own browser.
        view.getSettings().setUserAgentString(view.getSettings().getUserAgentString().replace("; wv", ""));
        CookieManager.getInstance().setAcceptCookie(true);
        view.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest request) {
                // The sign-in is Google's, YouTube's and their static files' https pages; nothing else opens here.
                Uri uri = request.getUrl();
                return !("https".equals(uri.getScheme()) && signInHost(uri.getHost()));
            }

            @Override
            public void onPageFinished(WebView v, String url) {
                if (url != null) check(url);
            }
        });
        FrameLayout root = new FrameLayout(this);
        // No white flash in dark mode before Google's page draws.
        boolean night = (getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK)
                == Configuration.UI_MODE_NIGHT_YES;
        root.setBackgroundColor(night ? Color.BLACK : Color.WHITE);
        view.setBackgroundColor(night ? Color.BLACK : Color.WHITE);
        root.addView(view, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT));
        root.setOnApplyWindowInsetsListener((v, insets) -> {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                android.graphics.Insets bars = insets.getInsets(
                        WindowInsets.Type.systemBars() | WindowInsets.Type.ime());
                v.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            } else {
                v.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                        insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            }
            return insets;
        });
        setContentView(root);
        // Cookies are removed in the background; the page opens only once an earlier account's are gone.
        forget(() -> {
            if (!isDestroyed() && web == view) view.loadUrl(SIGN_IN);
        });
    }

    /** Whether {@code host} is google.com, youtube.com or gstatic.com, or a subdomain of one. */
    private static boolean signInHost(String host) {
        if (host == null) return false;
        for (String name : new String[] {"google.com", "youtube.com", "gstatic.com"}) {
            if (host.equals(name) || host.endsWith("." + name)) return true;
        }
        return false;
    }

    /** Takes the cookies once YouTube shows the account signed in. */
    private void check(String url) {
        if (done) return;
        String host = Uri.parse(url).getHost();
        if (host == null || !(host.equals("youtube.com") || host.endsWith(".youtube.com"))) return;
        String cookies = CookieManager.getInstance().getCookie("https://www.youtube.com");
        if (cookies == null) return;
        boolean signedIn = false;
        for (String pair : cookies.split(";")) {
            String name = pair.split("=", 2)[0].trim();
            if (name.equals("SAPISID") || name.equals("__Secure-3PAPISID")) signedIn = true;
        }
        if (!signedIn) return;
        done = true;
        File file = new File(getNoBackupFilesDir(), FILE);
        try (FileOutputStream out = new FileOutputStream(file)) {
            out.write(cookies.getBytes(StandardCharsets.UTF_8));
        } catch (IOException e) {
            done = false;
            return;
        }
        file.setReadable(false, false);
        file.setReadable(true, true);
        setResult(RESULT_OK, new Intent().putExtra(PATH, file.getAbsolutePath()));
        finish();
    }

    /** Back goes a page back in the sign-in, and leaves it from its first page. */
    private void back() {
        if (web != null && web.canGoBack()) web.goBack();
        else finish();
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        back();
    }

    @Override
    protected void onDestroy() {
        if (web != null) {
            web.stopLoading();
            web.clearHistory();
            web.clearCache(true);
            web.destroy();
        }
        web = null;
        forget(null);
        super.onDestroy();
    }

    /** Deletes every cookie and bit of storage a sign-in page left, then runs {@code then}. */
    private void forget(final Runnable then) {
        WebStorage.getInstance().deleteAllData();
        final CookieManager cookies = CookieManager.getInstance();
        cookies.removeAllCookies(ok -> {
            cookies.flush();
            if (then != null) then.run();
        });
    }
}
