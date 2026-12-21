#![cfg(feature = "android")]

//! JNI bridge used by the Android app. The Kotlin side owns the SurfaceView
//! and simply forwards touch events + asks Rust to render each frame into an
//! IntArray bitmap buffer. All game logic lives in Rust.

use crate::app::App;
use crate::engine::{GuiEvent, MOUSE_ID};
use jni::objects::{JClass, JIntArray, JString};
use jni::sys::{jfloat, jint};
use jni::JNIEnv;
use std::sync::{Mutex, OnceLock};

static STATE: OnceLock<Mutex<App>> = OnceLock::new();

fn state() -> &'static Mutex<App> {
    STATE.get_or_init(|| Mutex::new(App::new(960, 540, ".")))
}

fn lock_app() -> Option<std::sync::MutexGuard<'static, App>> {
    state().lock().ok()
}

/// nativeInit(width: Int, height: Int, filesDir: String)
#[no_mangle]
pub extern "system" fn Java_com_ioarena_game_RustBridge_nativeInit(
    mut env: JNIEnv,
    _class: JClass,
    width: jint,
    height: jint,
    files_dir: JString,
) {
    let dir: String = env
        .get_string(&files_dir)
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|_| ".".to_string());
    let w = width.max(160) as u32;
    let h = height.max(120) as u32;
    if let Some(mut app) = lock_app() {
        *app = App::new(w, h, &dir);
        app.touch_mode = true;
    }
}

/// nativeResize(width: Int, height: Int)
#[no_mangle]
pub extern "system" fn Java_com_ioarena_game_RustBridge_nativeResize(
    _env: JNIEnv,
    _class: JClass,
    width: jint,
    height: jint,
) {
    if let Some(mut app) = lock_app() {
        app.handle_event(GuiEvent::Resize {
            w: width.max(160) as u32,
            h: height.max(120) as u32,
        });
    }
}

/// nativeFrame(pixels: IntArray, dtMs: Int)
#[no_mangle]
pub extern "system" fn Java_com_ioarena_game_RustBridge_nativeFrame(
    mut env: JNIEnv,
    _class: JClass,
    pixels: JIntArray,
    dt_ms: jint,
) {
    let app = match lock_app() {
        Some(a) => a,
        None => return,
    };
    let mut app = app;
    let dt = (dt_ms.max(0) as f32) / 1000.0;
    app.frame(dt);
    let buf: Vec<jint> = app.fb().px.iter().map(|&p| p as jint).collect();
    let _ = env.set_int_array_region(&pixels, 0, &buf);
}

/// nativeTouch(action: Int, x: Float, y: Float, id: Int)
/// action: 0=down, 1=up, 2=move, 3=cancel
#[no_mangle]
pub extern "system" fn Java_com_ioarena_game_RustBridge_nativeTouch(
    _env: JNIEnv,
    _class: JClass,
    action: jint,
    x: jfloat,
    y: jfloat,
    id: jint,
) {
    let Some(mut app) = lock_app() else { return };
    let pid = (id.max(0) as u32).min(MOUSE_ID - 1);
    let ev = match action {
        0 => GuiEvent::PointerDown { x, y, id: pid },
        1 | 3 => GuiEvent::PointerUp { x, y, id: pid },
        _ => GuiEvent::PointerMove { x, y, id: pid },
    };
    app.handle_event(ev);
}

/// nativeKey(code: Int) -> Int  (1 = BACK key)
/// returns 1 if the app should exit (back pressed on the hub screen)
#[no_mangle]
pub extern "system" fn Java_com_ioarena_game_RustBridge_nativeKey(
    _env: JNIEnv,
    _class: JClass,
    code: jint,
) -> jint {
    let Some(mut app) = lock_app() else { return 0 };
    if code == 1 {
        if app.on_back() {
            1
        } else {
            0
        }
    } else {
        0
    }
}
