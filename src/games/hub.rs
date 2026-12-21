//! Main-menu hub: animated background, player name + skin picker, and the
//! four game cards. The hero + pet walk along the bottom forever.

use crate::engine::*;
use crate::games::*;
use crate::save::SaveData;
use crate::sprites_data::{HERO_SIDE, PET, SLIME};
use crate::{GameKind, PLAYER_COLORS};

const PRESET_NAMES: [&str; 8] = [
    "PLAYER1", "KINGSLIME", "PIXELFOX", "MOCHI", "VIPER", "NOOB99", "DRAG0N", "PIKACHU",
];

struct Floater {
    fx: f32,
    fy: f32,
    r: f32,
    speed: f32,
    color: u32,
}

pub struct Hub {
    rng: Rng,
    floaters: Vec<Floater>,
    time: f32,
    walker_x: f32, // 0..1 across screen
    walker_dir: f32,
    pub editing: bool,
}

struct Layout {
    s: f32,
    name_rect: RectF,
    color_circles: [(f32, f32, f32); 8], // cx, cy, r
    cards: [RectF; 4],
    cards_top: f32,
}

fn layout(w: f32, h: f32) -> Layout {
    let s = ui_scale(w, h);
    let name_w = (w * 0.64).min(460.0 * s).max(220.0);
    let name_h = 56.0 * s;
    let name_rect = RectF::new((w - name_w) * 0.5, h * 0.235, name_w, name_h);
    let cy_row = name_rect.y + name_rect.h + 46.0 * s;
    let gap = 44.0 * s;
    let total_w = gap * 7.0;
    let mut circles = [(0.0f32, 0.0f32, 0.0f32); 8];
    for i in 0..8 {
        circles[i] = (w * 0.5 - total_w * 0.5 + i as f32 * gap + gap * 0.5, cy_row, 14.5 * s);
    }
    let cards_top = cy_row + 40.0 * s;
    let margin = (w * 0.045).max(10.0);
    let cgap = 14.0 * s;
    let card_w = (w - margin * 2.0 - cgap) * 0.5;
    let avail_h = (h * 0.875 - cards_top).max(120.0);
    let card_h = ((avail_h - cgap) * 0.5).clamp(86.0 * s, 175.0 * s);
    let mut cards = [RectF::new(0.0, 0.0, 0.0, 0.0); 4];
    for i in 0..4 {
        let col = (i % 2) as f32;
        let row = (i / 2) as f32;
        cards[i] = RectF::new(
            margin + col * (card_w + cgap),
            cards_top + row * (card_h + cgap),
            card_w,
            card_h,
        );
    }
    Layout { s, name_rect, color_circles: circles, cards, cards_top }
}

impl Hub {
    pub fn new(seed: u64) -> Hub {
        let mut rng = Rng::new(seed);
        let mut floaters = Vec::new();
        let cols = [0xFF6B_D5FF, 0xFFF2_5FA8, 0xFFFF_D166, 0xFF7B_E8C3, 0xFFC4B5FD];
        for _ in 0..30 {
            floaters.push(Floater {
                fx: rng.f32(),
                fy: rng.f32(),
                r: rng.range(3.0, 13.0),
                speed: rng.range(0.008, 0.03),
                color: cols[rng.int(cols.len())],
            });
        }
        Hub { rng, floaters, time: 0.0, walker_x: 0.18, walker_dir: 1.0, editing: false }
    }

    pub fn update(
        &mut self,
        inp: &FrameInput,
        w: f32,
        h: f32,
        touch_mode: bool,
        save: &mut SaveData,
        dt: f32,
    ) -> Option<GameKind> {
        self.time += dt;
        let lay = layout(w, h);

        // name field
        if inp.clicked_rect(&lay.name_rect) {
            if touch_mode {
                let cur = PRESET_NAMES.iter().position(|&n| n == save.name).unwrap_or(usize::MAX);
                let next = if cur == usize::MAX { 0 } else { (cur + 1) % PRESET_NAMES.len() };
                save.name = PRESET_NAMES[next].to_string();
                save.save_needed = true;
            } else {
                self.editing = true;
            }
        }
        if self.editing {
            if inp.key(KeyCode::Enter) || inp.key(KeyCode::Escape) {
                self.editing = false;
                if save.name.is_empty() {
                    save.name = "PLAYER1".to_string();
                }
                save.save_needed = true;
            }
            if inp.key(KeyCode::Backspace) {
                save.name.pop();
                save.save_needed = true;
            }
            for &c in inp.chars.iter() {
                if save.name.chars().count() < 12
                    && (c.is_ascii_alphanumeric() || c == ' ' || c == '_' || c == '-')
                {
                    save.name.push(c.to_ascii_uppercase());
                    save.save_needed = true;
                }
            }
        }

        // color picker
        for (i, &(cx, cy, r)) in lay.color_circles.iter().enumerate() {
            if inp.just_down.iter().any(|&(px, py)| dist(px, py, cx, cy) < r * 1.5) {
                if save.color_idx != i {
                    save.color_idx = i;
                    save.save_needed = true;
                }
            }
        }

        // cards + hotkeys 1-4
        for (i, rect) in lay.cards.iter().enumerate() {
            if inp.clicked_rect(rect) {
                return Some(GameKind::from_idx(i));
            }
        }
        if !self.editing {
            for (i, kind) in GameKind::all().iter().enumerate() {
                let digit = (b'1' + i as u8) as char;
                if inp.key_char(digit) {
                    return Some(*kind);
                }
            }
        }
        let _ = lay.cards_top;
        None
    }

    pub fn draw(&mut self, fb: &mut FrameBuffer, inp: &FrameInput, w: f32, h: f32, save: &SaveData, touch_mode: bool) {
        let lay = layout(w, h);
        let s = lay.s;
        // background
        fb.vertical_gradient(0, 0, w as i32, h as i32, 0xFF25155C, 0xFF0B2B52);
        fb.blend_rect(0, (h * 0.55) as i32, w as i32, (h * 0.45) as i32, rgba(10, 90, 90, 40));
        // floating bokeh (updated in draw for smoothness with dt-less hub)
        for f in self.floaters.iter_mut() {
            f.fy -= f.speed * 0.016;
            if f.fy < -0.05 {
                f.fy = 1.05;
                f.fx = self.rng.f32();
            }
            let bob = (self.time * 1.4 + f.fx * 20.0).sin() * 6.0 * s;
            let c = rgba(red(f.color), green(f.color), blue(f.color), 36);
            fb.fill_circle(f.fx * w, f.fy * h + bob, f.r * s * 1.6, c);
            fb.fill_circle(f.fx * w, f.fy * h + bob, f.r * s * 0.7, rgba(255, 255, 255, 60));
        }
        // floor glow line
        let floor_y = h * 0.905;
        fb.fill_rect(0, floor_y as i32, w as i32, 2, rgba(120, 220, 255, 60));
        fb.fill_rect(0, floor_y as i32 + 2, w as i32, (h - floor_y) as i32, rgba(0, 0, 0, 70));

        // decorative slimes floating at sides
        let slime_y1 = h * 0.30 + (self.time * 1.7).sin() * 8.0 * s;
        let slime_y2 = h * 0.42 + (self.time * 2.1 + 2.0).sin() * 8.0 * s;
        if w > 560.0 * s {
            fb.draw_sprite(SLIME[(self.time * 1.0) as usize % 4], w * 0.085, slime_y1, 54.0 * s, mix(0xFFF2_5FA8, WHITE, 0.25), false);
            fb.draw_sprite(SLIME[((self.time * 1.0) as usize + 2) % 4], w * 0.915, slime_y2, 48.0 * s, mix(0xFF2E_C4D7, WHITE, 0.25), false);
        }

        // logo top-left
        fb.draw_sprite(SLIME[0], 26.0 * s, 24.0 * s, 34.0 * s, mix(0xFF3D_C97E, WHITE, 0.2), false);
        let lsc = ((1.7 * s) as i32).max(1);
        fb.text_shadow("IO ARENA", (48.0 * s) as i32, (16.0 * s) as i32, lsc, mix(0xFF3D_C97E, WHITE, 0.4));
        // version badge top-right
        let badge_w = 118.0 * s;
        let badge = RectF::new(w - badge_w - 12.0, 10.0, badge_w, 34.0 * s);
        fb.panel(badge, 10, rgba(12, 14, 26, 200), rgba(255, 255, 255, 70));
        fb.fill_circle(badge.x + 14.0 * s, badge.cy(), 4.5 * s, 0xFF3D_C97E);
        let bsc = ((1.6 * s) as i32).max(1);
        fb.text("V0.1.0", (badge.x + 24.0 * s) as i32, (badge.cy() - 3.5 * bsc as f32) as i32, bsc, WHITE);

        // title
        let title_scale = ((4.6 * s) as i32).clamp(2, 9);
        let title = "IO ARENA";
        let tw = FrameBuffer::text_width(title, title_scale);
        let tcx = (w * 0.5) as i32;
        let ty = (h * 0.045) as i32;
        fb.text(title, tcx - tw / 2 + title_scale, ty + title_scale, title_scale, rgba(46, 196, 215, 160));
        fb.text(title, tcx - tw / 2 - title_scale, ty - title_scale, title_scale, rgba(242, 95, 168, 160));
        fb.text(title, tcx - tw / 2, ty, title_scale, mat_first_white());
        // underline segments in game colors
        let seg_w = tw as f32 / 5.0;
        let seg_y = ty + 7 * title_scale + 6;
        for (i, kind) in GameKind::all().iter().enumerate() {
            fb.fill_rounded(
                (tcx as f32 - tw as f32 * 0.5 + i as f32 * seg_w) as i32,
                seg_y,
                seg_w as i32 - 3,
                (5.0 * s).max(3.0) as i32,
                2,
                kind.accent(),
            );
        }
        let sub_scale = ((1.9 * s) as i32).clamp(1, 3);
        fb.text_centered_shadow(
            "OFFLINE .IO COLLECTION",
            tcx,
            seg_y + (6.0 * s) as i32 + 2,
            sub_scale,
            rgba(190, 220, 255, 220),
        );

        // name panel
        let nr = lay.name_rect;
        let hovering_name = inp.has_mouse && nr.contains(inp.mouse_x, inp.mouse_y);
        fb.panel(nr, 14, rgba(16, 18, 36, 225), if self.editing || hovering_name { 0xFF6B_D5FF } else { rgba(255, 255, 255, 90) });
        let label_sc = ((1.5 * s) as i32).max(1);
        fb.text_centered("PLAYER NAME", nr.cx() as i32, (nr.y + 7.0 * s) as i32, label_sc, rgba(160, 190, 230, 220));
        let name_sc = ((2.6 * s) as i32).clamp(2, 5);
        let mut display = save.name.clone();
        if display.is_empty() {
            display = "PLAYER1".to_string();
        }
        if self.editing && (self.time * 1.6).fract() < 0.6 {
            display.push('_');
        }
        fb.text_centered_shadow(
            &display,
            nr.cx() as i32,
            (nr.y + nr.h - 12.0 * s - 7.0 * name_sc as f32) as i32,
            name_sc,
            PLAYER_COLORS[save.color_idx % 8],
        );
        let hint_sc = ((1.5 * s) as i32).max(1);
        let hint = if touch_mode {
            "TAP NAME = RANDOM - TAP A COLOR"
        } else if self.editing {
            "TYPE HERE - ENTER = DONE"
        } else {
            "CLICK NAME TO EDIT - PICK A COLOR"
        };
        fb.text_centered(hint, nr.cx() as i32, (nr.y + nr.h + 6.0 * s) as i32, hint_sc, rgba(170, 200, 240, 190));

        // color picker
        for (i, &(cx, cy, r)) in lay.color_circles.iter().enumerate() {
            let col = PLAYER_COLORS[i % 8];
            let selected = save.color_idx == i;
            let rr = if selected { r * (1.0 + 0.10 * (self.time * 5.0).sin()) } else { r };
            fb.fill_circle(cx, cy + 3.0 * s, rr, rgba(0, 0, 0, 110));
            fb.fill_circle(cx, cy, rr, col);
            fb.fill_circle(cx - rr * 0.3, cy - rr * 0.35, rr * 0.38, rgba(255, 255, 255, 150));
            if selected {
                fb.circle_outline(cx, cy, rr + 4.0 * s, (2.5 * s).max(1.5), WHITE);
            }
        }

        // cards
        for (i, kind) in GameKind::all().iter().enumerate() {
            let rect = lay.cards[i];
            let hovered = inp.has_mouse && rect.contains(inp.mouse_x, inp.mouse_y);
            let lift = if hovered { 4.0 * s } else { 0.0 };
            let r = RectF::new(rect.x, rect.y - lift, rect.w, rect.h);
            let accent = kind.accent();
            fb.panel(r, (14.0 * s) as i32, rgba(17, 20, 38, if hovered { 240 } else { 218 }), if hovered { accent } else { rgba(255, 255, 255, 70) });
            // accent top strip
            fb.fill_rounded(r.x as i32, r.y as i32, r.w as i32, (8.0 * s).max(4.0) as i32, 4, accent);
            draw_card_icon(fb, *kind, r, s, self.time, accent);
            // texts
            let tx = r.x + r.w * 0.40;
            let tscale = (((r.w * 0.58) / 84.0) as i32).clamp(1, 3);
            let ty = r.y + r.h * 0.24;
            fb.text_shadow(&format!("{}. {}", i + 1, kind.title()), (tx) as i32, ty as i32, tscale, WHITE);
            let sscale = ((tscale as f32 * 0.62) as i32).max(1);
            fb.text(&kind.subtitle(), (tx) as i32, (ty + 9.0 * tscale as f32 * 1.25) as i32, sscale, rgba(185, 205, 240, 225));
            // best chip
            let best = save.best[kind.idx()];
            let chip_txt = if best == 0 {
                "BEST --".to_string()
            } else {
                format!("BEST {}", fmt_num(best))
            };
            let cw = FrameBuffer::text_width(&chip_txt, sscale) as f32 + 16.0 * s;
            let chip = RectF::new(r.x + r.w - cw - 10.0 * s, r.y + r.h - 30.0 * s - 6.0, cw, 24.0 * s);
            fb.fill_rounded(chip.x as i32, chip.y as i32, chip.w as i32, chip.h as i32, (chip.h * 0.5) as i32, rgba(0, 0, 0, 120));
            fb.circle_outline(chip.cx(), chip.cy(), chip.h * 0.42, 2.0, rgba(255, 209, 102, 200));
            fb.text_centered(&chip_txt, chip.cx() as i32, (chip.cy() - 3.5 * sscale as f32) as i32, sscale, 0xFFFF_D166);
            // play hint
            let psc = ((1.7 * s) as i32).max(1);
            let pcol = if hovered { WHITE } else { mix(accent, WHITE, 0.45) };
            fb.text_centered_shadow(">> PLAY", (r.x + r.w * 0.70) as i32, (r.y + r.h - 26.0 * s) as i32, psc, pcol);
        }

        // controls hint
        let csc = ((1.6 * s) as i32).max(1);
        let controls = if touch_mode {
            "LEFT THUMB = MOVE - RIGHT THUMB = ACTION / AIM"
        } else {
            "WASD/ARROWS MOVE - MOUSE AIM - SPACE = ACTION - ESC = PAUSE"
        };
        fb.text_centered(controls, (w * 0.5) as i32, (h * 0.885 - 7.0 * csc as f32) as i32, csc, rgba(175, 205, 245, 200));

        // walking hero + pet along the floor
        self.walker_x += self.walker_dir * 0.016 * 0.045;
        if self.walker_x > 0.93 {
            self.walker_x = 0.93;
            self.walker_dir = -1.0;
        } else if self.walker_x < 0.07 {
            self.walker_x = 0.07;
            self.walker_dir = 1.0;
        }
        let wx = self.walker_x * w;
        let wy = floor_y - 26.0 * s;
        let flip = self.walker_dir < 0.0;
        let wframe = (self.time * 7.0) as usize % 4;
        let pet_x = wx - self.walker_dir * 46.0 * s;
        fb.fill_circle(pet_x, floor_y - 4.0 * s, 15.0 * s, rgba(0, 0, 0, 80));
        fb.draw_sprite(PET[(self.time * 9.0) as usize % 4], pet_x, wy + 8.0 * s, 30.0 * s, WHITE, flip);
        fb.fill_circle(wx, floor_y - 3.0 * s, 17.0 * s, rgba(0, 0, 0, 90));
        fb.draw_sprite(HERO_SIDE[wframe], wx, wy, 46.0 * s, mix(PLAYER_COLORS[save.color_idx % 8], WHITE, 0.82), flip);
        let nsc = ((1.5 * s) as i32).max(1);
        fb.text_centered_shadow(&save.name, wx as i32, (wy - 34.0 * s) as i32, nsc, mix(PLAYER_COLORS[save.color_idx % 8], WHITE, 0.5));
    }
}

fn mat_first_white() -> u32 {
    WHITE
}

fn draw_card_icon(fb: &mut FrameBuffer, kind: GameKind, r: RectF, s: f32, time: f32, accent: u32) {
    let ix = r.x + r.w * 0.20;
    let iy = r.cy();
    let box_r = (r.h * 0.30).min(46.0 * s);
    match kind {
        GameKind::Snake => {
            // wavy snake body + head
            let col = 0xFF3D_C97E;
            for k in 0..9 {
                let t = k as f32 / 8.0;
                let x = ix - box_r + t * box_r * 2.0;
                let y = iy + (t * 9.0 + time * 2.0).sin() * box_r * 0.34;
                let rr = (4.5 + t * 6.5) * s * 0.9;
                fb.fill_circle(x, y, rr + 2.0, shade(col, 0.55));
                fb.fill_circle(x, y, rr, shade(col, if k % 2 == 0 { 1.06 } else { 0.88 }));
            }
            let hx = ix + box_r * 0.95;
            let hy = iy + (9.0 + time * 2.0).sin() * box_r * 0.34;
            let fr = ((time * 2.0) as usize) % 3;
            fb.draw_sprite_rot(crate::sprites_data::SNAKE_HEAD[fr], hx, hy, box_r * 0.95, 0.25, mix(col, WHITE, 0.3));
        }
        GameKind::Agar => {
            let fr = if (time % 3.0) < 0.15 { 1 } else { 0 };
            fb.fill_circle(ix, iy + box_r * 0.45, box_r * 0.72, rgba(0, 0, 0, 90));
            fb.draw_sprite(SLIME[fr], ix, iy, box_r * 1.55, mix(accent, WHITE, 0.22), false);
        }
        GameKind::Paper => {
            // little turf patch
            let cell = box_r * 0.52;
            let pat = [(0, 0), (1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2), (2, 2)];
            for &(cx, cy) in pat.iter() {
                fb.fill_rounded(
                    (ix - box_r + cx as f32 * cell) as i32,
                    (iy - box_r * 0.8 + cy as f32 * cell * 0.62) as i32,
                    cell as i32 - 2,
                    (cell * 0.62) as i32 - 2,
                    3,
                    accent,
                );
            }
            // trail dashes + hero
            for k in 0..4 {
                let x = ix - box_r + 6.0 * s + k as f32 * box_r * 0.42;
                let y = iy + box_r * 0.72;
                fb.fill_circle(x, y, 3.5 * s, mix(accent, WHITE, 0.6));
            }
            let fr = (time * 7.0) as usize % 4;
            fb.draw_sprite(HERO_SIDE[fr], ix + box_r * 0.55, iy + box_r * 0.30, box_r * 0.95, WHITE, false);
        }
        GameKind::Shooter => {
            // crosshair + bot
            let fr = (time * 6.0) as usize % 4;
            fb.draw_sprite(crate::sprites_data::BOT_SIDE[fr], ix - box_r * 0.25, iy, box_r * 1.25, WHITE, false);
            let cx2 = ix + box_r * 0.62;
            let cy2 = iy - box_r * 0.32;
            fb.circle_outline(cx2, cy2, box_r * 0.42, (2.5 * s).max(1.5), accent);
            let tl = box_r * 0.62;
            fb.line_f(cx2 - tl, cy2, cx2 - box_r * 0.52, cy2, accent, (2.5 * s).max(1.5) as i32);
            fb.line_f(cx2 + box_r * 0.52, cy2, cx2 + tl, cy2, accent, (2.5 * s).max(1.5) as i32);
            fb.line_f(cx2, cy2 - tl, cx2, cy2 - box_r * 0.52, accent, (2.5 * s).max(1.5) as i32);
            fb.line_f(cx2, cy2 + box_r * 0.52, cx2, cy2 + tl, accent, (2.5 * s).max(1.5) as i32);
            fb.fill_circle(cx2, cy2, 3.0 * s, accent);
        }
    }
}
