package io.github.lumtub.nsh;

import android.app.Activity;
import android.os.Build;
import android.view.Display;
import android.view.View;
import android.view.WindowManager;

/**
 * 匹配帧率, as the Flutter app's MainActivity {@code fitFrameRate} does it: a screen that offers several refresh rates
 * switches to one of the same size the video's frame rate divides (24 Hz for a film), the fewest repeats first; none
 * when the screen's own mode already fits or nothing does. UI thread.
 */
public final class FrameRate {
    private static Display.Mode ownMode;

    private FrameRate() {}

    /** Fits the screen of the activity {@code view} is in to {@code fps}; 0 gives it its own mode back. */
    @SuppressWarnings("deprecation")
    public static void fit(View view, double fps) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.M) return;
        Activity activity = Pip.activityOf(view.getContext());
        if (activity == null) return;
        Display display = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                ? activity.getDisplay()
                : activity.getWindowManager().getDefaultDisplay();
        if (display == null) return;
        WindowManager.LayoutParams attributes = activity.getWindow().getAttributes();
        if (attributes.preferredDisplayModeId == 0) ownMode = display.getMode();
        Display.Mode own = ownMode != null ? ownMode : display.getMode();
        int id = 0;
        if (fps >= 1 && repeats(own, fps) == 0) {
            int fewest = Integer.MAX_VALUE;
            for (Display.Mode mode : display.getSupportedModes()) {
                int times = repeats(mode, fps);
                if (times > 0
                        && times < fewest
                        && mode.getPhysicalWidth() == own.getPhysicalWidth()
                        && mode.getPhysicalHeight() == own.getPhysicalHeight()) {
                    fewest = times;
                    id = mode.getModeId();
                }
            }
        }
        if (attributes.preferredDisplayModeId == id) return;
        attributes.preferredDisplayModeId = id;
        activity.getWindow().setAttributes(attributes);
    }

    /** How many times {@code mode} shows each frame at {@code fps}; 0 when it does not divide evenly. */
    private static int repeats(Display.Mode mode, double fps) {
        double ratio = mode.getRefreshRate() / fps;
        long whole = Math.round(ratio);
        return whole >= 1 && Math.abs(ratio - whole) < 0.01 * whole ? (int) whole : 0;
    }
}
