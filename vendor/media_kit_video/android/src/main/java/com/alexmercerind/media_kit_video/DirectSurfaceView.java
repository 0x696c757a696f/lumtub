package com.alexmercerind.media_kit_video;

import android.content.Context;
import android.content.res.Configuration;
import android.hardware.display.DisplayManager;
import android.os.Build;
import android.util.Log;
import android.view.Display;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

import io.flutter.plugin.common.MethodChannel;
import io.flutter.plugin.common.StandardMessageCodec;
import io.flutter.plugin.platform.PlatformView;
import io.flutter.plugin.platform.PlatformViewFactory;

/**
 * Lumtub: a SurfaceView that MediaCodec decodes the picture straight into
 * (mpv's mediacodec_embed output). Android composites the surface itself,
 * usually as a hardware overlay with no GPU pass, and as HDR on an HDR
 * screen; a Flutter texture is always standard range.
 * Each surface made or lost is reported as `VideoOutput.DirectSurface` with
 * the player's handle, the view's id and the surface's reference (0 when
 * it is gone).
 */
public class DirectSurfaceView implements PlatformView, SurfaceHolder.Callback {
    public static final String VIEW_TYPE = "com.alexmercerind/media_kit_video/direct_surface";
    private static final String TAG = "DirectSurfaceView";

    private final SurfaceView view;
    private final MethodChannel channel;
    private final long handle;
    private final int viewId;
    private long wid = 0;

    DirectSurfaceView(Context context, MethodChannel channel, long handle, int viewId) {
        this.channel = channel;
        this.handle = handle;
        this.viewId = viewId;
        view = new SurfaceView(context);
        view.getHolder().addCallback(this);
    }

    @Override
    public View getView() {
        return view;
    }

    @Override
    public void dispose() {
        view.getHolder().removeCallback(this);
        lost();
    }

    @Override
    public void surfaceCreated(@NonNull SurfaceHolder holder) {
    }

    @Override
    public void surfaceChanged(@NonNull SurfaceHolder holder, int format, int width, int height) {
        // A size change keeps the surface: MediaCodec scales into it.
        if (wid != 0) return;
        wid = VideoOutput.newGlobalObjectRef(holder.getSurface());
        if (wid == 0) return;
        report(wid, width, height);
    }

    @Override
    public void surfaceDestroyed(@NonNull SurfaceHolder holder) {
        lost();
    }

    private void lost() {
        if (wid == 0) return;
        final long gone = wid;
        wid = 0;
        report(0, 0, 0);
        // mpv lets go of it once Dart has moved the output away.
        VideoOutput.releaseLater(gone);
    }

    private void report(long reference, int width, int height) {
        final Map<String, Object> arguments = new HashMap<>();
        arguments.put("handle", handle);
        arguments.put("view", viewId);
        arguments.put("wid", reference);
        arguments.put("width", width);
        arguments.put("height", height);
        channel.invokeMethod("VideoOutput.DirectSurface", arguments);
    }

    /**
     * The HDR kinds the default display shows as HDR now: "pq" (HDR10,
     * HDR10+) and "hlg". Empty on a standard range screen, and where the
     * system says the screen is not in HDR.
     */
    static List<String> displayHdrTypes(Context context) {
        final List<String> types = new ArrayList<>();
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.N) return types;
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                final Configuration configuration = context.getResources().getConfiguration();
                if (!configuration.isScreenHdr()) return types;
            }
            final DisplayManager manager = (DisplayManager) context.getSystemService(Context.DISPLAY_SERVICE);
            final Display display = manager == null ? null : manager.getDisplay(Display.DEFAULT_DISPLAY);
            if (display == null) return types;
            final int[] supported;
            if (Build.VERSION.SDK_INT >= 34) {
                supported = display.getMode().getSupportedHdrTypes();
            } else {
                final Display.HdrCapabilities capabilities = display.getHdrCapabilities();
                supported = capabilities == null ? new int[0] : capabilities.getSupportedHdrTypes();
            }
            for (final int type : supported) {
                final String name;
                if (type == Display.HdrCapabilities.HDR_TYPE_HDR10
                        || type == Display.HdrCapabilities.HDR_TYPE_HDR10_PLUS) {
                    name = "pq";
                } else if (type == Display.HdrCapabilities.HDR_TYPE_HLG) {
                    name = "hlg";
                } else {
                    continue;
                }
                if (!types.contains(name)) types.add(name);
            }
        } catch (Throwable e) {
            Log.e(TAG, "displayHdrTypes", e);
        }
        return types;
    }

    /**
     * How much brighter than standard white the default display shows now
     * (Android 14 and later): above 1 while HDR content is on screen. -1
     * where the system does not say.
     */
    static double displayHdrSdrRatio(Context context) {
        if (Build.VERSION.SDK_INT < 34) return -1;
        try {
            final DisplayManager manager = (DisplayManager) context.getSystemService(Context.DISPLAY_SERVICE);
            final Display display = manager == null ? null : manager.getDisplay(Display.DEFAULT_DISPLAY);
            if (display == null || !display.isHdrSdrRatioAvailable()) return -1;
            return display.getHdrSdrRatio();
        } catch (Throwable e) {
            Log.e(TAG, "displayHdrSdrRatio", e);
            return -1;
        }
    }

    static class Factory extends PlatformViewFactory {
        private final MethodChannel channel;

        Factory(MethodChannel channel) {
            super(StandardMessageCodec.INSTANCE);
            this.channel = channel;
        }

        @NonNull
        @Override
        public PlatformView create(Context context, int viewId, @Nullable Object args) {
            long handle = 0;
            if (args instanceof Map) {
                final Object value = ((Map<?, ?>) args).get("handle");
                if (value instanceof Number) handle = ((Number) value).longValue();
            }
            return new DirectSurfaceView(context, channel, handle, viewId);
        }
    }
}
