package io.github.lumtub.nsh;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;

/**
 * Keeps downloads and recordings going while Lumtub is in the background or swiped away, where Android would freeze it:
 * the service runs for as long as one does, and its notification shows how far they are. Main thread, but for
 * {@link #update}.
 */
public final class DownloadService extends Service {
    private static final String CHANNEL = "lumtub.downloads";
    private static final int NOTIFICATION = 3;

    private static final Handler main = new Handler(Looper.getMainLooper());
    private static DownloadService service;
    // How many run (0: none), the title of the one that runs alone, and how far they are in percent (-1: unknown).
    private static int count;
    private static String title = "";
    private static int percent;
    // The service was asked for, or Android refused it: not again for the same downloads.
    private static boolean asked;

    /** {@code running} downloads run now (0: none is left), {@code done} percent of them (-1: unknown). Any thread. */
    public static void update(Context context, int running, String name, int done) {
        Context app = context.getApplicationContext();
        main.post(() -> {
            count = running;
            title = name == null ? "" : name;
            percent = done;
            if (running == 0) {
                asked = false;
                if (service != null) service.end();
            } else if (service != null) {
                NotificationManager manager = app.getSystemService(NotificationManager.class);
                if (manager != null) manager.notify(NOTIFICATION, build(app));
            } else if (!asked) {
                start(app);
            }
        });
    }

    private static void start(Context context) {
        asked = true;
        Intent intent = new Intent(context, DownloadService.class);
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) context.startForegroundService(intent);
            else context.startService(intent);
        } catch (IllegalStateException | SecurityException refused) {
            // From the background (Android 12): they go on for as long as the app keeps running.
            android.util.Log.w("Lumtub", "Android refused the download service", refused);
        }
    }

    private static String text(Context context, String name, String english) {
        int text = PlaybackService.resource(context, "string", name);
        return text != 0 ? context.getString(text) : english;
    }

    @SuppressWarnings("deprecation")
    private static Notification build(Context context) {
        Notification.Builder builder;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            NotificationManager manager = context.getSystemService(NotificationManager.class);
            NotificationChannel channel = new NotificationChannel(
                    CHANNEL,
                    text(context, "lumtub_downloads_channel", "Downloads"),
                    NotificationManager.IMPORTANCE_LOW);
            channel.setShowBadge(false);
            if (manager != null) manager.createNotificationChannel(channel);
            builder = new Notification.Builder(context, CHANNEL);
        } else {
            builder = new Notification.Builder(context);
        }
        String downloading = text(context, "lumtub_downloading", "Downloading…");
        boolean one = count == 1 && !title.isEmpty();
        builder.setSmallIcon(android.R.drawable.stat_sys_download)
                .setContentTitle(one ? title : downloading)
                .setContentIntent(PlaybackService.openApp(context))
                .setOnlyAlertOnce(true)
                .setShowWhen(false)
                .setOngoing(true)
                .setProgress(100, Math.max(0, percent), percent < 0);
        if (one) builder.setContentText(downloading);
        else if (count > 1) builder.setNumber(count).setContentText(String.valueOf(count));
        return builder.build();
    }

    private void end() {
        if (service == this) service = null;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) stopForeground(STOP_FOREGROUND_REMOVE);
        else PlaybackService.stopForegroundLegacy(this);
        stopSelf();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        service = this;
        try {
            Notification notification = build(this);
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                startForeground(NOTIFICATION, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
            } else {
                startForeground(NOTIFICATION, notification);
            }
        } catch (IllegalStateException | SecurityException refused) {
            end();
            return START_NOT_STICKY;
        }
        // The last one ended between asking for the service and its start, which had to show itself once.
        if (count == 0) end();
        return START_NOT_STICKY;
    }

    /** Android 15 gives such a service six hours a day: they then go on as long as the app keeps running. */
    @Override
    public void onTimeout(int startId, int type) {
        end();
    }

    @Override
    public void onDestroy() {
        if (service == this) service = null;
        super.onDestroy();
    }
}
