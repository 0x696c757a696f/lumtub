package io.github.lumtub.nsh;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;

/**
 * Takes what another app shares to Lumtub, and a YouTube link opened with it, and brings Lumtub forward, which asks for
 * it then ({@link #take}). The text comes from any app: {@code lumtub_extractor::shared_link} reads nothing but a
 * video's id and a time from it, and else it is words to search for.
 */
public final class OpenActivity extends Activity {
    /** A link and a title fit in this; no more is read. */
    private static final int MOST = 2000;

    private static String waiting;

    /** What was shared last and not asked for yet, else null. Any thread. */
    public static synchronized String take() {
        String text = waiting;
        waiting = null;
        return text;
    }

    private static synchronized void keep(CharSequence text) {
        if (text != null) waiting = text.subSequence(0, Math.min(text.length(), MOST)).toString();
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Intent intent = getIntent();
        if (Intent.ACTION_SEND.equals(intent.getAction())) keep(intent.getCharSequenceExtra(Intent.EXTRA_TEXT));
        else if (Intent.ACTION_VIEW.equals(intent.getAction())) keep(intent.getDataString());
        Intent app = getPackageManager().getLaunchIntentForPackage(getPackageName());
        if (app != null) startActivity(app);
        finish();
    }
}
