package io.github.lumtub.nsh;

import android.app.Activity;
import android.provider.Settings;
import android.view.WindowManager;

/** How bright the screen is while Lumtub shows, as a finger on the video sets it; the phone's own setting stays. UI thread. */
public final class ScreenLight {
    /** The system's brightness setting goes up to here; some phones count further and keep the scale to themselves. */
    private static final int SETTING_MAX = 255;

    private ScreenLight() {}

    /** 0 to 1: the app's own, else the phone's setting; -1 where that is unknown. */
    public static float now(Activity activity) {
        float own = activity.getWindow().getAttributes().screenBrightness;
        if (own >= 0) return own;
        int set = Settings.System.getInt(activity.getContentResolver(), Settings.System.SCREEN_BRIGHTNESS, -1);
        return set < 0 || set > SETTING_MAX ? -1 : (float) set / SETTING_MAX;
    }

    /** {@code light} 0 to 1; below 0 gives the screen back to the phone's setting. */
    public static void set(Activity activity, float light) {
        WindowManager.LayoutParams attributes = activity.getWindow().getAttributes();
        attributes.screenBrightness = light < 0 ? WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE : light;
        activity.getWindow().setAttributes(attributes);
    }
}
