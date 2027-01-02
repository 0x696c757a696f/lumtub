package io.github.lumtub.nsh;

import android.content.Context;
import android.net.Uri;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Writes an export into the document the person made with ACTION_CREATE_DOCUMENT, as the Flutter app's MainActivity
 * does. Called by ext/lumtub-native/src/android_phone.rs off the UI thread.
 */
public final class SaveDocument {
    private SaveDocument() {}

    /** Copies the file at [from] to [to]; false when it cannot be written. */
    public static boolean write(Context context, Uri to, String from) {
        try (InputStream in = new FileInputStream(from);
                OutputStream out = context.getContentResolver().openOutputStream(to, "wt")) {
            if (out == null) return false;
            byte[] buffer = new byte[1 << 16];
            for (int read = in.read(buffer); read >= 0; read = in.read(buffer)) out.write(buffer, 0, read);
            return true;
        } catch (IOException | RuntimeException e) {
            return false;
        }
    }
}
