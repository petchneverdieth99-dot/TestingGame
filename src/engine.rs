//! Software renderer (ARGB framebuffer), input types, and drawing helpers.
//! Everything renders into a `Vec<u32>` so the same code drives the desktop
//! window (minifb) and the Android Bitmap (JNI) with zero GPU dependencies.

use crate::font;

// ---------- colors ----------

pub fn rgb(r: u32, g: u32, b: u32) -> u32 {
    0xFF00_0000 | ((r & 0xFF) << 16) | ((g & 0xFF) << 8) | (b & 0xFF)
}
pub fn rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
    ((a & 0xFF) << 24) | ((r & 0xFF) << 16) | ((g & 0xFF) << 8) | (b & 0xFF)
}
pub fn alpha(c: u32) -> u32 { (c >> 24) & 0xFF }
pub fn red(c: u32) -> u32 { (c >> 16) & 0xFF }
pub fn green(c: u32) -> u32 { (c >> 8) & 0xFF }
pub fn blue(c: u32) -> u32 { c & 0xFF }

pub fn shade(c: u32, f: f32) -> u32 {
    let r = ((red(c) as f32 * f).clamp(0.0, 255.0)) as u32;
    let g = ((green(c) as f32 * f).clamp(0.0, 255.0)) as u32;
    let b = ((blue(c) as f32 * f).clamp(0.0, 255.0)) as u32;
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

/// lighten (f>1) or darken (f<1) towards white/black
pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let r = (red(a) as f32 + (red(b) as f32 - red(a) as f32) * t).round() as u32;
    let g = (green(a) as f32 + (green(b) as f32 - green(a) as f32) * t).round() as u32;
    let bl = (blue(a) as f32 + (blue(b) as f32 - blue(a) as f32) * t).round() as u32;
    0xFF00_0000 | (r << 16) | (g << 8) | bl
}

pub fn tint_mul(px: u32, tint: u32) -> u32 {
    let r = red(px) * red(tint) / 255;
    let g = green(px) * green(tint) / 255;
    let b = blue(px) * blue(tint) / 255;
    (alpha(px) << 24) | (r << 16) | (g << 8) | b
}

pub const WHITE: u32 = 0xFFFFFFFF;
pub const BLACK: u32 = 0xFF14141C;
pub const INK: u32 = 0xFF23232F;

// ---------- RNG ----------

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(if seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { seed })
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    pub fn f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + self.f32() * (hi - lo)
    }
    pub fn int(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { (self.next_u64() % n as u64) as usize }
    }
    pub fn sign(&mut self) -> f32 {
        if self.f32() < 0.5 { -1.0 } else { 1.0 }
    }
}

// ---------- input ----------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyCode {
    Escape,
    Space,
    Enter,
    Backspace,
    Left,
    Right,
    Up,
    Down,
    Char(char),
}

#[derive(Clone, Copy, Debug)]
pub enum GuiEvent {
    PointerDown { x: f32, y: f32, id: u32 },
    PointerMove { x: f32, y: f32, id: u32 },
    PointerUp { x: f32, y: f32, id: u32 },
    KeyDown(KeyCode),
    KeyUp(KeyCode),
    Char(char),
    Resize { w: u32, h: u32 },
}

/// A snapshot of everything a screen/game needs for one frame.
/// Built by `App` from raw GuiEvents. The desktop frontend uses pointer-id
/// `MOUSE_ID` for the mouse; Android touch ids are small integers.
pub const MOUSE_ID: u32 = 0xFFFF;

#[derive(Default, Clone)]
pub struct FrameInput {
    /// keyboard movement axis (-1..1)
    pub keys_x: f32,
    pub keys_y: f32,
    /// virtual joystick vector (-1..1), active flag in ctx
    pub joy_x: f32,
    pub joy_y: f32,
    /// action button (space / mouse held / right-side touch)
    pub act_down: bool,
    pub act_just: bool,
    /// aim point in screen coords (mouse or right touch), validity flags
    pub aim_x: f32,
    pub aim_y: f32,
    pub has_mouse: bool,
    pub mouse_x: f32,
    pub mouse_y: f32,
    /// keys pressed this frame / typed chars this frame
    pub pressed: Vec<KeyCode>,
    pub chars: Vec<char>,
    /// pointer-down positions this frame (for UI clicks)
    pub just_down: Vec<(f32, f32)>,
}

impl FrameInput {
    pub fn key(&self, k: KeyCode) -> bool {
        self.pressed.iter().any(|&p| p == k)
    }
    pub fn key_char(&self, c: char) -> bool {
        self.pressed.iter().any(|&p| p == KeyCode::Char(c))
            || self.chars.iter().any(|&x| x.to_ascii_uppercase() == c.to_ascii_uppercase())
    }
    /// combined movement vector (keyboard + joystick), normalized to len<=1
    pub fn move_vec(&self) -> (f32, f32) {
        let mut x = self.keys_x + self.joy_x;
        let mut y = self.keys_y + self.joy_y;
        let len = (x * x + y * y).sqrt();
        if len > 1.0 {
            x /= len;
            y /= len;
        }
        (x, y)
    }
    pub fn clicked(&self, x: f32, y: f32, w: f32, h: f32) -> bool {
        self.just_down.iter().any(|&(px, py)| px >= x && px <= x + w && py >= y && py <= y + h)
    }
    pub fn clicked_rect(&self, r: &RectF) -> bool {
        self.just_down.iter().any(|&(px, py)| r.contains(px, py))
    }
}

// ---------- layout rect ----------

#[derive(Clone, Copy, Debug)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> RectF {
        RectF { x, y, w, h }
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
    pub fn cx(&self) -> f32 { self.x + self.w * 0.5 }
    pub fn cy(&self) -> f32 { self.y + self.h * 0.5 }
}

/// UI scale factor derived from screen height (design height = 540).
pub fn ui_scale(w: f32, h: f32) -> f32 {
    let s = (h / 540.0).min(w / 820.0);
    s.clamp(0.55, 1.9)
}

// ---------- framebuffer ----------

pub struct FrameBuffer {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u32>,
}

impl FrameBuffer {
    pub fn new(w: usize, h: usize) -> FrameBuffer {
        FrameBuffer { w, h, px: vec![0xFF10_1020; w * h] }
    }
    pub fn resize(&mut self, w: usize, h: usize) {
        if w != self.w || h != self.h {
            self.w = w;
            self.h = h;
            self.px = vec![0xFF10_1020; w * h];
        }
    }
    pub fn clear(&mut self, c: u32) {
        for p in self.px.iter_mut() {
            *p = c;
        }
    }
    pub fn set(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize] = c;
        }
    }
    pub fn get(&self, x: i32, y: i32) -> u32 {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.px[y as usize * self.w + x as usize]
        } else {
            0
        }
    }
    /// blend color with alpha 0..255 over existing pixel
    pub fn blend(&mut self, x: i32, y: i32, c: u32) {
        let a = alpha(c);
        if a == 0 {
            return;
        }
        if a == 255 {
            self.set(x, y, c);
            return;
        }
        let dst = self.get(x, y);
        let t = a as f32 / 255.0;
        let r = (red(c) as f32 * t + red(dst) as f32 * (1.0 - t)) as u32;
        let g = (green(c) as f32 * t + green(dst) as f32 * (1.0 - t)) as u32;
        let b = (blue(c) as f32 * t + blue(dst) as f32 * (1.0 - t)) as u32;
        self.set(x, y, 0xFF00_0000 | (r << 16) | (g << 8) | b);
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w as i32);
        let y1 = (y + h).min(self.h as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        for yy in y0..y1 {
            let row = yy as usize * self.w;
            for xx in x0..x1 {
                self.px[row + xx as usize] = c;
            }
        }
    }
    pub fn fill_rect_f(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.fill_rect(x.round() as i32, y.round() as i32, w.round() as i32, h.round() as i32, c);
    }
    pub fn blend_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.blend(xx, yy, c);
            }
        }
    }
    pub fn fill_rounded(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let r = r.min(w / 2).min(h / 2).max(0);
        for dy in 0..h {
            let yy = y + dy;
            if yy < 0 || yy >= self.h as i32 {
                continue;
            }
            let mut inset = 0i32;
            if dy < r {
                let dd = (r - dy) as f32;
                inset = (r as f32 - (r as f32 * r as f32 - dd * dd).sqrt()).ceil() as i32;
            } else if dy >= h - r {
                let dd = (dy - (h - r - 1)) as f32;
                inset = (r as f32 - (r as f32 * r as f32 - dd * dd).max(0.0).sqrt()).ceil() as i32;
            }
            self.fill_rect(x + inset, yy, w - inset * 2, 1, c);
        }
    }
    pub fn rounded_outline(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, t: i32) {
        self.fill_rounded(x, y, w, t, r.min(t), c);
        self.fill_rounded(x, y + h - t, w, t, r.min(t), c);
        self.fill_rect(x, y + t, t, h - 2 * t, c);
        self.fill_rect(x + w - t, y + t, t, h - 2 * t, c);
    }
    pub fn vertical_gradient(&mut self, x: i32, y: i32, w: i32, h: i32, top: u32, bot: u32) {
        if h <= 0 {
            return;
        }
        for dy in 0..h {
            let t = dy as f32 / (h - 1).max(1) as f32;
            self.fill_rect(x, y + dy, w, 1, mix(top, bot, t));
        }
    }
    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, c: u32) {
        if r <= 0.0 {
            return;
        }
        let x0 = ((cx - r).floor() as i32).max(0);
        let x1 = ((cx + r).ceil() as i32).min(self.w as i32 - 1);
        let y0 = ((cy - r).floor() as i32).max(0);
        let y1 = ((cy + r).ceil() as i32).min(self.h as i32 - 1);
        let r2 = r * r;
        for yy in y0..=y1 {
            for xx in x0..=x1 {
                let dx = xx as f32 + 0.5 - cx;
                let dy = yy as f32 + 0.5 - cy;
                if dx * dx + dy * dy <= r2 {
                    self.px[yy as usize * self.w + xx as usize] = c;
                }
            }
        }
    }
    pub fn circle_outline(&mut self, cx: f32, cy: f32, r: f32, thick: f32, c: u32) {
        let x0 = ((cx - r - 1.0).floor() as i32).max(0);
        let x1 = ((cx + r + 1.0).ceil() as i32).min(self.w as i32 - 1);
        let y0 = ((cy - r - 1.0).floor() as i32).max(0);
        let y1 = ((cy + r + 1.0).ceil() as i32).min(self.h as i32 - 1);
        for yy in y0..=y1 {
            for xx in x0..=x1 {
                let dx = xx as f32 + 0.5 - cx;
                let dy = yy as f32 + 0.5 - cy;
                let d = (dx * dx + dy * dy).sqrt();
                if d <= r && d >= r - thick {
                    self.px[yy as usize * self.w + xx as usize] = c;
                }
            }
        }
    }
    pub fn line(&mut self, mut x0: i32, mut y0: i32, x1i: i32, y1i: i32, c: u32, thick: i32) {
        let dx = (x1i - x0).abs();
        let sx = if x0 < x1i { 1 } else { -1 };
        let dy = -(y1i - y0).abs();
        let sy = if y0 < y1i { 1 } else { -1 };
        let mut err = dx + dy;
        let mut x1 = x1i;
        let mut y1 = y1i;
        loop {
            self.fill_rect(x0 - thick / 2, y0 - thick / 2, thick.max(1), thick.max(1), c);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
        let _ = (&mut x1, &mut y1);
    }
    pub fn line_f(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: u32, thick: i32) {
        self.line(x0.round() as i32, y0.round() as i32, x1.round() as i32, y1.round() as i32, c, thick);
    }

    // ----- sprites -----

    pub fn draw_sprite(
        &mut self,
        spr: &crate::sprites_data::Sprite,
        cx: f32,
        cy: f32,
        target_w: f32,
        tint: u32,
        flip_x: bool,
    ) {
        if target_w <= 0.0 || spr.w == 0 {
            return;
        }
        let target_h = target_w * spr.h as f32 / spr.w as f32;
        let x0 = (cx - target_w * 0.5).floor() as i32;
        let y0 = (cy - target_h * 0.5).floor() as i32;
        let x1 = x0 + target_w.ceil() as i32;
        let y1 = y0 + target_h.ceil() as i32;
        for yy in y0..y1 {
            if yy < 0 || yy >= self.h as i32 {
                continue;
            }
            let v = (yy - y0) as f32 / target_h.max(1.0);
            let sy = ((v * spr.h as f32) as i32).clamp(0, spr.h as i32 - 1);
            for xx in x0..x1 {
                if xx < 0 || xx >= self.w as i32 {
                    continue;
                }
                let mut u = (xx - x0) as f32 / target_w.max(1.0);
                if flip_x {
                    u = 1.0 - u;
                }
                let sx = ((u * spr.w as f32) as i32).clamp(0, spr.w as i32 - 1);
                let idx = (sy as usize * spr.w as usize + sx as usize) * 4;
                let a = spr.rgba[idx + 3] as u32;
                if a < 40 {
                    continue;
                }
                let px = rgba(
                    spr.rgba[idx] as u32,
                    spr.rgba[idx + 1] as u32,
                    spr.rgba[idx + 2] as u32,
                    a,
                );
                let px = tint_mul(px, tint);
                if a >= 250 {
                    self.px[yy as usize * self.w + xx as usize] = px | 0xFF00_0000;
                } else {
                    self.blend(xx, yy, px);
                }
            }
        }
    }

    pub fn draw_sprite_rot(
        &mut self,
        spr: &crate::sprites_data::Sprite,
        cx: f32,
        cy: f32,
        target_w: f32,
        angle: f32,
        tint: u32,
    ) {
        if target_w <= 0.0 || spr.w == 0 {
            return;
        }
        let target_h = target_w * spr.h as f32 / spr.w as f32;
        let rad = ((target_w * target_w + target_h * target_h).sqrt() * 0.5).ceil() as i32 + 1;
        let (sin, cos) = angle.sin_cos();
        let cx_i = cx.round() as i32;
        let cy_i = cy.round() as i32;
        for yy in (cy_i - rad)..=(cy_i + rad) {
            if yy < 0 || yy >= self.h as i32 {
                continue;
            }
            for xx in (cx_i - rad)..=(cx_i + rad) {
                if xx < 0 || xx >= self.w as i32 {
                    continue;
                }
                let dx = xx as f32 + 0.5 - cx;
                let dy = yy as f32 + 0.5 - cy;
                let lx = dx * cos + dy * sin;
                let ly = -dx * sin + dy * cos;
                if lx < -target_w * 0.5 || lx > target_w * 0.5 || ly < -target_h * 0.5 || ly > target_h * 0.5 {
                    continue;
                }
                let u = (lx + target_w * 0.5) / target_w;
                let v = (ly + target_h * 0.5) / target_h;
                let sx = ((u * spr.w as f32) as i32).clamp(0, spr.w as i32 - 1) as usize;
                let sy = ((v * spr.h as f32) as i32).clamp(0, spr.h as i32 - 1) as usize;
                let idx = (sy * spr.w as usize + sx) * 4;
                let a = spr.rgba[idx + 3] as u32;
                if a < 40 {
                    continue;
                }
                let px = tint_mul(
                    rgba(spr.rgba[idx] as u32, spr.rgba[idx + 1] as u32, spr.rgba[idx + 2] as u32, a),
                    tint,
                );
                if a >= 250 {
                    self.px[yy as usize * self.w + xx as usize] = px | 0xFF00_0000;
                } else {
                    self.blend(xx, yy, px);
                }
            }
        }
    }

    // ----- text -----

    pub fn text_width(s: &str, scale: i32) -> i32 {
        let n = s.chars().count() as i32;
        if n == 0 {
            0
        } else {
            n * 6 * scale - scale
        }
    }
    pub fn text(&mut self, s: &str, x: i32, y: i32, scale: i32, c: u32) -> i32 {
        let mut cx = x;
        for ch in s.chars() {
            let g = font::glyph(ch);
            for row in 0..7 {
                for col in 0..5 {
                    if g[row] & (0b10000 >> col) != 0 {
                        self.fill_rect(cx + col as i32 * scale, y + row as i32 * scale, scale, scale, c);
                    }
                }
            }
            cx += 6 * scale;
        }
        cx
    }
    pub fn text_centered(&mut self, s: &str, cx: i32, y: i32, scale: i32, c: u32) {
        let w = Self::text_width(s, scale);
        self.text(s, cx - w / 2, y, scale, c);
    }
    pub fn text_right(&mut self, s: &str, x_end: i32, y: i32, scale: i32, c: u32) {
        let w = Self::text_width(s, scale);
        self.text(s, x_end - w, y, scale, c);
    }
    pub fn text_shadow(&mut self, s: &str, x: i32, y: i32, scale: i32, c: u32) {
        self.text(s, x + scale, y + scale, scale, rgba(0, 0, 0, 110));
        self.text(s, x, y, scale, c);
    }
    pub fn text_centered_shadow(&mut self, s: &str, cx: i32, y: i32, scale: i32, c: u32) {
        let w = Self::text_width(s, scale);
        let x = cx - w / 2;
        self.text(s, x + scale, y + scale, scale, rgba(0, 0, 0, 120));
        self.text(s, x, y, scale, c);
    }

    // ----- buttons / panels -----

    pub fn panel(&mut self, r: RectF, radius: i32, fill: u32, border: u32) {
        let x = r.x.round() as i32;
        let y = r.y.round() as i32;
        let w = r.w.round() as i32;
        let h = r.h.round() as i32;
        self.fill_rounded(x + 3, y + 5, w, h, radius, rgba(0, 0, 0, 90));
        self.fill_rounded(x, y, w, h, radius, fill);
        if border != 0 {
            self.rounded_outline(x, y, w, h, radius, border, 2.max((w as f32 * 0.003) as i32));
        }
    }

    pub fn button(&mut self, r: RectF, label: &str, base: u32, scale: i32, hovered: bool, selected: bool) {
        let x = r.x.round() as i32;
        let y = r.y.round() as i32;
        let w = r.w.round() as i32;
        let h = r.h.round() as i32;
        let rad = (h / 3).min(18).max(6);
        let col = if hovered || selected { shade(base, 1.25) } else { base };
        // drop shadow / bottom edge for a chunky game-button feel
        self.fill_rounded(x, y + 4, w, h, rad, shade(base, 0.55));
        self.fill_rounded(x, y, w, h, rad, col);
        self.fill_rounded(x + 3, y + 3, w - 6, (h / 3).max(4), rad / 2, rgba(255, 255, 255, 55));
        if selected {
            self.rounded_outline(x - 2, y - 2, w + 4, h + 4, rad + 2, WHITE, 3);
        }
        let ty = y + (h - 7 * scale) / 2;
        self.text_centered_shadow(label, x + w / 2, ty, scale, WHITE);
    }

    /// dark vignette around edges (cheap: 4 gradient strips)
    pub fn vignette(&mut self, strength: u8) {
        let w = self.w as i32;
        let h = self.h as i32;
        let band = (w.min(h) as f32 * 0.18) as i32;
        if band < 8 {
            return;
        }
        for i in 0..band {
            let a = (strength as i32 * (band - i) / band) as u32;
            let c_top = rgba(0, 0, 0, a);
            self.blend_rect(0, i, w, 1, c_top);
            self.blend_rect(0, h - 1 - i, w, 1, rgba(0, 0, 0, a));
            self.blend_rect(i, 0, 1, h, rgba(0, 0, 0, (a as f32 * 0.6) as u32));
            self.blend_rect(w - 1 - i, 0, 1, h, rgba(0, 0, 0, (a as f32 * 0.6) as u32));
        }
    }
}
