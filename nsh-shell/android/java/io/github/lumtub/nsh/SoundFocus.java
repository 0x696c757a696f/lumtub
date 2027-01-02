package io.github.lumtub.nsh;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;

/**
 * Asks Android for the sound while a video plays, and tells the player when a call or another app takes it and when
 * the headphones are pulled out: {@code lumtub_player::sound_held} decides what the video does then. Android lowers
 * the video by itself while a navigation app speaks (before Android 8 both are heard). Main thread.
 */
final class SoundFocus {
    private static final Handler main = new Handler(Looper.getMainLooper());
    private static Context app;
    // The sound is asked for.
    private static boolean asked;
    // Another app has it for a while: it is not given up then, or its return would not be told.
    private static boolean lent;
    private static AudioFocusRequest request;

    private static final AudioManager.OnAudioFocusChangeListener changes = SoundFocus::changed;
    private static final BroadcastReceiver unplugged = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent intent) {
            if (!asked || !AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(intent.getAction())) return;
            if (lent) giveUp();
            PlaybackService.tell(app, "unplugged", 0);
        }
    };

    private SoundFocus() {}

    /** The video went from status {@code before} to {@code now}. */
    static void follow(Context context, String before, String now) {
        app = context;
        if (now.equals("playing")) {
            if (!before.equals("playing") && !ask()) PlaybackService.tell(app, "taken", 0);
        } else if (!lent || now.equals("stopped")) {
            giveUp();
        }
    }

    /** Whether the video may sound: not during a call. */
    private static boolean ask() {
        AudioManager audio = app.getSystemService(AudioManager.class);
        if (audio == null) return true;
        lent = false;
        int answer;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            if (request == null) {
                request = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                        .setAudioAttributes(new AudioAttributes.Builder()
                                .setUsage(AudioAttributes.USAGE_MEDIA)
                                .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE)
                                .build())
                        .setOnAudioFocusChangeListener(changes, main)
                        .build();
            }
            answer = audio.requestAudioFocus(request);
        } else {
            answer = askLegacy(audio);
        }
        if (answer != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) {
            giveUp();
            return false;
        }
        if (!asked) app.registerReceiver(unplugged, new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY));
        asked = true;
        return true;
    }

    @SuppressWarnings("deprecation")
    private static int askLegacy(AudioManager audio) {
        return audio.requestAudioFocus(changes, AudioManager.STREAM_MUSIC, AudioManager.AUDIOFOCUS_GAIN);
    }

    private static void giveUp() {
        lent = false;
        if (!asked) return;
        asked = false;
        app.unregisterReceiver(unplugged);
        AudioManager audio = app.getSystemService(AudioManager.class);
        if (audio == null) return;
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) audio.abandonAudioFocusRequest(request);
        else giveUpLegacy(audio);
    }

    @SuppressWarnings("deprecation")
    private static void giveUpLegacy(AudioManager audio) {
        audio.abandonAudioFocus(changes);
    }

    private static void changed(int change) {
        if (!asked) return;
        switch (change) {
            case AudioManager.AUDIOFOCUS_LOSS:
                giveUp();
                PlaybackService.tell(app, "taken", 0);
                break;
            case AudioManager.AUDIOFOCUS_LOSS_TRANSIENT:
                lent = true;
                PlaybackService.tell(app, "interrupted", 0);
                break;
            case AudioManager.AUDIOFOCUS_GAIN:
                if (!lent) break;
                lent = false;
                PlaybackService.tell(app, "over", 0);
                break;
            default:
                break;
        }
    }
}
