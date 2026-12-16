package io.github.lumtub.nsh;

import android.content.Context;
import android.content.pm.PackageManager;
import android.system.ErrnoException;
import android.system.Os;
import android.system.OsConstants;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.RandomAccessFile;
import java.nio.charset.StandardCharsets;
import java.util.Enumeration;
import java.util.HashMap;
import java.util.Map;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/**
 * Python for yt-dlp, as the Flutter app's PythonSetup.kt gets it ready: CPython's own Android build
 * (android/packaging/python.sh, packed by nsh-shell/ci/android-python.sh), where libpython.so is a launcher for
 * libpython3.x.so beside it, run from the app's library folder (the only place Android 10 and later lets an app
 * start a program of its own), and libpython.zip.so is the standard library, unpacked once per app version. The
 * player's Rust starts the process itself (ext/lumtub-native/src/android_python.rs); this only gets the files ready.
 */
public final class PythonSetup {
    private static final String READY = ".lumtub-ready";
    /** The yt-dlp zip app the APK carries, in its assets. */
    private static final String BUNDLED = "lumtub/ytdlp";

    private PythonSetup() {}

    /**
     * The interpreter, its home ({@code usr}), the library folder, the certificate file, the temporary folder and
     * the yt-dlp the APK carries (empty when none), or null when this APK carries no Python. Unpacking the first
     * time takes a few seconds: not on the UI thread.
     */
    public static synchronized String[] prepare(Context context) throws IOException, ErrnoException {
        File libraries = new File(context.getApplicationInfo().nativeLibraryDir);
        File python = new File(libraries, "libpython.so");
        File packed = new File(libraries, "libpython.zip.so");
        if (!python.exists() || !packed.exists()) return null;
        File home = new File(context.getNoBackupFilesDir(), "python");
        String stamp = packed.length() + " " + packed.lastModified();
        File ready = new File(home, READY);
        if (!ready.exists() || !stamp.equals(read(ready))) {
            delete(home);
            File partial = new File(context.getNoBackupFilesDir(), "python.partial");
            delete(partial);
            unzip(packed, partial);
            if (!partial.renameTo(home)) throw new IOException("could not move Python into place");
            write(new File(home, READY), stamp);
        }
        File bundled = copyBundledYtDlp(context);
        File usr = new File(home, "usr");
        return new String[] {
            python.getAbsolutePath(),
            usr.getAbsolutePath(),
            libraries.getAbsolutePath(),
            new File(usr, "etc/tls/cert.pem").getAbsolutePath(),
            context.getCacheDir().getAbsolutePath(),
            bundled == null ? "" : bundled.getAbsolutePath(),
        };
    }

    /** The yt-dlp the APK carries, copied out to install when none is there yet; a newer one comes with updates. */
    private static File copyBundledYtDlp(Context context) throws IOException {
        File out = new File(context.getCacheDir(), "yt-dlp-bundled");
        long installed;
        try {
            installed = context.getPackageManager().getPackageInfo(context.getPackageName(), 0).lastUpdateTime;
        } catch (PackageManager.NameNotFoundException e) {
            installed = Long.MAX_VALUE;
        }
        // A newer app brings a newer yt-dlp.
        if (out.exists() && out.lastModified() >= installed) return out;
        InputStream input;
        try {
            input = context.getAssets().open(BUNDLED);
        } catch (IOException e) {
            return null;
        }
        File partial = new File(context.getCacheDir(), "yt-dlp-bundled.partial");
        try (InputStream in = input;
                OutputStream to = new FileOutputStream(partial)) {
            copy(in, to);
        }
        if (!partial.renameTo(out)) throw new IOException("could not move yt-dlp into place");
        return out;
    }

    private static void unzip(File zip, File into) throws IOException, ErrnoException {
        if (!into.mkdirs() && !into.isDirectory()) throw new IOException("could not make " + into);
        String root = into.getCanonicalPath() + File.separator;
        Map<String, Integer> modes = modes(zip);
        try (ZipFile archive = new ZipFile(zip)) {
            Enumeration<? extends ZipEntry> entries = archive.entries();
            while (entries.hasMoreElements()) {
                ZipEntry entry = entries.nextElement();
                File target = new File(into, entry.getName());
                if (!target.getCanonicalPath().startsWith(root)) {
                    throw new SecurityException(entry.getName() + " points outside the folder");
                }
                Integer mode = modes.get(entry.getName());
                if (entry.isDirectory()) {
                    target.mkdirs();
                    continue;
                }
                File parent = target.getParentFile();
                if (parent != null) parent.mkdirs();
                try (InputStream in = archive.getInputStream(entry)) {
                    if (mode != null && (mode & 0xF000) == 0xA000) {
                        ByteArrayOutputStream link = new ByteArrayOutputStream();
                        copy(in, link);
                        Os.symlink(new String(link.toByteArray(), StandardCharsets.UTF_8), target.getPath());
                    } else {
                        try (OutputStream to = new FileOutputStream(target)) {
                            copy(in, to);
                        }
                    }
                }
            }
        }
    }

    /** The Unix modes of the archive's entries, from its central directory, which java.util.zip hides. */
    private static Map<String, Integer> modes(File zip) throws IOException {
        Map<String, Integer> found = new HashMap<>();
        try (RandomAccessFile file = new RandomAccessFile(zip, "r")) {
            long length = file.length();
            int tail = (int) Math.min(length, 65_557L);
            byte[] buffer = new byte[tail];
            file.seek(length - tail);
            file.readFully(buffer);
            int end = -1;
            for (int i = tail - 22; i >= 0; i--) {
                if (le32(buffer, i) == 0x06054b50) {
                    end = i;
                    break;
                }
            }
            if (end < 0) return found;
            int count = le16(buffer, end + 10);
            long size = le32(buffer, end + 12) & 0xFFFFFFFFL;
            long offset = le32(buffer, end + 16) & 0xFFFFFFFFL;
            byte[] directory = new byte[(int) size];
            file.seek(offset);
            file.readFully(directory);
            int at = 0;
            for (int n = 0; n < count; n++) {
                if (at + 46 > directory.length || le32(directory, at) != 0x02014b50) break;
                int nameLength = le16(directory, at + 28);
                int extraLength = le16(directory, at + 30);
                int commentLength = le16(directory, at + 32);
                int external = le32(directory, at + 38);
                String name = new String(directory, at + 46, nameLength, StandardCharsets.UTF_8);
                found.put(name, (external >>> 16) & 0xFFFF);
                at += 46 + nameLength + extraLength + commentLength;
            }
        }
        return found;
    }

    private static int le16(byte[] b, int at) {
        return (b[at] & 0xFF) | ((b[at + 1] & 0xFF) << 8);
    }

    private static int le32(byte[] b, int at) {
        return le16(b, at) | (le16(b, at + 2) << 16);
    }

    private static void copy(InputStream in, OutputStream out) throws IOException {
        byte[] buffer = new byte[64 * 1024];
        int read;
        while ((read = in.read(buffer)) > 0) out.write(buffer, 0, read);
    }

    private static String read(File file) {
        try (InputStream in = new FileInputStream(file)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            copy(in, out);
            return new String(out.toByteArray(), StandardCharsets.UTF_8);
        } catch (IOException e) {
            return "";
        }
    }

    private static void write(File file, String text) throws IOException {
        try (OutputStream out = new FileOutputStream(file)) {
            out.write(text.getBytes(StandardCharsets.UTF_8));
        }
    }

    /** Deletes {@code file}, and what is in it, without following links out of it. */
    private static void delete(File file) {
        File[] children = file.isDirectory() && !isLink(file) ? file.listFiles() : null;
        if (children != null) {
            for (File child : children) delete(child);
        }
        file.delete();
    }

    private static boolean isLink(File file) {
        try {
            return OsConstants.S_ISLNK(Os.lstat(file.getPath()).st_mode);
        } catch (ErrnoException e) {
            return true;
        }
    }
}
