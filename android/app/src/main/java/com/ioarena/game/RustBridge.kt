package com.ioarena.game

/**
 * JNI bridge to the Rust game engine (libioarena.so).
 * All gameplay, rendering and UI live in Rust; Kotlin only owns the view,
 * the frame loop and touch forwarding.
 */
object RustBridge {
    init {
        System.loadLibrary("ioarena")
    }

    external fun nativeInit(width: Int, height: Int, filesDir: String)
    external fun nativeResize(width: Int, height: Int)
    external fun nativeFrame(pixels: IntArray, dtMs: Int)
    external fun nativeTouch(action: Int, x: Float, y: Float, id: Int)

    /** returns 1 when BACK should exit the app */
    external fun nativeKey(code: Int): Int
}
