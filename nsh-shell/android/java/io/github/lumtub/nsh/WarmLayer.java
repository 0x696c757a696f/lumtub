package io.github.lumtub.nsh;

import android.annotation.TargetApi;
import android.content.Context;
import android.hardware.DisplayLuts;
import android.hardware.LutProperties;
import android.hardware.OverlayProperties;
import android.hardware.display.DisplayManager;
import android.util.Log;
import android.view.Display;
import android.view.Surface;
import android.view.SurfaceControl;
import android.view.SurfaceView;

/**
 * A layer of its own over the picture's surface that carries the warm light as the display hardware's 3D lookup table,
 * so a picture MediaCodec decodes into it stays HDR. Only where the hardware lists such a table: the system's own GPU
 * stand-in gives wrong colours. Android 16 and later.
 */
@TargetApi(36)
final class WarmLayer {
    private static final String TAG = "WarmLayer";
    private static final int WHITE = 0xFFFFFFFF;

    /** What Flutter's multiply does to gamma-encoded colours, on the table's linear light. */
    private static final double GAMMA = 2.2;

    private final SurfaceControl layer;
    private final Surface surface;
    private final int table;

    private WarmLayer(SurfaceControl layer, int table) {
        this.layer = layer;
        this.surface = new Surface(layer);
        this.table = table;
    }

    /** A layer over {@code view}'s surface in the colour {@code argb}; null where the hardware warms none. */
    static WarmLayer over(SurfaceView view, int argb) {
        int table = tableSize(view.getContext());
        SurfaceControl parent = view.getSurfaceControl();
        if (table == 0 || parent == null || !parent.isValid() || view.getWidth() <= 0) return null;
        try {
            SurfaceControl layer = new SurfaceControl.Builder()
                    .setName("Lumtub warm picture")
                    .setParent(parent)
                    .setBufferSize(view.getWidth(), view.getHeight())
                    .build();
            WarmLayer warm = new WarmLayer(layer, table);
            new SurfaceControl.Transaction()
                    .setLayer(layer, 1)
                    .setVisibility(layer, true)
                    .setLuts(layer, warm.luts(argb))
                    .apply();
            return warm;
        } catch (RuntimeException refused) {
            Log.w(TAG, "No layer for the warm light", refused);
            return null;
        }
    }

    Surface surface() {
        return surface;
    }

    void warm(int argb) {
        new SurfaceControl.Transaction().setLuts(layer, luts(argb)).apply();
    }

    /** MediaCodec scales the picture into the layer's new size. */
    void resize(int width, int height) {
        new SurfaceControl.Transaction().setBufferSize(layer, width, height).apply();
    }

    void close() {
        new SurfaceControl.Transaction().reparent(layer, null).apply();
        surface.release();
        layer.release();
    }

    /** The size of the table on red, green and blue the screen's hardware applies itself; 0 where it lists none. */
    static int tableSize(Context context) {
        Display display = context.getSystemService(DisplayManager.class).getDisplay(Display.DEFAULT_DISPLAY);
        OverlayProperties overlay = display == null ? null : display.getOverlaySupport();
        LutProperties[] tables = overlay == null ? null : overlay.getLutProperties();
        if (tables == null) return 0;
        for (LutProperties table : tables) {
            if (table.getDimension() != LutProperties.THREE_DIMENSION || table.getSize() < 2) continue;
            for (int key : table.getSamplingKeys()) {
                if (key == LutProperties.SAMPLING_KEY_RGB) return table.getSize();
            }
        }
        return 0;
    }

    /** Each channel times the colour's, so black stays black; its values one after the other, red changing fastest. */
    private DisplayLuts luts(int argb) {
        DisplayLuts luts = new DisplayLuts();
        if (argb == WHITE) return luts;
        int cells = table * table * table;
        float[] values = new float[cells * 3];
        for (int channel = 0, stride = 1; channel < 3; channel++, stride *= table) {
            double lamp = Math.pow(((argb >> (16 - 8 * channel)) & 0xFF) / 255.0, GAMMA);
            for (int cell = 0; cell < cells; cell++) {
                values[channel * cells + cell] = (float) (lamp * (cell / stride % table) / (table - 1));
            }
        }
        luts.set(new DisplayLuts.Entry(values, LutProperties.THREE_DIMENSION, LutProperties.SAMPLING_KEY_RGB));
        return luts;
    }
}
