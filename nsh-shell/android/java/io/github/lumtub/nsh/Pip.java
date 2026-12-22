package io.github.lumtub.nsh;

import android.app.Activity;
import android.app.Application;
import android.app.PictureInPictureParams;
import android.content.Context;
import android.content.ContextWrapper;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.util.Rational;
import android.view.View;

/**
 * The system's picture in picture for the activity the player is in, as the Flutter app's MainActivity does it:
 * entered from the player's button, or by Android itself on going home while {@link #set} allows it (Android 12 and
 * later; before, as the activity pauses for the user leaving it). Its start and end reach the player as broadcasts
 * of {@link #CHANGED} (extra {@code on}), which ext/lumtub-native/src/android_media.rs hears. UI thread.
 */
public final class Pip {
    /** The broadcast of picture in picture starting or ending: extra {@code on}. */
    public static final String CHANGED = "io.github.lumtub.nsh.PIP";

    private static final String TAG = "io.github.lumtub.nsh.Pip";

    private static boolean auto;
    private static Rational aspect = new Rational(16, 9);
    private static Activity watched;
    private static boolean listening;

    private Pip() {}

    /** Whether going home now enters picture in picture, and the video's width over its height (0: unknown). */
    public static void set(View view, boolean on, double ratio) {
        Activity activity = activityOf(view.getContext());
        if (activity == null) return;
        auto = on;
        aspect = rationalOf(ratio);
        watch(activity);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            try {
                activity.setPictureInPictureParams(params());
            } catch (IllegalStateException e) {
                // The activity does not support it: nothing to set.
            }
        }
    }

    /** Keeps the screen on while {@code view} shows and {@code on}. Any thread. */
    public static void keepScreenOn(View view, boolean on) {
        view.post(() -> view.setKeepScreenOn(on));
    }

    /** Enters picture in picture now; false where Android has none or refuses. */
    public static boolean enter(View view, double ratio) {
        Activity activity = activityOf(view.getContext());
        if (activity == null) return false;
        aspect = rationalOf(ratio);
        watch(activity);
        return enter(activity);
    }

    private static boolean enter(Activity activity) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return false;
        if (!activity.getPackageManager().hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)) return false;
        try {
            return activity.enterPictureInPictureMode(params());
        } catch (IllegalStateException | IllegalArgumentException e) {
            return false;
        }
    }

    private static PictureInPictureParams params() {
        PictureInPictureParams.Builder builder = new PictureInPictureParams.Builder().setAspectRatio(aspect);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            builder.setAutoEnterEnabled(auto).setSeamlessResizeEnabled(true);
        }
        return builder.build();
    }

    /** Android allows ratios from 1:2.39 to 2.39:1. */
    private static Rational rationalOf(double ratio) {
        double wanted = Double.isFinite(ratio) && ratio > 0 ? ratio : 16.0 / 9;
        double clamped = Math.min(Math.max(wanted, 1 / 2.39 + 0.01), 2.39 - 0.01);
        return new Rational((int) (clamped * 10000), 10000);
    }

    /** The activity {@code context} is, or wraps. */
    static Activity activityOf(Context context) {
        while (context != null) {
            if (context instanceof Activity) return (Activity) context;
            if (!(context instanceof ContextWrapper)) return null;
            context = ((ContextWrapper) context).getBaseContext();
        }
        return null;
    }

    /** Hears {@code activity} enter and leave picture in picture, and before Android 12 its pausing. */
    @SuppressWarnings("deprecation")
    private static void watch(Activity activity) {
        watched = activity;
        android.app.FragmentManager fragments = activity.getFragmentManager();
        if (fragments.findFragmentByTag(TAG) == null) {
            fragments.beginTransaction().add(new Watch(), TAG).commitAllowingStateLoss();
        }
        if (listening || Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) return;
        listening = true;
        activity.getApplication().registerActivityLifecycleCallbacks(new Paused());
    }

    /**
     * Before Android 12 the app enters picture in picture itself as the user leaves it (MainActivity's
     * onUserLeaveHint): Android allows it while the activity pauses for that, and refuses it for a dialog or
     * another activity of the app's own over it.
     */
    private static final class Paused implements Application.ActivityLifecycleCallbacks {
        @Override
        public void onActivityPaused(Activity activity) {
            if (auto && activity == watched && !activity.isFinishing() && !activity.isChangingConfigurations()) {
                enter(activity);
            }
        }

        @Override
        public void onActivityCreated(Activity activity, Bundle state) {}

        @Override
        public void onActivityStarted(Activity activity) {}

        @Override
        public void onActivityResumed(Activity activity) {}

        @Override
        public void onActivityStopped(Activity activity) {}

        @Override
        public void onActivitySaveInstanceState(Activity activity, Bundle state) {}

        @Override
        public void onActivityDestroyed(Activity activity) {
            if (activity == watched) watched = null;
        }
    }

    /** A fragment without a view, for the activity's picture-in-picture changes, which only it hears. */
    @SuppressWarnings("deprecation")
    public static final class Watch extends android.app.Fragment {
        public Watch() {}

        @Override
        public void onPictureInPictureModeChanged(boolean on) {
            super.onPictureInPictureModeChanged(on);
            Context context = getActivity();
            if (context == null) return;
            context.sendBroadcast(new Intent(CHANGED).setPackage(context.getPackageName()).putExtra("on", on));
        }
    }
}
