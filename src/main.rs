//! Desktop frontend (minifb window) + headless screenshot mode used by CI
//! to exercise every screen/game render path:
//!   ioarena --screenshot <dir>

use ioarena::app::App;
use ioarena::engine::{FrameBuffer, GuiEvent, KeyCode, MOUSE_ID};
use ioarena::GameKind;
use std::time::Instant;

#[cfg(feature = "desktop")]
fn map_key(k: minifb::Key) -> Option<KeyCode> {
    use minifb::Key::*;
    Some(match k {
        Escape => KeyCode::Escape,
        Space => KeyCode::Space,
        Enter => KeyCode::Enter,
        Backspace => KeyCode::Backspace,
        Left => KeyCode::Left,
        Right => KeyCode::Right,
        Up => KeyCode::Up,
        Down => KeyCode::Down,
        A => KeyCode::Char('A'),
        B => KeyCode::Char('B'),
        C => KeyCode::Char('C'),
        D => KeyCode::Char('D'),
        E => KeyCode::Char('E'),
        F => KeyCode::Char('F'),
        G => KeyCode::Char('G'),
        H => KeyCode::Char('H'),
        I => KeyCode::Char('I'),
        J => KeyCode::Char('J'),
        K => KeyCode::Char('K'),
        L => KeyCode::Char('L'),
        M => KeyCode::Char('M'),
        N => KeyCode::Char('N'),
        O => KeyCode::Char('O'),
        P => KeyCode::Char('P'),
        Q => KeyCode::Char('Q'),
        R => KeyCode::Char('R'),
        S => KeyCode::Char('S'),
        T => KeyCode::Char('T'),
        U => KeyCode::Char('U'),
        V => KeyCode::Char('V'),
        W => KeyCode::Char('W'),
        X => KeyCode::Char('X'),
        Y => KeyCode::Char('Y'),
        Z => KeyCode::Char('Z'),
        Key0 => KeyCode::Char('0'),
        Key1 => KeyCode::Char('1'),
        Key2 => KeyCode::Char('2'),
        Key3 => KeyCode::Char('3'),
        Key4 => KeyCode::Char('4'),
        Key5 => KeyCode::Char('5'),
        Key6 => KeyCode::Char('6'),
        Key7 => KeyCode::Char('7'),
        Key8 => KeyCode::Char('8'),
        Key9 => KeyCode::Char('9'),
        Minus => KeyCode::Char('-'),
        Period => KeyCode::Char('.'),
        _ => return None,
    })
}

#[cfg(feature = "desktop")]
fn char_of(k: minifb::Key) -> Option<char> {
    use minifb::Key::*;
    Some(match k {
        A => 'A',
        B => 'B',
        C => 'C',
        D => 'D',
        E => 'E',
        F => 'F',
        G => 'G',
        H => 'H',
        I => 'I',
        J => 'J',
        K => 'K',
        L => 'L',
        M => 'M',
        N => 'N',
        O => 'O',
        P => 'P',
        Q => 'Q',
        R => 'R',
        S => 'S',
        T => 'T',
        U => 'U',
        V => 'V',
        W => 'W',
        X => 'X',
        Y => 'Y',
        Z => 'Z',
        Key0 => '0',
        Key1 => '1',
        Key2 => '2',
        Key3 => '3',
        Key4 => '4',
        Key5 => '5',
        Key6 => '6',
        Key7 => '7',
        Key8 => '8',
        Key9 => '9',
        Minus => '-',
        _ => return None,
    })
}

#[cfg(feature = "desktop")]
fn run_desktop() {
    use minifb::{Key, MouseButton, MouseMode, Window, WindowOptions};
    let (w, h) = (960usize, 540usize);
    let mut window = Window::new(
        "IO Arena v0.1.0 - Offline .io Collection",
        w,
        h,
        WindowOptions::default(),
    )
    .expect("failed to open window");
    window.set_target_fps(60);
    let mut app = App::new(w as u32, h as u32, ".");
    let mut prev_keys: Vec<Key> = Vec::new();
    let mut prev_mouse = false;
    let mut last = Instant::now();

    while window.is_open() {
        let dt = last.elapsed().as_secs_f32().min(0.05);
        last = Instant::now();

        // keyboard
        let keys_cur = window.get_keys();
        let mut quit = false;
        for &k in keys_cur.iter() {
            if !prev_keys.contains(&k) {
                if k == Key::Escape && app.is_hub() {
                    quit = true;
                }
                if let Some(code) = map_key(k) {
                    app.handle_event(GuiEvent::KeyDown(code));
                }
                if let Some(c) = char_of(k) {
                    app.handle_event(GuiEvent::Char(c));
                }
            }
        }
        for &k in prev_keys.iter() {
            if !keys_cur.contains(&k) {
                if let Some(code) = map_key(k) {
                    app.handle_event(GuiEvent::KeyUp(code));
                }
            }
        }
        prev_keys = keys_cur;
        if quit {
            break;
        }

        // mouse
        if let Some((x, y)) = window.get_mouse_pos(MouseMode::Clamp) {
            app.handle_event(GuiEvent::PointerMove { x, y, id: MOUSE_ID });
        }
        let down = window.get_mouse_down(MouseButton::Left);
        if down && !prev_mouse {
            if let Some((x, y)) = window.get_mouse_pos(MouseMode::Clamp) {
                app.handle_event(GuiEvent::PointerDown { x, y, id: MOUSE_ID });
            }
        }
        if !down && prev_mouse {
            if let Some((x, y)) = window.get_mouse_pos(MouseMode::Clamp) {
                app.handle_event(GuiEvent::PointerUp { x, y, id: MOUSE_ID });
            }
        }
        prev_mouse = down;

        app.frame(dt);
        if window.update_with_buffer(&app.fb().px, w, h).is_err() {
            break;
        }
    }
}

// ---------------- screenshot mode ----------------

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    crc ^ 0xFFFF_FFFF
}

fn adler32(data: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &x in data {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn write_png(path: &str, fb: &FrameBuffer) {
    let mut raw: Vec<u8> = Vec::with_capacity((fb.w * 4 + 1) * fb.h);
    for y in 0..fb.h {
        raw.push(0);
        for x in 0..fb.w {
            let p = fb.px[y * fb.w + x];
            raw.push(((p >> 16) & 0xFF) as u8);
            raw.push(((p >> 8) & 0xFF) as u8);
            raw.push((p & 0xFF) as u8);
            raw.push(255);
        }
    }
    // zlib with stored (uncompressed) blocks
    let mut zlib: Vec<u8> = vec![0x78, 0x01];
    let mut i = 0;
    while i < raw.len() {
        let end = (i + 65535).min(raw.len());
        let chunk = &raw[i..end];
        let last = if end >= raw.len() { 1u8 } else { 0u8 };
        zlib.push(last);
        zlib.extend_from_slice(&(chunk.len() as u16).to_le_bytes());
        zlib.extend_from_slice(&(!(chunk.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(chunk);
        i = end;
    }
    if raw.is_empty() {
        zlib.push(1);
        zlib.extend_from_slice(&0u16.to_le_bytes());
        zlib.extend_from_slice(&(!0u16).to_le_bytes());
    }
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut crc_data = Vec::with_capacity(4 + data.len());
        crc_data.extend_from_slice(name);
        crc_data.extend_from_slice(data);
        out.extend_from_slice(name);
        out.extend_from_slice(data);
        out.extend_from_slice(&crc32(&crc_data).to_be_bytes());
    }
    let mut png: Vec<u8> = vec![137, 80, 78, 71, 13, 10, 26, 10];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(fb.w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(fb.h as u32).to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // RGBA
    ihdr.extend_from_slice(&[0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    std::fs::write(path, png).expect("write png");
}

struct Sim {
    held: Vec<KeyCode>,
    mouse_down: bool,
}

impl Sim {
    fn set_keys(&mut self, app: &mut App, want: &[KeyCode]) {
        for &k in self.held.iter() {
            if !want.contains(&k) {
                app.handle_event(GuiEvent::KeyUp(k));
            }
        }
        for &k in want.iter() {
            if !self.held.contains(&k) {
                app.handle_event(GuiEvent::KeyDown(k));
                if let KeyCode::Char(c) = k {
                    app.handle_event(GuiEvent::Char(c));
                }
            }
        }
        self.held = want.to_vec();
    }
    fn set_mouse(&mut self, app: &mut App, x: f32, y: f32, down: bool) {
        app.handle_event(GuiEvent::PointerMove { x, y, id: MOUSE_ID });
        if down && !self.mouse_down {
            app.handle_event(GuiEvent::PointerDown { x, y, id: MOUSE_ID });
        }
        if !down && self.mouse_down {
            app.handle_event(GuiEvent::PointerUp { x, y, id: MOUSE_ID });
        }
        self.mouse_down = down;
    }
}

fn screenshot_mode(dir: &str) {
    std::fs::create_dir_all(dir).expect("create screenshot dir");
    let mut app = App::new(960, 540, ".");
    let mut sim = Sim { held: Vec::new(), mouse_down: false };
    // hub frames
    for _ in 0..40 {
        app.frame(1.0 / 60.0);
    }
    write_png(&format!("{}/hub.png", dir), app.fb());

    for kind in GameKind::all() {
        app.debug_start(kind);
        let name = match kind {
            GameKind::Snake => "snake",
            GameKind::Agar => "agar",
            GameKind::Paper => "paper",
            GameKind::Shooter => "shooter",
        };
        for step in 0..620 {
            let t = step as f32 / 60.0;
            let mx = 480.0 + (t * 0.7).cos() * 260.0;
            let my = 270.0 + (t * 0.9).sin() * 150.0;
            match kind {
                GameKind::Snake => {
                    sim.set_mouse(&mut app, mx, my, step % 240 > 120);
                    sim.set_keys(&mut app, &[]);
                }
                GameKind::Agar => {
                    sim.set_mouse(&mut app, mx, my, false);
                    sim.set_keys(&mut app, &[]);
                }
                GameKind::Paper => {
                    let keys: &[KeyCode] = if step < 120 {
                        &[KeyCode::Char('D')]
                    } else if step < 200 {
                        &[KeyCode::Char('W')]
                    } else if step < 380 {
                        &[KeyCode::Char('A')]
                    } else {
                        &[KeyCode::Char('S')]
                    };
                    sim.set_keys(&mut app, keys);
                    sim.set_mouse(&mut app, mx, my, false);
                }
                GameKind::Shooter => {
                    sim.set_mouse(&mut app, mx, my, true);
                    if step > 80 && step < 320 {
                        sim.set_keys(&mut app, &[KeyCode::Char('D')]);
                    } else {
                        sim.set_keys(&mut app, &[]);
                    }
                }
            }
            app.frame(1.0 / 60.0);
            if step == 420 {
                write_png(&format!("{}/{}.png", dir, name), app.fb());
            }
        }
        write_png(&format!("{}/{}_late.png", dir, name), app.fb());
        // pause overlay shot (any game)
        app.handle_event(GuiEvent::KeyDown(KeyCode::Escape));
        for _ in 0..5 {
            app.frame(1.0 / 60.0);
        }
        app.handle_event(GuiEvent::KeyUp(KeyCode::Escape));
        write_png(&format!("{}/{}_pause.png", dir, name), app.fb());
    }
    println!("screenshots written to {}", dir);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--screenshot") {
        let dir = args.get(pos + 1).cloned().unwrap_or_else(|| "shots".to_string());
        screenshot_mode(&dir);
        return;
    }
    #[cfg(feature = "desktop")]
    run_desktop();
    #[cfg(not(feature = "desktop"))]
    eprintln!("desktop feature disabled; rebuild with --features desktop");
}
