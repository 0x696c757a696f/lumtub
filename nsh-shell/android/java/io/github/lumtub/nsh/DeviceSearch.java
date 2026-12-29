package io.github.lumtub.nsh;

import android.content.Context;
import android.net.wifi.WifiManager;

/**
 * Wi-Fi drops multicast answers (mDNS, SSDP) to save power unless a lock is held: taken while a search for cast
 * devices runs. Started by ext/lumtub-native/src/android_phone.rs.
 */
public final class DeviceSearch {
    private static WifiManager.MulticastLock lock;

    private DeviceSearch() {}

    /** Takes the lock; searches that overlap are counted. */
    public static synchronized void hold(Context context) {
        if (lock == null) {
            WifiManager wifi = (WifiManager) context.getApplicationContext().getSystemService(Context.WIFI_SERVICE);
            if (wifi == null) return;
            lock = wifi.createMulticastLock("lumtub:cast-search");
        }
        lock.acquire();
    }

    /** Gives back one [hold]. */
    public static synchronized void release() {
        if (lock != null && lock.isHeld()) lock.release();
    }
}
