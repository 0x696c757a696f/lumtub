package io.github.lumtub.nsh;

import android.content.Context;
import android.content.pm.PackageManager;
import android.hardware.display.DisplayManager;
import android.media.MediaCodecInfo;
import android.media.MediaCodecList;
import android.os.Build;
import android.view.Display;
import java.util.Arrays;
import java.util.Locale;

/** What this device decodes in hardware and which HDR its screen shows, as the Flutter app asks. Any thread. */
public final class VideoHardware {
    /** Bits of {@link #hdrKinds}. */
    private static final int PQ = 1;

    private static final int HLG = 2;
    private static final int[] HEIGHTS = {4320, 2160, 1440, 1080, 720};

    private VideoHardware() {}

    /** The device and its chip, for the log and the diagnostics page. */
    public static String name() {
        String chip = Build.VERSION.SDK_INT >= 31 ? " " + Build.SOC_MANUFACTURER + " " + Build.SOC_MODEL : "";
        return Build.MANUFACTURER + " " + Build.MODEL + chip + " MediaCodec";
    }

    /** The tallest 16:9 picture a hardware decoder takes for {@code mime}; 0 for none. */
    public static int tallest(String mime) {
        int best = 0;
        for (MediaCodecInfo info : new MediaCodecList(MediaCodecList.REGULAR_CODECS).getCodecInfos()) {
            if (info.isEncoder() || !hardware(info) || !Arrays.asList(info.getSupportedTypes()).contains(mime)) continue;
            MediaCodecInfo.VideoCapabilities video;
            try {
                video = info.getCapabilitiesForType(mime).getVideoCapabilities();
            } catch (IllegalArgumentException refused) {
                continue;
            }
            if (video == null) continue;
            for (int height : HEIGHTS) {
                int width = height * 16 / 9;
                if (video.isSizeSupported(width, height) || video.isSizeSupported(height, width)) {
                    best = Math.max(best, height);
                    break;
                }
            }
        }
        return best;
    }

    private static boolean hardware(MediaCodecInfo info) {
        if (Build.VERSION.SDK_INT >= 29) return info.isHardwareAccelerated();
        String name = info.getName().toLowerCase(Locale.ROOT);
        return !name.startsWith("omx.google.") && !name.startsWith("c2.android.") && !name.contains(".sw.");
    }

    /** The kinds the screen shows as HDR now: {@link #PQ} (HDR10, HDR10+) and {@link #HLG}; 0 in standard range. */
    @SuppressWarnings("deprecation")
    public static int hdrKinds(Context context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return 0;
        if (!context.getResources().getConfiguration().isScreenHdr()) return 0;
        Display display = display(context);
        if (display == null) return 0;
        int[] supported;
        if (Build.VERSION.SDK_INT >= 34) {
            supported = display.getMode().getSupportedHdrTypes();
        } else {
            Display.HdrCapabilities capabilities = display.getHdrCapabilities();
            supported = capabilities == null ? new int[0] : capabilities.getSupportedHdrTypes();
        }
        int kinds = 0;
        for (int type : supported) {
            if (type == Display.HdrCapabilities.HDR_TYPE_HDR10 || type == Display.HdrCapabilities.HDR_TYPE_HDR10_PLUS) {
                kinds |= PQ;
            } else if (type == Display.HdrCapabilities.HDR_TYPE_HLG) {
                kinds |= HLG;
            }
        }
        return kinds;
    }

    /** How much brighter than standard white the screen shows now (Android 14); 0 where the system does not say. */
    public static float hdrRatio(Context context) {
        if (Build.VERSION.SDK_INT < 34) return 0;
        Display display = display(context);
        return display == null || !display.isHdrSdrRatioAvailable() ? 0 : display.getHdrSdrRatio();
    }

    /**
     * The display's width and height in physical pixels, the width in the upper half; 0 where there is none. A TV's
     * menus may be drawn at 1080p on a 4K panel, which still shows 4K video: its largest mode counts.
     */
    public static long displaySize(Context context) {
        Display display = display(context);
        if (display == null) return 0;
        Display.Mode most = display.getMode();
        if (context.getPackageManager().hasSystemFeature(PackageManager.FEATURE_LEANBACK)) {
            for (Display.Mode mode : display.getSupportedModes()) {
                if (mode.getPhysicalHeight() > most.getPhysicalHeight()) most = mode;
            }
        }
        return ((long) most.getPhysicalWidth() << 32) | most.getPhysicalHeight();
    }

    private static Display display(Context context) {
        DisplayManager manager = (DisplayManager) context.getSystemService(Context.DISPLAY_SERVICE);
        return manager == null ? null : manager.getDisplay(Display.DEFAULT_DISPLAY);
    }
}
