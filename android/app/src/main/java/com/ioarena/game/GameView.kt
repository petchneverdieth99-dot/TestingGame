package com.ioarena.game

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Rect
import android.view.Choreographer
import android.view.MotionEvent
import android.view.View
import kotlin.math.max
import kotlin.math.min

/**
 * Full-screen view that asks the Rust engine to render into an IntArray
 * framebuffer each vsync and blits it to the screen. The Rust buffer is
 * capped at 1280px on the long side for smooth software rendering;
 * touch coordinates are scaled into buffer space.
 */
class GameView(context: Context) : View(context) {

    private var bufferW = 960
    private var bufferH = 540
    private var pixels: IntArray = IntArray(bufferW * bufferH)
    private var bitmap: Bitmap? = null
    private var initialized = false
    private var lastFrameTime = 0L
    private var running = false

    private val paint = Paint().apply { isFilterBitmap = false }
    private val srcRect = Rect()
    private val dstRect = Rect()

    private val frameCallback = object : Choreographer.FrameCallback {
        override fun doFrame(frameTimeNanos: Long) {
            if (!running) return
            val nowMs = frameTimeNanos / 1_000_000L
            val dtMs = if (lastFrameTime == 0L) 16L else (nowMs - lastFrameTime).coerceIn(0L, 50L)
            lastFrameTime = nowMs
            if (initialized) {
                RustBridge.nativeFrame(pixels, dtMs.toInt())
                bitmap?.setPixels(pixels, 0, bufferW, 0, 0, bufferW, bufferH)
            }
            invalidate()
            Choreographer.getInstance().postFrameCallback(this)
        }
    }

    private fun computeBufferSize(viewW: Int, viewH: Int): Pair<Int, Int> {
        if (viewW <= 0 || viewH <= 0) return Pair(960, 540)
        val maxDim = 1280f
        val scale = min(1f, maxDim / max(viewW, viewH).toFloat())
        val bw = max(320, (viewW * scale).toInt())
        val bh = max(240, (viewH * scale).toInt())
        return Pair(bw, bh)
    }

    private fun allocateBuffer(bw: Int, bh: Int) {
        bufferW = bw
        bufferH = bh
        pixels = IntArray(bw * bh)
        bitmap = Bitmap.createBitmap(bw, bh, Bitmap.Config.ARGB_8888)
    }

    fun start() {
        if (running) return
        running = true
        lastFrameTime = 0L
        Choreographer.getInstance().postFrameCallback(frameCallback)
    }

    fun stop() {
        running = false
        Choreographer.getInstance().removeFrameCallback(frameCallback)
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        if (w <= 0 || h <= 0) return
        val (bw, bh) = computeBufferSize(w, h)
        if (!initialized) {
            allocateBuffer(bw, bh)
            RustBridge.nativeInit(bw, bh, context.filesDir.absolutePath)
            initialized = true
        } else if (bw != bufferW || bh != bufferH) {
            allocateBuffer(bw, bh)
            RustBridge.nativeResize(bw, bh)
        }
        start()
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val bmp = bitmap ?: return
        srcRect.set(0, 0, bufferW, bufferH)
        dstRect.set(0, 0, width, height)
        canvas.drawBitmap(bmp, srcRect, dstRect, paint)
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (!initialized || width == 0 || height == 0) return true
        val scaleX = bufferW.toFloat() / width.toFloat()
        val scaleY = bufferH.toFloat() / height.toFloat()
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                RustBridge.nativeTouch(0, event.x * scaleX, event.y * scaleY, event.getPointerId(event.actionIndex))
            }
            MotionEvent.ACTION_POINTER_DOWN -> {
                val i = event.actionIndex
                RustBridge.nativeTouch(0, event.getX(i) * scaleX, event.getY(i) * scaleY, event.getPointerId(i))
            }
            MotionEvent.ACTION_MOVE -> {
                for (i in 0 until event.pointerCount) {
                    RustBridge.nativeTouch(2, event.getX(i) * scaleX, event.getY(i) * scaleY, event.getPointerId(i))
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val i = event.actionIndex
                RustBridge.nativeTouch(1, event.getX(i) * scaleX, event.getY(i) * scaleY, event.getPointerId(i))
            }
            MotionEvent.ACTION_CANCEL -> {
                for (i in 0 until event.pointerCount) {
                    RustBridge.nativeTouch(3, event.getX(i) * scaleX, event.getY(i) * scaleY, event.getPointerId(i))
                }
            }
        }
        return true
    }
}
