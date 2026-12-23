package io.github.lumtub.nsh;

import android.annotation.SuppressLint;
import android.content.Context;
import android.view.SurfaceView;
import android.widget.FrameLayout;

/**
 * The player's box with the surface the picture goes to. mpv draws its own borders, so its surface fills the box;
 * MediaCodec stretches the picture over the whole surface, which is then as wide and high as the picture.
 */
@SuppressLint("ViewConstructor")
public final class PictureBox extends FrameLayout {
    private final SurfaceView surface;
    private double aspect;
    private boolean covers;

    public PictureBox(Context context) {
        super(context);
        surface = new SurfaceView(context);
        addView(surface);
    }

    public SurfaceView surface() {
        return surface;
    }

    /** Gives the surface {@code ratio} (width over height, 0: the box's own), inside the box or covering it. */
    public void shape(double ratio, boolean cover) {
        post(() -> {
            if (ratio == aspect && cover == covers) return;
            aspect = ratio;
            covers = cover;
            place();
        });
    }

    @Override
    protected void onLayout(boolean changed, int left, int top, int right, int bottom) {
        place();
    }

    private void place() {
        int width = getWidth();
        int height = getHeight();
        if (aspect > 0) {
            if ((width < height * aspect) != covers) {
                height = (int) Math.round(width / aspect);
            } else {
                width = (int) Math.round(height * aspect);
            }
        }
        surface.measure(
                MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY));
        int left = (getWidth() - width) / 2;
        int top = (getHeight() - height) / 2;
        surface.layout(left, top, left + width, top + height);
    }
}
