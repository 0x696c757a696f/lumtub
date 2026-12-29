package io.github.lumtub.nsh;

import android.content.ComponentName;
import android.content.Context;
import android.content.pm.PackageManager;

/**
 * The home screen icon (Settings, Appearance, App icon), as the Flutter app's MainActivity.setAppIcon: one of the
 * launcher entries in nsh.json is on and the others are off.
 */
public final class HomeIcon {
    private static final String[] ENTRIES = {"ClassicIcon", "TaborIcon", "GoldIcon"};

    /** Turns the entry {@code want} on, and the others off once it is. */
    public static void show(Context context, String want) {
        turn(context, want, true);
        for (String entry : ENTRIES) {
            if (!entry.equals(want)) turn(context, entry, false);
        }
    }

    private static void turn(Context context, String entry, boolean on) {
        PackageManager packages = context.getPackageManager();
        ComponentName component = new ComponentName(context, "io.github.lumtub.nsh." + entry);
        try {
            int now = packages.getComponentEnabledSetting(component);
            boolean isOn = now == PackageManager.COMPONENT_ENABLED_STATE_ENABLED
                    || now == PackageManager.COMPONENT_ENABLED_STATE_DEFAULT && entry.equals(ENTRIES[0]);
            if (isOn == on) return;
            int state = on
                    ? PackageManager.COMPONENT_ENABLED_STATE_ENABLED
                    : PackageManager.COMPONENT_ENABLED_STATE_DISABLED;
            packages.setComponentEnabledSetting(component, state, PackageManager.DONT_KILL_APP);
        } catch (IllegalArgumentException missing) {
            android.util.Log.w("Lumtub", "No launcher entry " + entry, missing);
        }
    }

    private HomeIcon() {}
}
