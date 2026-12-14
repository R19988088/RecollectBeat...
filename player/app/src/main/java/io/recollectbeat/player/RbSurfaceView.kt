package io.recollectbeat.player

import android.content.Context
import android.util.Log
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView

/**
 * Hosts the Rust-rendered playfield. Touches are forwarded raw — no gesture detection — so the
 * hardware timestamps reach the simulation untouched.
 */
class RbSurfaceView(context: Context) : SurfaceView(context), SurfaceHolder.Callback {
    private companion object {
        const val TAG = "RecollectBeat"
    }

    /** Set by the play screen: only during play are touches forwarded (and consumed). */
    @Volatile
    var acceptTouch: Boolean = false

    init {
        holder.addCallback(this)
    }

    override fun surfaceCreated(holder: SurfaceHolder) {
        requestPeakRefreshRate(holder)
        RbPlayer.nativeSetSurface(holder.surface)
    }

    override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
        RbPlayer.nativeSetSurfaceSize(width, height)
        // A resize can renegotiate the buffer's refresh-rate hint, so reassert the peak mode.
        requestPeakRefreshRate(holder)
    }

    override fun surfaceDestroyed(holder: SurfaceHolder) {
        RbPlayer.nativeSetSurface(null)
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (!acceptTouch) {
            return false
        }
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN ->
                requestUnbufferedDispatch(event)
        }
        RbPlayer.nativeTouch(event)
        return true
    }

    /**
     * Games otherwise inherit the system's default display mode, which is commonly 60 Hz even
     * when the panel supports more. [Surface.setFrameRate] lets the platform select the closest
     * mode to the panel's peak, so `AChoreographer` can pace rendering at that rate.
     */
    internal fun requestPeakRefreshRate() {
        requestPeakRefreshRate(holder)
    }

    private fun requestPeakRefreshRate(holder: SurfaceHolder) {
        val surface = holder.surface
        if (!surface.isValid) return
        val peak = display?.supportedModes?.maxOfOrNull { it.refreshRate } ?: return
        if (peak <= 0f) return
        try {
            surface.setFrameRate(peak, Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE)
            Log.i(TAG, "requested peak display refresh rate ${peak} Hz")
        } catch (error: RuntimeException) {
            Log.w(TAG, "display refresh-rate request failed", error)
        }
    }
}
