//! Shared helpers for all four games: camera, particles, floating texts,
//! leaderboard panel, directional sprite selection, touch controls.

pub mod agar;
pub mod hub;
pub mod paper;
pub mod shooter;
pub mod snake;

use crate::engine::*;
use crate::sprites_data::{Sprite, BOT_DOWN, BOT_SIDE, BOT_UP, HERO_DOWN, HERO_SIDE, HERO_UP};
use crate::{GameCtx, BOT_NAMES};

// ---------- math helpers ----------

pub fn angle_diff(a: f32, b: f32) -> f32 {
    let mut d = b - a;
    while d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    }
    while d < -std::f32::consts::PI {
        d += std::f32::consts::TAU;
    }
    d
}

pub fn turn_toward(cur: f32, target: f32, max_step: f32) -> f32 {
    let d = angle_diff(cur, target);
    if d > max_step {
        cur + max_step
    } else if d < -max_step {
        cur - max_step
    } else {
        target
    }
}

pub fn dist(x0: f32, y0: f32, x1: f32, y1: f32) -> f32 {
    let dx = x1 - x0;
    let dy = y1 - y0;
    (dx * dx + dy * dy).sqrt()
}

pub fn pick_bot_name(rng: &mut Rng) -> String {
    BOT_NAMES[rng.int(BOT_NAMES.len())].to_string()
}

// ---------- camera ----------

#[derive(Clone, Copy)]
pub struct Camera {
    pub x: f32,
    pub y: f32,
    pub zoom: f32,
}

impl Camera {
    pub fn new(x: f32, y: f32, zoom: f32) -> Camera {
        Camera { x, y, zoom }
    }
    pub fn follow(&mut self, tx: f32, ty: f32, dt: f32, rate: f32) {
        let t = (dt * rate).clamp(0.0, 1.0);
        self.x += (tx - self.x) * t;
        self.y += (ty - self.y) * t;
    }
    /// world -> screen
    pub fn to_screen(&self, wx: f32, wy: f32, ctx: &GameCtx) -> (f32, f32) {
        (
            (wx - self.x) * self.zoom + ctx.w * 0.5,
            (wy - self.y) * self.zoom + ctx.h * 0.5,
        )
    }
    pub fn screen_to_world(&self, sx: f32, sy: f32, ctx: &GameCtx) -> (f32, f32) {
        (
            (sx - ctx.w * 0.5) / self.zoom + self.x,
            (sy - ctx.h * 0.5) / self.zoom + self.y,
        )
    }
    pub fn half_view_w(&self, ctx: &GameCtx) -> f32 {
        ctx.w * 0.5 / self.zoom
    }
    pub fn half_view_h(&self, ctx: &GameCtx) -> f32 {
        ctx.h * 0.5 / self.zoom
    }
}

// ---------- particles ----------

pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: u32,
    pub size: f32,
    pub drag: f32,
}

pub struct Particles {
    pub v: Vec<Particle>,
}

impl Particles {
    pub fn new() -> Particles {
        Particles { v: Vec::new() }
    }
    pub fn spawn(
        &mut self,
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        life: f32,
        color: u32,
        size: f32,
        rng: &mut Rng,
    ) {
        let _ = rng;
        self.v.push(Particle { x, y, vx, vy, life, max_life: life, color, size, drag: 0.92 });
    }
    pub fn burst(&mut self, x: f32, y: f32, color: u32, n: usize, speed: f32, life: f32, size: f32, rng: &mut Rng) {
        for _ in 0..n {
            let a = rng.f32() * std::f32::consts::TAU;
            let s = speed * (0.25 + rng.f32() * 0.95);
            self.v.push(Particle {
                x,
                y,
                vx: a.cos() * s,
                vy: a.sin() * s,
                life: life * (0.5 + rng.f32() * 0.7),
                max_life: life,
                color,
                size: size * (0.6 + rng.f32() * 0.8),
                drag: 0.90,
            });
        }
    }
    pub fn update(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.v.len() {
            let p = &mut self.v[i];
            p.life -= dt;
            if p.life <= 0.0 {
                self.v.swap_remove(i);
                continue;
            }
            let d = p.drag.powf(dt * 60.0);
            p.vx *= d;
            p.vy *= d;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            i += 1;
        }
    }
    pub fn draw(&self, fb: &mut FrameBuffer, cam: &Camera, ctx: &GameCtx) {
        for p in self.v.iter() {
            let (sx, sy) = cam.to_screen(p.x, p.y, ctx);
            if sx < -30.0 || sy < -30.0 || sx > ctx.w + 30.0 || sy > ctx.h + 30.0 {
                continue;
            }
            let t = (p.life / p.max_life.max(0.01)).clamp(0.0, 1.0);
            let a = (t * 240.0) as u32;
            let c = rgba(red(p.color), green(p.color), blue(p.color), a);
            let r = (p.size * cam.zoom * (0.4 + 0.6 * t)).max(1.0);
            fb.fill_circle(sx, sy, r, c);
        }
    }
    pub fn is_empty(&self) -> bool {
        self.v.is_empty()
    }
}

// ---------- floating texts ----------

struct FloatText {
    x: f32,
    y: f32,
    life: f32,
    max_life: f32,
    text: String,
    color: u32,
    scale: i32,
}

pub struct FloatTexts {
    v: Vec<FloatText>,
}

impl FloatTexts {
    pub fn new() -> FloatTexts {
        FloatTexts { v: Vec::new() }
    }
    pub fn add(&mut self, x: f32, y: f32, text: &str, color: u32, scale: i32) {
        self.v.push(FloatText { x, y, life: 1.1, max_life: 1.1, text: text.to_string(), color, scale });
    }
    pub fn update(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.v.len() {
            self.v[i].life -= dt;
            self.v[i].y -= 34.0 * dt;
            if self.v[i].life <= 0.0 {
                self.v.swap_remove(i);
                continue;
            }
            i += 1;
        }
    }
    pub fn draw(&self, fb: &mut FrameBuffer, cam: &Camera, ctx: &GameCtx) {
        for t in self.v.iter() {
            let (sx, sy) = cam.to_screen(t.x, t.y, ctx);
            let a = (t.life / t.max_life.max(0.01) * 255.0) as u32;
            let c = rgba(red(t.color), green(t.color), blue(t.color), a.min(255));
            fb.text_centered_shadow(&t.text, sx as i32, sy as i32, t.scale, c);
        }
    }
}

// ---------- sprite direction ----------

/// Pick directional walk frames for an angle (screen coords, +y down).
/// Returns (frames, flip_x).
pub fn hero_frames(angle: f32) -> (&'static [&'static Sprite], bool) {
    pick_frames(angle, &HERO_DOWN, &HERO_UP, &HERO_SIDE)
}
pub fn bot_frames(angle: f32) -> (&'static [&'static Sprite], bool) {
    pick_frames(angle, &BOT_DOWN, &BOT_UP, &BOT_SIDE)
}

fn pick_frames(
    angle: f32,
    down: &'static [&'static Sprite],
    up: &'static [&'static Sprite],
    side: &'static [&'static Sprite],
) -> (&'static [&'static Sprite], bool) {
    let dx = angle.cos();
    let dy = angle.sin();
    if dy > 0.42 && dy.abs() >= dx.abs() * 0.8 {
        (down, false)
    } else if dy < -0.42 && dy.abs() >= dx.abs() * 0.8 {
        (up, false)
    } else if dx < 0.0 {
        (side, true)
    } else {
        (side, false)
    }
}

// ---------- HUD panels ----------

/// rows: (name, score, is_player) pre-sorted descending.
/// Draws a compact leaderboard panel at (x,y). Returns panel height used.
pub fn draw_leaderboard(
    fb: &mut FrameBuffer,
    rows: &[(String, u32, bool)],
    x: i32,
    y: i32,
    scale: i32,
    accent: u32,
) -> i32 {
    if rows.is_empty() {
        return 0;
    }
    let mut maxw = 0i32;
    let score_w = format!("{}", rows.iter().map(|r| r.1).max().unwrap_or(0)).len() as i32 * 6 * scale;
    for (name, _, _) in rows.iter() {
        let w = fb_text_w(name, scale) + score_w + 34 * scale;
        if w > maxw {
            maxw = w;
        }
    }
    let row_h = 9 * scale + 4;
    let title_h = 10 * scale + 6;
    let pw = maxw + 16;
    let ph = title_h + rows.len() as i32 * row_h + 6;
    fb.panel(RectF::new(x as f32, y as f32, pw as f32, ph as f32), 8 * scale.max(1), rgba(12, 14, 26, 205), rgba(255, 255, 255, 60));
    fb.text("TOP PLAYERS", x + 8, y + 6, scale, accent);
    let mut cy = y + title_h;
    for (i, (name, score, is_player)) in rows.iter().enumerate() {
        let col = if *is_player { accent } else { WHITE };
        let label = format!("{} {}", i + 1, name);
        fb.text(&label, x + 8, cy, scale, col);
        fb.text_right(&format!("{}", score), x + pw - 8, cy, scale, col);
        let _ = is_player;
        cy += row_h;
    }
    ph
}

fn fb_text_w(s: &str, scale: i32) -> i32 {
    FrameBuffer::text_width(s, scale)
}

/// Format a number with thousands separators (font has a comma glyph).
pub fn fmt_num(mut n: u32) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut parts: Vec<String> = Vec::new();
    while n > 0 {
        let chunk = n % 1000;
        n /= 1000;
        if n > 0 {
            parts.push(format!("{:03}", chunk));
        } else {
            parts.push(format!("{}", chunk));
        }
    }
    parts.reverse();
    parts.join(",")
}

/// Draw the (touch) joystick + action button hints.
pub fn draw_touch_controls(fb: &mut FrameBuffer, ctx: &GameCtx, action_label: &str, accent: u32) {
    if !ctx.touch_mode {
        return;
    }
    let s = ctx.scale();
    let r = 52.0 * s;
    // joystick base
    let (bx, by) = if ctx.joy_active {
        (ctx.joy_ox, ctx.joy_oy)
    } else {
        (ctx.w * 0.17, ctx.h * 0.80)
    };
    let alpha_dot = if ctx.joy_active { 130 } else { 70 };
    fb.fill_circle(bx, by, r, rgba(255, 255, 255, 40));
    fb.circle_outline(bx, by, r, 3.0 * s, rgba(255, 255, 255, alpha_dot));
    let (kx, ky) = if ctx.joy_active {
        (ctx.joy_kx, ctx.joy_ky)
    } else {
        (bx, by)
    };
    fb.fill_circle(kx, ky, r * 0.52, rgba(255, 255, 255, 110));
    fb.circle_outline(kx, ky, r * 0.52, 2.5 * s, rgba(255, 255, 255, 190));
    // action button bottom-right
    let (ax, ay) = (ctx.w * 0.855, ctx.h * 0.80);
    let ar = 44.0 * s;
    fb.fill_circle(ax, ay, ar, rgba(255, 255, 255, 40));
    fb.circle_outline(ax, ay, ar, 3.0 * s, rgba(255, 255, 255, 90));
    let sc = (s * 2.0) as i32;
    let sc = sc.max(1);
    fb.text_centered_shadow(action_label, ax as i32, (ay - (7 * sc) as f32 * 0.5) as i32, sc, mix(accent, WHITE, 0.55));
    // aim stick when active
    if ctx.aim_active {
        fb.circle_outline(ctx.aim_ox, ctx.aim_oy, r * 0.8, 3.0 * s, rgba(255, 255, 255, 120));
        fb.fill_circle(ctx.aim_kx, ctx.aim_ky, (r * 0.4).max(8.0), rgba(255, 255, 255, 170));
    }
}

/// Big score readout bottom-left.
pub fn draw_score_hud(fb: &mut FrameBuffer, score: u32, label: &str, ctx: &GameCtx, accent: u32) {
    let s = ((ctx.scale() * 3.0) as i32).max(2);
    let label_s = ((ctx.scale() * 2.0) as i32).max(1);
    let x = 14;
    let y = ctx.h as i32 - 14 - 7 * s - 4 - 7 * label_s;
    fb.text_shadow(label, x, y, label_s, rgba(255, 255, 255, 200));
    fb.text_shadow(&fmt_num(score), x, y + 7 * label_s + 4, s, mix(accent, WHITE, 0.35));
}

/// health bar
pub fn draw_hp_bar(fb: &mut FrameBuffer, x: i32, y: i32, w: i32, frac: f32, col: u32) {
    let h = 8;
    let frac = frac.clamp(0.0, 1.0);
    fb.fill_rounded(x - 1, y - 1, w + 2, h + 2, 4, rgba(0, 0, 0, 160));
    fb.fill_rect(x, y, w, h, rgba(255, 255, 255, 46));
    let fill_col = if frac > 0.5 { col } else if frac > 0.25 { 0xFFF2_D13D } else { 0xFFE8_4756 };
    fb.fill_rect(x, y, (w as f32 * frac) as i32, h, fill_col);
}
