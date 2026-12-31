package io.github.lumtub.nsh;

import android.app.Activity;
import android.os.Build;
import android.view.Display;
import android.view.View;
import android.view.WindowManager;
import java.lang.ref.WeakReference;

/**
 * 匹配帧率, as the Flutter app's MainActivity {@code fitFrameRate} does it: a screen that offers several refresh rates
 * switches to one of the same size the video's frame rate divides (24 Hz for a film), the fewest repeats first; none
 * when the screen's own mode already fits or nothing does. With no video to fit, a phone or tablet shows the app at the
 * highest rate it has at that size (90, 120 Hz): many keep an app that does not ask at 60. UI thread.
 */
public final class FrameRate {
    /** The mode the system chose before the app asked for one. */
    private static Display.Mode ownMode;

    /** The rate asked for with no video to fit; 0 leaves it to the system. */
    private static float restRate;

    /** The activity whose screen is fitted to a video. */
    private static WeakReference<Activity> fitted = new WeakReference<>(null);

    private FrameRate() {}

    /** Shows {@code activity} at the screen's highest rate where {@code on}, else at the system's choice. */
    public static void smooth(Activity activity, boolean on) {
        Display display = displayOf(activity);
        if (display == null) return;
        Display.Mode own = own(activity, display);
        float highest = own.getRefreshRate();
        for (Display.Mode mode : display.getSupportedModes()) {
            if (sameSize(mode, own)) highest = Math.max(highest, mode.getRefreshRate());
        }
        restRate = on ? highest : 0;
        // A screen fitted to a video stays so until the video lets it go. An activity made anew has asked for nothing
        // yet, whatever the one before it had.
        if (fitted.get() != activity) ask(activity, 0, restRate);
    }

    /** Fits the screen of the activity {@code view} is in to {@code fps}; 0 ends the fit. */
    public static void fit(View view, double fps) {
        Activity activity = Pip.activityOf(view.getContext());
        if (activity == null) return;
        Display display = displayOf(activity);
        if (display == null) return;
        // No rate to fit: NaN and infinity are none either.
        boolean none = !(fps >= 1) || Double.isInfinite(fps);
        fitted = new WeakReference<>(none ? null : activity);
        if (none) {
            ask(activity, 0, restRate);
            return;
        }
        Display.Mode own = own(activity, display);
        int id = 0;
        if (repeats(own, fps) > 0) {
            // By name where the app asks for a higher rate at rest, which would else be given up for the system's own.
            if (restRate > 0) id = own.getModeId();
        } else {
            int fewest = Integer.MAX_VALUE;
            for (Display.Mode mode : display.getSupportedModes()) {
                int times = repeats(mode, fps);
                if (times > 0 && times < fewest && sameSize(mode, own)) {
                    fewest = times;
                    id = mode.getModeId();
                }
            }
        }
        // With no mode that fits, the screen stays as at rest.
        ask(activity, id, id == 0 ? restRate : 0);
    }

    @SuppressWarnings("deprecation")
    private static Display displayOf(Activity activity) {
        return Build.VERSION.SDK_INT >= Build.VERSION_CODES.R
                ? activity.getDisplay()
                : activity.getWindowManager().getDefaultDisplay();
    }

    private static Display.Mode own(Activity activity, Display display) {
        WindowManager.LayoutParams attributes = activity.getWindow().getAttributes();
        Display.Mode now = display.getMode();
        boolean asked = attributes.preferredDisplayModeId != 0 || attributes.preferredRefreshRate != 0;
        if (!asked || ownMode == null || !sameSize(ownMode, now)) ownMode = now;
        return ownMode;
    }

    private static boolean sameSize(Display.Mode mode, Display.Mode own) {
        return mode.getPhysicalWidth() == own.getPhysicalWidth()
                && mode.getPhysicalHeight() == own.getPhysicalHeight();
    }

    private static void ask(Activity activity, int mode, float rate) {
        WindowManager.LayoutParams attributes = activity.getWindow().getAttributes();
        if (attributes.preferredDisplayModeId == mode && attributes.preferredRefreshRate == rate) return;
        attributes.preferredDisplayModeId = mode;
        attributes.preferredRefreshRate = rate;
        activity.getWindow().setAttributes(attributes);
    }

    /** How many times {@code mode} shows each frame at {@code fps}; 0 when it does not divide evenly. */
    private static int repeats(Display.Mode mode, double fps) {
        double ratio = mode.getRefreshRate() / fps;
        long whole = Math.round(ratio);
        return whole >= 1 && Math.abs(ratio - whole) < 0.01 * whole ? (int) whole : 0;
    }
}
