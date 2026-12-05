package com.alexmercerind.media_kit_video;

import android.content.Context;
import android.content.res.Configuration;
import android.hardware.DisplayLuts;
import android.hardware.LutProperties;
import android.hardware.OverlayProperties;
import android.hardware.display.DisplayManager;
import android.os.Build;
import android.util.Log;
import android.view.Display;
import android.view.Surface;
import android.view.SurfaceControl;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.CopyOnWriteArraySet;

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
 *
 * The warm light (护眼暖色): Flutter multiplies its own drawing, which this
 * surface is not part of. On Android 16 and later, where the display
 * hardware applies a 3D lookup table to a layer, the picture goes to a
 * layer of its own under the view's, and the warm colour is that layer's
 * lookup table: HDR stays HDR. Only where the hardware lists such a table:
 * the system's own GPU fallback for lookup tables gives wrong colours.
 */
public class DirectSurfaceView implements PlatformView, SurfaceHolder.Callback {
    public static final String VIEW_TYPE = "com.alexmercerind/media_kit_video/direct_surface";
    private static final String TAG = "DirectSurfaceView";

    private final SurfaceView view;
    private final MethodChannel channel;
    private final long handle;
    private final int viewId;
    private long wid = 0;
    private int width = 0;
    private int height = 0;

    /** The layer the picture goes to while it carries the warm light. */
    @Nullable
    private SurfaceControl warmLayer;
    @Nullable
    private Surface warmSurface;

    /** The warm light's colour (0xAARRGGBB, white for none), for every view. */
    private static volatile int warmth = 0xFFFFFFFF;
    private static final Set<DirectSurfaceView> alive = new CopyOnWriteArraySet<>();
    /** The size of the 3D lookup table the display hardware takes; 0: none, -1: not asked yet. */
    private static int lutSize = -1;

    DirectSurfaceView(Context context, MethodChannel channel, long handle, int viewId) {
        this.channel = channel;
        this.handle = handle;
        this.viewId = viewId;
        view = new SurfaceView(context);
        view.getHolder().addCallback(this);
        alive.add(this);
    }

    @Override
    public View getView() {
        return view;
    }

    @Override
    public void dispose() {
        alive.remove(this);
        view.getHolder().removeCallback(this);
        lost();
    }

    @Override
    public void surfaceCreated(@NonNull SurfaceHolder holder) {
    }

    @Override
    public void surfaceChanged(@NonNull SurfaceHolder holder, int format, int width, int height) {
        this.width = width;
        this.height = height;
        // A size change keeps the surface: MediaCodec scales into it.
        if (wid != 0) {
            if (warmLayer != null) {
                try {
                    new SurfaceControl.Transaction().setBufferSize(warmLayer, width, height).apply();
                } catch (Throwable e) {
                    Log.e(TAG, "warm layer size", e);
                }
            }
            return;
        }
        if (warmth != 0xFFFFFFFF && makeWarmLayer()) return;
        wid = VideoOutput.newGlobalObjectRef(holder.getSurface());
        if (wid == 0) return;
        report(wid, width, height);
    }

    @Override
    public void surfaceDestroyed(@NonNull SurfaceHolder holder) {
        lost();
    }

    private void lost() {
        if (wid != 0) {
            final long gone = wid;
            wid = 0;
            report(0, 0, 0);
            // mpv lets go of it once Dart has moved the output away.
            VideoOutput.releaseLater(gone);
        }
        dropWarmLayer();
    }

    /**
     * The picture goes to a layer of its own under the view's surface,
     * with the warm light as its lookup table, and Dart moves the output
     * there. False where the display hardware takes no 3D lookup table.
     */
    private boolean makeWarmLayer() {
        if (warmLayer != null) return true;
        if (Build.VERSION.SDK_INT < 36 || width <= 0 || height <= 0) return false;
        if (lutSize(view.getContext()) <= 0) return false;
        final SurfaceControl parent = view.getSurfaceControl();
        if (parent == null || !parent.isValid()) return false;
        try {
            final SurfaceControl layer = new SurfaceControl.Builder()
                    .setName("Lumtub direct video")
                    .setParent(parent)
                    .setBufferSize(width, height)
                    .build();
            final Surface surface = new Surface(layer);
            final long reference = VideoOutput.newGlobalObjectRef(surface);
            if (reference == 0) {
                surface.release();
                layer.release();
                return false;
            }
            new SurfaceControl.Transaction()
                    .setLayer(layer, 1)
                    .setVisibility(layer, true)
                    .setLuts(layer, warmLuts(warmth))
                    .apply();
            warmLayer = layer;
            warmSurface = surface;
            final long previous = wid;
            wid = reference;
            report(wid, width, height);
            if (previous != 0) VideoOutput.releaseLater(previous);
            return true;
        } catch (Throwable e) {
            Log.e(TAG, "warm layer", e);
            return false;
        }
    }

    private void dropWarmLayer() {
        if (warmLayer == null) return;
        try {
            new SurfaceControl.Transaction().reparent(warmLayer, null).apply();
            if (warmSurface != null) warmSurface.release();
            warmLayer.release();
        } catch (Throwable e) {
            Log.e(TAG, "warm layer release", e);
        }
        warmLayer = null;
        warmSurface = null;
    }

    private void applyWarmth() {
        if (wid == 0) return;
        if (warmLayer == null) {
            if (warmth != 0xFFFFFFFF) makeWarmLayer();
            return;
        }
        // Back to white keeps the layer: moving the output costs a decoder
        // restart.
        try {
            new SurfaceControl.Transaction().setLuts(warmLayer, warmLuts(warmth)).apply();
        } catch (Throwable e) {
            Log.e(TAG, "warm light", e);
        }
    }

    /**
     * Sets the warm light's colour (0xAARRGGBB, white for none) on every
     * direct surface, now and later. True where the surfaces carry it
     * (Android 16 and later with the hardware's 3D lookup tables); Flutter
     * draws it where they do not.
     */
    static boolean setWarmth(Context context, int argb) {
        warmth = argb;
        if (!warmthSupported(context)) return false;
        for (final DirectSurfaceView view : alive) view.view.post(view::applyWarmth);
        return true;
    }

    static boolean warmthSupported(Context context) {
        return Build.VERSION.SDK_INT >= 36 && lutSize(context) > 0;
    }

    /**
     * The size of a 3D lookup table on red, green and blue the default
     * display's hardware composer applies itself; 0 where it lists none.
     */
    private static synchronized int lutSize(Context context) {
        if (lutSize >= 0) return lutSize;
        lutSize = 0;
        if (Build.VERSION.SDK_INT < 36) return lutSize;
        try {
            final DisplayManager manager = (DisplayManager) context.getSystemService(Context.DISPLAY_SERVICE);
            final Display display = manager == null ? null : manager.getDisplay(Display.DEFAULT_DISPLAY);
            final OverlayProperties overlay = display == null ? null : display.getOverlaySupport();
            final LutProperties[] luts = overlay == null ? null : overlay.getLutProperties();
            if (luts == null) return lutSize;
            for (final LutProperties lut : luts) {
                if (lut.getDimension() != LutProperties.THREE_DIMENSION || lut.getSize() < 2) continue;
                for (final int key : lut.getSamplingKeys()) {
                    if (key == LutProperties.SAMPLING_KEY_RGB) {
                        lutSize = lut.getSize();
                        return lutSize;
                    }
                }
            }
        } catch (Throwable e) {
            Log.e(TAG, "lookup tables", e);
        }
        return lutSize;
    }

    /**
     * A 3D lookup table on linear light that multiplies each channel by
     * the warm colour's: what Flutter's multiply does to gamma-encoded
     * colours, so black stays black. Each channel's values come one after
     * the other, red changing fastest.
     */
    private static DisplayLuts warmLuts(int argb) {
        final DisplayLuts luts = new DisplayLuts();
        if (argb == 0xFFFFFFFF) return luts;
        final int size = lutSize;
        final double red = Math.pow(((argb >> 16) & 0xFF) / 255.0, 2.2);
        final double green = Math.pow(((argb >> 8) & 0xFF) / 255.0, 2.2);
        final double blue = Math.pow((argb & 0xFF) / 255.0, 2.2);
        final int cells = size * size * size;
        final float[] buffer = new float[cells * 3];
        for (int b = 0; b < size; b++) {
            for (int g = 0; g < size; g++) {
                for (int r = 0; r < size; r++) {
                    final int i = r + g * size + b * size * size;
                    buffer[i] = (float) (red * r / (size - 1));
                    buffer[cells + i] = (float) (green * g / (size - 1));
                    buffer[cells * 2 + i] = (float) (blue * b / (size - 1));
                }
            }
        }
        luts.set(new DisplayLuts.Entry(buffer, LutProperties.THREE_DIMENSION, LutProperties.SAMPLING_KEY_RGB));
        return luts;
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
