package io.github.lumtub.nsh;

import android.app.Notification;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;

/**
 * Keeps Lumtub awake while Google sign-in goes on in the browser, as the Flutter app's SignInService.kt does. Google
 * sends the browser back to a server Lumtub runs on 127.0.0.1; without a foreground service Android freezes the app
 * once the browser is in front, and the browser's return times out. A short service: Android stops it after a few
 * minutes, as long as sign-in waits anyway.
 */
public final class SignInService extends Service {
    private static final int NOTIFICATION = 2;

    /** Starts it; where Android refuses, sign-in still works as long as the app keeps running. */
    public static void start(Context context) {
        Intent intent = new Intent(context, SignInService.class);
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) context.startForegroundService(intent);
            else context.startService(intent);
        } catch (IllegalStateException | SecurityException refused) {
            android.util.Log.w("Lumtub", "Android refused the sign-in service", refused);
        }
    }

    public static void stop(Context context) {
        context.stopService(new Intent(context, SignInService.class));
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        PlaybackService.createChannel(this);
        int icon = PlaybackService.resource(this, "drawable", "lumtub_notification");
        int title = PlaybackService.resource(this, "string", "lumtub_sign_in_waiting");
        Notification notification = PlaybackService.builder(this)
                .setSmallIcon(icon != 0 ? icon : getApplicationInfo().icon)
                .setContentTitle(title != 0 ? getString(title) : "Waiting for Google sign-in")
                .setOngoing(true)
                .build();
        try {
            if (Build.VERSION.SDK_INT >= 34) {
                startForeground(NOTIFICATION, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_SHORT_SERVICE);
            } else {
                startForeground(NOTIFICATION, notification);
            }
        } catch (IllegalStateException | SecurityException refused) {
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    @Override
    public void onTimeout(int startId) {
        stopSelf();
    }
}
