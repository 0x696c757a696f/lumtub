package io.github.lumtub.nsh;

import android.Manifest;
import android.content.Context;
import android.content.pm.PackageManager;
import android.media.MediaScannerConnection;
import android.os.Build;
import android.os.Environment;
import java.io.File;

/**
 * Download/Lumtub, where downloads are seen by the gallery and file managers, as the Flutter app's MainActivity does.
 * Started by ext/lumtub-native/src/android_phone.rs.
 */
public final class SharedDownloads {
    private SharedDownloads() {}

    /** Whether storage access has to be asked for first: before Android 11 only. */
    public static boolean needsAccess(Context context) {
        return Build.VERSION.SDK_INT >= Build.VERSION_CODES.M && Build.VERSION.SDK_INT < Build.VERSION_CODES.R
                && context.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE)
                        != PackageManager.PERMISSION_GRANTED;
    }

    /** The folder's path, made when missing; null while the app may not write there. */
    @SuppressWarnings("deprecation")
    public static String folder() {
        // Android 10 without legacy storage, which NSH's manifest cannot ask for, takes no files by path.
        if (Build.VERSION.SDK_INT == Build.VERSION_CODES.Q && !Environment.isExternalStorageLegacy()) return null;
        File folder = new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "Lumtub");
        return folder.isDirectory() || folder.mkdirs() ? folder.getAbsolutePath() : null;
    }

    /** Tells the media library about the file at [path]. */
    public static void scan(Context context, String path) {
        MediaScannerConnection.scanFile(context.getApplicationContext(), new String[] {path}, null, null);
    }
}
