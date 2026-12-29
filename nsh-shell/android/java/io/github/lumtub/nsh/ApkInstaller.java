package io.github.lumtub.nsh;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.net.ConnectivityManager;
import android.os.Build;
import android.util.Log;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Installs a downloaded and verified Lumtub APK over the running app with Android's package installer, as the Flutter
 * app's ApkInstaller.kt does. The installer asks the user, except that Android 12 and later let an update of an app go
 * through without a question when the same installer put the app there. Android itself checks that the APK is signed
 * with the same key as the installed app. Started by ext/lumtub-native/src/android_phone.rs.
 */
public final class ApkInstaller {
    private static final String TAG = "Lumtub";

    private ApkInstaller() {}

    /** Hands the APK at [path] to the installer; throws when it cannot be read or the session cannot start. */
    public static void install(Context context, String path) throws IOException {
        File apk = new File(path);
        if (!apk.isFile()) throw new IOException(path + " is missing");
        PackageInstaller installer = context.getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams params =
                new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(context.getPackageName());
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            // An update of the app that installed itself may go without a question.
            params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
        }
        // An earlier try the user never answered would hold its copy of the APK for good.
        for (PackageInstaller.SessionInfo stale : installer.getMySessions()) {
            installer.abandonSession(stale.getSessionId());
        }
        int id = installer.createSession(params);
        try (PackageInstaller.Session session = installer.openSession(id)) {
            try (InputStream in = new FileInputStream(apk);
                    OutputStream out = session.openWrite("lumtub.apk", 0, apk.length())) {
                byte[] buffer = new byte[64 * 1024];
                int read;
                while ((read = in.read(buffer)) > 0) out.write(buffer, 0, read);
                session.fsync(out);
            }
            // security-lint: allow mutable-intent (PackageInstaller fills in the result; the intent is explicit, to an
            // unexported receiver)
            int flags = PendingIntent.FLAG_UPDATE_CURRENT
                    | (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S ? PendingIntent.FLAG_MUTABLE : 0);
            PendingIntent done = PendingIntent.getBroadcast(context, id, new Intent(context, InstallResult.class),
                    flags);
            session.commit(done.getIntentSender());
        } catch (IOException | RuntimeException e) {
            installer.abandonSession(id);
            throw e;
        }
    }

    /** Whether Android says the connection is metered, as mobile data is (`AppUpdater._metered`). */
    public static boolean metered(Context context) {
        ConnectivityManager manager = (ConnectivityManager) context.getSystemService(Context.CONNECTIVITY_SERVICE);
        return manager != null && manager.isActiveNetworkMetered();
    }

    /** What the installer says: the question to ask the user, or how it went. */
    public static final class InstallResult extends BroadcastReceiver {
        @Override
        @SuppressWarnings("deprecation")
        public void onReceive(Context context, Intent intent) {
            int status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
            if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                Intent ask = Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU
                        ? intent.getParcelableExtra(Intent.EXTRA_INTENT, Intent.class)
                        : intent.getParcelableExtra(Intent.EXTRA_INTENT);
                if (ask != null) context.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            } else if (status == PackageInstaller.STATUS_SUCCESS) {
                Log.i(TAG, "Update installed");
            } else {
                Log.w(TAG, "Update not installed (" + status + "): "
                        + intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
            }
        }
    }
}
