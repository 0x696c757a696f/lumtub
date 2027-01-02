package io.github.lumtub.nsh;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.media.MediaMetadata;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import java.util.ArrayList;
import java.util.List;

/**
 * Keeps Lumtub playing while it is in the background, as the Flutter app's PlaybackService.kt does: a foreground
 * service with the media notification, and a MediaSession for the lock screen, headphone buttons, Bluetooth and the
 * picture-in-picture window. The buttons reach the player as broadcasts of {@link #BUTTON} to the app itself, which
 * ext/lumtub-native/src/android_media.rs hears.
 */
public final class PlaybackService extends Service {
    /**
     * The broadcast of a button: extra {@code button} (play, pause, stop, next, previous, or what {@link SoundFocus}
     * tells: taken, interrupted, over, unplugged) or {@code seek} (ms).
     */
    public static final String BUTTON = "io.github.lumtub.nsh.BUTTON";

    private static final String CHANNEL = "playback";
    private static final int NOTIFICATION = 1;
    private static final int SKIP_MS = 10_000;

    /** What the notification and the session show. */
    private static final class State {
        String title = "";
        String artist = "";
        String status = "stopped";
        boolean next;
        boolean previous;
        long position;
        long duration;
        float speed = 1f;

        State copy() {
            State s = new State();
            s.title = title;
            s.artist = artist;
            s.status = status;
            s.next = next;
            s.previous = previous;
            s.position = position;
            s.duration = duration;
            s.speed = speed;
            return s;
        }
    }

    private static final Handler main = new Handler(Looper.getMainLooper());
    private static State state = new State();
    private static PlaybackService service;
    // The service was asked for (it has not started yet), or Android refused it: the timeline ticks then do not
    // build the notification again.
    private static boolean requested;
    private static boolean denied;
    private static MediaSession session;
    private static Bitmap artwork;

    /**
     * Shows the video playing: {@code status} is playing, paused or stopped (the player is gone); {@code position} and
     * {@code duration} in ms, {@code speed} the one chosen. Any thread.
     */
    public static void update(
            Context context,
            String title,
            String artist,
            String status,
            boolean next,
            boolean previous,
            long position,
            long duration,
            float speed) {
        Context app = context.getApplicationContext();
        main.post(() -> {
            State before = state;
            State now = before.copy();
            now.title = title == null ? "" : title;
            now.artist = artist == null ? "" : artist;
            now.status = status == null ? "stopped" : status;
            now.next = next;
            now.previous = previous;
            now.position = position;
            now.duration = duration;
            now.speed = speed;
            apply(app, before, now);
        });
    }

    /** The video's picture, encoded (null: none), decoded at the size the notification shows. Any thread. */
    public static void artwork(Context context, byte[] bytes) {
        Context app = context.getApplicationContext();
        Bitmap bitmap = bytes == null ? null : decode(bytes);
        main.post(() -> {
            artwork = bitmap;
            if (session != null) session.setMetadata(metadata());
            if (service != null) show(app);
        });
    }

    private static void apply(Context app, State before, State now) {
        state = now;
        SoundFocus.follow(app, before.status, now.status);
        MediaSession session = sessionFor(app);
        if (now.status.equals("stopped")) {
            session.setActive(false);
            stop(app);
            return;
        }
        session.setActive(true);
        session.setPlaybackState(playbackState());
        if (!before.title.equals(now.title) || !before.artist.equals(now.artist) || before.duration != now.duration) {
            session.setMetadata(metadata());
        }
        // Only a change the notification shows builds it again.
        if (!before.status.equals(now.status)
                || !before.title.equals(now.title)
                || !before.artist.equals(now.artist)
                || before.next != now.next
                || before.previous != now.previous
                || (service == null && !requested && !denied)) {
            show(app);
        }
    }

    private static void stop(Context context) {
        if (service != null) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                service.stopForeground(STOP_FOREGROUND_REMOVE);
            } else {
                stopForegroundLegacy(service);
            }
            service.stopSelf();
        }
        service = null;
        requested = false;
        denied = false;
        artwork = null;
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        if (manager != null) manager.cancel(NOTIFICATION);
    }

    @SuppressWarnings("deprecation")
    static void stopForegroundLegacy(Service service) {
        service.stopForeground(true);
    }

    /** Tells the player of {@code button}, or of a seek to {@code seek} ms when it is null, as a broadcast to the app alone. */
    static void tell(Context context, String button, long seek) {
        Intent intent = new Intent(BUTTON).setPackage(context.getPackageName());
        if (button != null) intent.putExtra("button", button);
        else intent.putExtra("seek", Math.max(0, seek));
        context.sendBroadcast(intent);
    }

    private static MediaSession sessionFor(Context context) {
        if (session != null) return session;
        MediaSession made = new MediaSession(context, "Lumtub");
        made.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                tell(context, "play", 0);
            }

            @Override
            public void onPause() {
                tell(context, "pause", 0);
            }

            @Override
            public void onStop() {
                tell(context, "stop", 0);
            }

            @Override
            public void onSkipToNext() {
                tell(context, "next", 0);
            }

            @Override
            public void onSkipToPrevious() {
                tell(context, "previous", 0);
            }

            @Override
            public void onSeekTo(long position) {
                tell(context, null, position);
            }

            @Override
            public void onFastForward() {
                tell(context, null, state.position + SKIP_MS);
            }

            @Override
            public void onRewind() {
                tell(context, null, state.position - SKIP_MS);
            }
        });
        made.setSessionActivity(openApp(context));
        session = made;
        return made;
    }

    /** Brings the app's task forward, as its launcher icon does. */
    static PendingIntent openApp(Context context) {
        Intent open = context.getPackageManager().getLaunchIntentForPackage(context.getPackageName());
        if (open == null) open = new Intent().setPackage(context.getPackageName());
        open.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP);
        return PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE);
    }

    private static PlaybackState playbackState() {
        long actions = PlaybackState.ACTION_PLAY
                | PlaybackState.ACTION_PAUSE
                | PlaybackState.ACTION_PLAY_PAUSE
                | PlaybackState.ACTION_STOP
                | PlaybackState.ACTION_SEEK_TO
                | PlaybackState.ACTION_FAST_FORWARD
                | PlaybackState.ACTION_REWIND;
        if (state.next) actions |= PlaybackState.ACTION_SKIP_TO_NEXT;
        if (state.previous) actions |= PlaybackState.ACTION_SKIP_TO_PREVIOUS;
        boolean playing = state.status.equals("playing");
        return new PlaybackState.Builder()
                .setActions(actions)
                .setState(
                        playing ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED,
                        state.position,
                        playing ? state.speed : 0f)
                .build();
    }

    private static MediaMetadata metadata() {
        MediaMetadata.Builder builder = new MediaMetadata.Builder()
                .putString(MediaMetadata.METADATA_KEY_TITLE, state.title)
                .putString(MediaMetadata.METADATA_KEY_ARTIST, state.artist)
                .putLong(MediaMetadata.METADATA_KEY_DURATION, state.duration);
        if (artwork != null) builder.putBitmap(MediaMetadata.METADATA_KEY_ART, artwork);
        return builder.build();
    }

    /** The thumbnail decoded at a size the notification and lock screen show, not at the full size YouTube sends. */
    private static Bitmap decode(byte[] bytes) {
        BitmapFactory.Options bounds = new BitmapFactory.Options();
        bounds.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(bytes, 0, bytes.length, bounds);
        int sample = 1;
        while (bounds.outWidth / (sample * 2) >= 512 && bounds.outHeight / (sample * 2) >= 288) sample *= 2;
        BitmapFactory.Options options = new BitmapFactory.Options();
        options.inSampleSize = sample;
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.length, options);
    }

    private static void show(Context context) {
        Notification notification = build(context);
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        if (service != null) {
            if (manager != null) manager.notify(NOTIFICATION, notification);
            return;
        }
        requested = true;
        try {
            Intent intent = new Intent(context, PlaybackService.class);
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) context.startForegroundService(intent);
            else context.startService(intent);
        } catch (RuntimeException e) {
            // Not allowed from the background (Android 12): the notification alone, without keeping the app alive.
            requested = false;
            denied = true;
            if (manager != null) manager.notify(NOTIFICATION, notification);
        }
    }

    /** A resource of the app's own (nsh-shell/android/res), by name. */
    static int resource(Context context, String type, String name) {
        return context.getResources().getIdentifier(name, type, context.getPackageName());
    }

    static void createChannel(Context context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return;
        NotificationManager manager = context.getSystemService(NotificationManager.class);
        if (manager == null) return;
        int name = resource(context, "string", "lumtub_playback_channel");
        NotificationChannel channel = new NotificationChannel(
                CHANNEL, name != 0 ? context.getString(name) : "Playback", NotificationManager.IMPORTANCE_LOW);
        channel.setShowBadge(false);
        manager.createNotificationChannel(channel);
    }

    private static Notification.Action action(Context context, int icon, String title, String button, int code) {
        Intent intent = new Intent(context, PlaybackService.class).setAction(button);
        PendingIntent pending = PendingIntent.getService(
                context, code, intent, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        return new Notification.Action.Builder(Icon.createWithResource(context, icon), title, pending).build();
    }

    @SuppressWarnings("deprecation")
    static Notification.Builder builder(Context context) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) return new Notification.Builder(context, CHANNEL);
        return new Notification.Builder(context);
    }

    private static Notification build(Context context) {
        createChannel(context);
        Notification.Builder builder = builder(context);
        boolean playing = state.status.equals("playing");
        List<Integer> compact = new ArrayList<>();
        if (state.previous) {
            builder.addAction(action(context, android.R.drawable.ic_media_previous, "Previous", "previous", 1));
            compact.add(compact.size());
        }
        builder.addAction(
                playing
                        ? action(context, android.R.drawable.ic_media_pause, "Pause", "pause", 2)
                        : action(context, android.R.drawable.ic_media_play, "Play", "play", 3));
        compact.add(compact.size());
        if (state.next) {
            builder.addAction(action(context, android.R.drawable.ic_media_next, "Next", "next", 4));
            compact.add(compact.size());
        }
        int[] shown = new int[compact.size()];
        for (int i = 0; i < shown.length; i++) shown[i] = compact.get(i);
        Notification.MediaStyle style = new Notification.MediaStyle().setShowActionsInCompactView(shown);
        if (session != null) style.setMediaSession(session.getSessionToken());
        int icon = resource(context, "drawable", "lumtub_notification");
        builder.setSmallIcon(icon != 0 ? icon : context.getApplicationInfo().icon)
                .setContentTitle(state.title)
                .setContentText(state.artist)
                .setContentIntent(openApp(context))
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setOngoing(playing)
                .setShowWhen(false)
                .setStyle(style);
        if (artwork != null) builder.setLargeIcon(artwork);
        return builder.build();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        String action = intent == null ? null : intent.getAction();
        if (action != null) {
            switch (action) {
                case "play":
                case "pause":
                case "next":
                case "previous":
                    tell(this, action, 0);
                    return START_NOT_STICKY;
                default:
                    break;
            }
        }
        // Playback stopped between asking for the service and its start: it must still enter the foreground once,
        // then it goes at once instead of keeping a stale notification and the process alive.
        boolean stale = state.status.equals("stopped") || (service == null && !requested);
        if (!stale) {
            service = this;
            requested = false;
            denied = false;
        }
        Notification notification = build(this);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NOTIFICATION, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } else {
            startForeground(NOTIFICATION, notification);
        }
        if (stale) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) stopForeground(STOP_FOREGROUND_REMOVE);
            else stopForegroundLegacy(this);
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    @Override
    public void onTaskRemoved(Intent rootIntent) {
        // Swiping Lumtub away ends the playback with it.
        tell(this, "stop", 0);
        stop(this);
        super.onTaskRemoved(rootIntent);
    }

    @Override
    public void onDestroy() {
        if (service == this) service = null;
        super.onDestroy();
    }
}
