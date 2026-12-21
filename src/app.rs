//! App orchestration: screens (hub / playing / paused / game over), input
//! translation (keyboard/mouse/touch -> FrameInput + virtual twin sticks),
//! and save handling. Used identically by desktop and Android frontends.

use crate::engine::*;
use crate::games::agar::AgarGame;
use crate::games::hub::Hub;
use crate::games::paper::PaperGame;
use crate::games::shooter::ShooterGame;
use crate::games::snake::SnakeGame;
use crate::save::SaveData;
use crate::{Game, GameCtx, GameEvent, GameKind, PLAYER_COLORS};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Hub,
    Playing,
    Paused,
    GameOver,
}

pub struct App {
    fb: FrameBuffer,
    screen: Screen,
    game: Option<Box<dyn Game>>,
    hub: Hub,
    save: SaveData,
    save_dir: String,
    rng: Rng,
    pub touch_mode: bool,
    time: f32,
    // input state
    keys_held: Vec<KeyCode>,
    pressed: Vec<KeyCode>,
    chars: Vec<char>,
    just_down: Vec<(f32, f32)>,
    pointers: Vec<(u32, f32, f32)>,
    mouse_pos: Option<(f32, f32)>,
    joy: Option<(u32, f32, f32, f32, f32)>, // id, ox, oy, kx, ky
    aim_touch: Option<(u32, f32, f32, f32, f32)>,
    // game over data
    go_score: u32,
    go_new_best: bool,
    go_kind: GameKind,
}

impl App {
    pub fn new(w: u32, h: u32, save_dir: &str) -> App {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| (d.as_nanos() as u64) ^ 0x5DEE_CE66_D)
            .unwrap_or(12345);
        let save = SaveData::load(save_dir);
        App {
            fb: FrameBuffer::new(w.max(160) as usize, h.max(120) as usize),
            screen: Screen::Hub,
            game: None,
            hub: Hub::new(seed ^ 0xABCD),
            save,
            save_dir: save_dir.to_string(),
            rng: Rng::new(seed),
            touch_mode: false,
            time: 0.0,
            keys_held: Vec::new(),
            pressed: Vec::new(),
            chars: Vec::new(),
            just_down: Vec::new(),
            pointers: Vec::new(),
            mouse_pos: None,
            joy: None,
            aim_touch: None,
            go_score: 0,
            go_new_best: false,
            go_kind: GameKind::Snake,
        }
    }

    pub fn fb(&self) -> &FrameBuffer {
        &self.fb
    }
    pub fn fb_mut(&mut self) -> &mut FrameBuffer {
        &mut self.fb
    }
    pub fn width(&self) -> u32 {
        self.fb.w as u32
    }
    pub fn height(&self) -> u32 {
        self.fb.h as u32
    }

    fn s(&self) -> f32 {
        ui_scale(self.fb.w as f32, self.fb.h as f32)
    }

    pub fn handle_event(&mut self, ev: GuiEvent) {
        let w = self.fb.w as f32;
        let h = self.fb.h as f32;
        let s = self.s();
        match ev {
            GuiEvent::Resize { w: nw, h: nh } => {
                self.fb.resize(nw.max(160) as usize, nh.max(120) as usize);
                self.joy = None;
                self.aim_touch = None;
            }
            GuiEvent::PointerDown { x, y, id } => {
                self.pointers.retain(|&(pid, _, _)| pid != id);
                self.pointers.push((id, x, y));
                self.just_down.push((x, y));
                if id == MOUSE_ID {
                    self.mouse_pos = Some((x, y));
                } else if self.screen == Screen::Playing {
                    let in_pause_corner = x > w - 76.0 * s && y < 72.0 * s;
                    if !in_pause_corner {
                        if self.joy.is_none() && x < w * 0.48 && y > h * 0.30 {
                            self.joy = Some((id, x, y, x, y));
                        } else if self.aim_touch.is_none() && x >= w * 0.42 {
                            self.aim_touch = Some((id, x, y, x, y));
                        }
                    }
                }
            }
            GuiEvent::PointerMove { x, y, id } => {
                let mut seen = false;
                for p in self.pointers.iter_mut() {
                    if p.0 == id {
                        p.1 = x;
                        p.2 = y;
                        seen = true;
                    }
                }
                if !seen {
                    self.pointers.push((id, x, y));
                }
                if id == MOUSE_ID {
                    self.mouse_pos = Some((x, y));
                }
                let max_r = 64.0 * s;
                if let Some(j) = &mut self.joy {
                    if j.0 == id {
                        let dx = x - j.1;
                        let dy = y - j.2;
                        let l = (dx * dx + dy * dy).sqrt();
                        if l > max_r {
                            j.3 = j.1 + dx / l * max_r;
                            j.4 = j.2 + dy / l * max_r;
                        } else {
                            j.3 = x;
                            j.4 = y;
                        }
                    }
                }
                if let Some(a) = &mut self.aim_touch {
                    if a.0 == id {
                        let dx = x - a.1;
                        let dy = y - a.2;
                        let l = (dx * dx + dy * dy).sqrt();
                        if l > max_r {
                            a.3 = a.1 + dx / l * max_r;
                            a.4 = a.2 + dy / l * max_r;
                        } else {
                            a.3 = x;
                            a.4 = y;
                        }
                    }
                }
            }
            GuiEvent::PointerUp { x, y, id } => {
                let _ = (x, y);
                self.pointers.retain(|&(pid, _, _)| pid != id);
                if let Some(j) = self.joy {
                    if j.0 == id {
                        self.joy = None;
                    }
                }
                if let Some(a) = self.aim_touch {
                    if a.0 == id {
                        self.aim_touch = None;
                    }
                }
            }
            GuiEvent::KeyDown(k) => {
                if !self.keys_held.contains(&k) {
                    self.keys_held.push(k);
                }
                self.pressed.push(k);
            }
            GuiEvent::KeyUp(k) => {
                self.keys_held.retain(|&x| x != k);
            }
            GuiEvent::Char(c) => {
                self.chars.push(c);
            }
        }
    }

    fn held(&self, k: KeyCode) -> bool {
        self.keys_held.contains(&k)
    }

    /// Hardware/gesture BACK handling. Returns true when the app should exit
    /// (back pressed while already on the hub).
    pub fn on_back(&mut self) -> bool {
        match self.screen {
            Screen::Hub => true,
            Screen::Playing => {
                self.screen = Screen::Paused;
                false
            }
            Screen::Paused => {
                self.screen = Screen::Playing;
                false
            }
            Screen::GameOver => {
                self.to_hub();
                false
            }
        }
    }

    pub fn is_hub(&self) -> bool {
        self.screen == Screen::Hub
    }

    fn build_input(&self) -> FrameInput {
        let s = self.s();
        let mut kx = 0.0f32;
        let mut ky = 0.0f32;
        if self.held(KeyCode::Left) || self.held(KeyCode::Char('A')) {
            kx -= 1.0;
        }
        if self.held(KeyCode::Right) || self.held(KeyCode::Char('D')) {
            kx += 1.0;
        }
        if self.held(KeyCode::Up) || self.held(KeyCode::Char('W')) {
            ky -= 1.0;
        }
        if self.held(KeyCode::Down) || self.held(KeyCode::Char('S')) {
            ky += 1.0;
        }
        let (mut jx, mut jy) = (0.0f32, 0.0f32);
        if let Some(j) = self.joy {
            let max_r = (64.0 * s).max(10.0);
            jx = ((j.3 - j.1) / max_r).clamp(-1.0, 1.0);
            jy = ((j.4 - j.2) / max_r).clamp(-1.0, 1.0);
        }
        let mouse_down = self.pointers.iter().any(|&(id, _, _)| id == MOUSE_ID);
        let (aim_x, aim_y, has_mouse) = match self.mouse_pos {
            Some((x, y)) => (x, y, true),
            None => (0.0, 0.0, false),
        };
        FrameInput {
            keys_x: kx,
            keys_y: ky,
            joy_x: jx,
            joy_y: jy,
            act_down: self.held(KeyCode::Space) || mouse_down || self.aim_touch.is_some(),
            act_just: self.pressed.contains(&KeyCode::Space) || !self.just_down.is_empty(),
            aim_x,
            aim_y,
            has_mouse,
            mouse_x: aim_x,
            mouse_y: aim_y,
            pressed: self.pressed.clone(),
            chars: self.chars.clone(),
            just_down: self.just_down.clone(),
        }
    }

    fn make_ctx(&self) -> GameCtx {
        let (joy_active, joy_ox, joy_oy, joy_kx, joy_ky) = match self.joy {
            Some(j) => (true, j.1, j.2, j.3, j.4),
            None => (false, 0.0, 0.0, 0.0, 0.0),
        };
        let (aim_active, aim_ox, aim_oy, aim_kx, aim_ky) = match self.aim_touch {
            Some(a) => (true, a.1, a.2, a.3, a.4),
            None => (false, 0.0, 0.0, 0.0, 0.0),
        };
        GameCtx {
            w: self.fb.w as f32,
            h: self.fb.h as f32,
            player_name: self.save.name.clone(),
            player_color: PLAYER_COLORS[self.save.color_idx % 8],
            touch_mode: self.touch_mode,
            joy_active,
            joy_ox,
            joy_oy,
            joy_kx,
            joy_ky,
            aim_active,
            aim_ox,
            aim_oy,
            aim_kx,
            aim_ky,
            time: self.time,
        }
    }

    pub fn start_game(&mut self, kind: GameKind) {
        let seed = self.rng.next_u64() ^ ((self.time * 1000.0) as u64);
        let ctx = self.make_ctx();
        let g: Box<dyn Game> = match kind {
            GameKind::Snake => Box::new(SnakeGame::new(seed, &ctx)),
            GameKind::Agar => Box::new(AgarGame::new(seed, &ctx)),
            GameKind::Paper => Box::new(PaperGame::new(seed, &ctx)),
            GameKind::Shooter => Box::new(ShooterGame::new(seed, &ctx)),
        };
        self.game = Some(g);
        self.screen = Screen::Playing;
        self.go_kind = kind;
        self.save.plays += 1;
        self.save.save(&self.save_dir);
    }

    /// used by screenshot mode / tests
    pub fn debug_start(&mut self, kind: GameKind) {
        self.start_game(kind);
    }

    fn to_hub(&mut self) {
        self.game = None;
        self.screen = Screen::Hub;
        self.hub.editing = false;
        self.joy = None;
        self.aim_touch = None;
    }

    fn pause_rect(&self) -> RectF {
        let s = self.s();
        let sz = 46.0 * s;
        RectF::new(self.fb.w as f32 - sz - 10.0, 10.0, sz, sz)
    }

    pub fn frame(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        self.time += dt;
        let inp = self.build_input();
        let w = self.fb.w as f32;
        let h = self.fb.h as f32;

        match self.screen {
            Screen::Hub => {
                let pick = self.hub.update(&inp, w, h, self.touch_mode, &mut self.save, dt.max(0.001));
                if self.save.save_needed {
                    let dir = self.save_dir.clone();
                    self.save.save(&dir);
                    self.save.save_needed = false;
                }
                if let Some(kind) = pick {
                    self.start_game(kind);
                }
                // draw current screen content
                match self.screen {
                    Screen::Hub => {
                        let save = self.save.clone();
                        self.hub.draw(&mut self.fb, &inp, w, h, &save, self.touch_mode);
                    }
                    _ => {
                        let ctx = self.make_ctx();
                        if let Some(g) = self.game.as_mut() {
                            g.draw(&mut self.fb, &ctx);
                        }
                        self.draw_pause_button(&inp);
                    }
                }
            }
            Screen::Playing => {
                let pr = self.pause_rect();
                let pause_clicked = inp.clicked_rect(&pr)
                    || inp.key(KeyCode::Escape)
                    || inp.key_char('P');
                if pause_clicked {
                    self.screen = Screen::Paused;
                } else {
                    let ctx = self.make_ctx();
                    let mut event = GameEvent::None;
                    if let Some(g) = self.game.as_mut() {
                        event = g.update(&inp, &ctx, dt);
                    }
                    match event {
                        GameEvent::Died(score) => {
                            self.go_score = score;
                            self.go_kind = self.game.as_ref().map(|g| g.kind()).unwrap_or(self.go_kind);
                            let ki = self.go_kind.idx();
                            self.go_new_best = score > self.save.best[ki];
                            if self.go_new_best {
                                self.save.best[ki] = score;
                            }
                            let dir = self.save_dir.clone();
                            self.save.save(&dir);
                            self.screen = Screen::GameOver;
                        }
                        GameEvent::Quit => self.to_hub(),
                        GameEvent::None => {}
                    }
                }
                match self.screen {
                    Screen::Playing | Screen::Paused => {
                        let ctx = self.make_ctx();
                        if let Some(g) = self.game.as_mut() {
                            g.draw(&mut self.fb, &ctx);
                        }
                        if self.screen == Screen::Playing {
                            self.draw_pause_button(&inp);
                        } else {
                            self.draw_paused(&inp);
                        }
                    }
                    Screen::GameOver => {
                        let ctx = self.make_ctx();
                        if let Some(g) = self.game.as_mut() {
                            g.draw(&mut self.fb, &ctx);
                        }
                        self.draw_game_over(&inp);
                    }
                    Screen::Hub => {}
                }
            }
            Screen::Paused => {
                let (resume, restart, quit) = self.paused_buttons(&inp);
                if resume || inp.key(KeyCode::Escape) || inp.key(KeyCode::Enter) {
                    self.screen = Screen::Playing;
                } else if restart {
                    let k = self.game.as_ref().map(|g| g.kind()).unwrap_or(self.go_kind);
                    self.start_game(k);
                } else if quit {
                    self.to_hub();
                }
                match self.screen {
                    Screen::Paused => {
                        let ctx = self.make_ctx();
                        if let Some(g) = self.game.as_mut() {
                            g.draw(&mut self.fb, &ctx);
                        }
                        self.draw_paused(&inp);
                    }
                    Screen::Playing => {
                        let ctx = self.make_ctx();
                        if let Some(g) = self.game.as_mut() {
                            g.draw(&mut self.fb, &ctx);
                        }
                        self.draw_pause_button(&inp);
                    }
                    _ => {
                        let ctx = self.make_ctx();
                        if let Some(g) = self.game.as_mut() {
                            g.draw(&mut self.fb, &ctx);
                        }
                    }
                }
            }
            Screen::GameOver => {
                let (again, menu) = self.gameover_buttons(&inp);
                if again || inp.key(KeyCode::Enter) {
                    let k = self.go_kind;
                    self.start_game(k);
                } else if menu || inp.key(KeyCode::Escape) {
                    self.to_hub();
                }
                match self.screen {
                    Screen::GameOver => {
                        let ctx = self.make_ctx();
                        if let Some(g) = self.game.as_mut() {
                            g.draw(&mut self.fb, &ctx);
                        }
                        self.draw_game_over(&inp);
                    }
                    Screen::Playing => {
                        let ctx = self.make_ctx();
                        if let Some(g) = self.game.as_mut() {
                            g.draw(&mut self.fb, &ctx);
                        }
                        self.draw_pause_button(&inp);
                    }
                    _ => {}
                }
            }
        }

        self.pressed.clear();
        self.chars.clear();
        self.just_down.clear();
    }

    fn draw_pause_button(&mut self, inp: &FrameInput) {
        let r = self.pause_rect();
        let s = self.s();
        let hovered = inp.has_mouse && r.contains(inp.mouse_x, inp.mouse_y);
        let accent = self.game.as_ref().map(|g| g.kind().accent()).unwrap_or(0xFF3D_84F2);
        let sc = ((2.0 * s) as i32).clamp(1, 4);
        self.fb.button(r, "II", accent, sc, hovered, false);
    }

    fn overlay_panel(&self) -> RectF {
        let s = self.s();
        let w = self.fb.w as f32;
        let h = self.fb.h as f32;
        let pw = (w * 0.80).min(380.0 * s);
        let ph = 330.0 * s;
        RectF::new((w - pw) * 0.5, (h - ph) * 0.5, pw, ph)
    }

    fn paused_layout(&self, inp: &FrameInput) -> (RectF, RectF, RectF, RectF) {
        let s = self.s();
        let panel = self.overlay_panel();
        let bw = panel.w - 56.0 * s;
        let bh = 52.0 * s;
        let gap = 14.0 * s;
        let top = panel.y + panel.h - 3.0 * bh - 2.0 * gap - 22.0 * s;
        let bx = panel.x + (panel.w - bw) * 0.5;
        let _ = inp;
        (
            panel,
            RectF::new(bx, top, bw, bh),
            RectF::new(bx, top + bh + gap, bw, bh),
            RectF::new(bx, top + 2.0 * (bh + gap), bw, bh),
        )
    }

    fn paused_buttons(&mut self, inp: &FrameInput) -> (bool, bool, bool) {
        let (_, b1, b2, b3) = self.paused_layout(inp);
        (inp.clicked_rect(&b1), inp.clicked_rect(&b2), inp.clicked_rect(&b3))
    }

    fn draw_paused(&mut self, inp: &FrameInput) {
        let s = self.s();
        let w = self.fb.w as f32;
        let h = self.fb.h as f32;
        self.fb.blend_rect(0, 0, w as i32, h as i32, rgba(6, 6, 14, 170));
        let (panel, b1, b2, b3) = self.paused_layout(inp);
        self.fb.panel(panel, (16.0 * s) as i32, rgba(18, 20, 38, 245), rgba(255, 255, 255, 110));
        let tsc = ((3.4 * s) as i32).clamp(2, 6);
        let kind = self.game.as_ref().map(|g| g.kind()).unwrap_or(self.go_kind);
        self.fb.text_centered_shadow("PAUSED", panel.cx() as i32, (panel.y + 26.0 * s) as i32, tsc, WHITE);
        let ssc = ((1.9 * s) as i32).clamp(1, 3);
        self.fb.text_centered(kind.title(), panel.cx() as i32, (panel.y + 26.0 * s + 8.0 * tsc as f32) as i32, ssc, mix(kind.accent(), WHITE, 0.4));
        let bsc = ((2.2 * s) as i32).clamp(1, 4);
        let hov = |r: &RectF| inp.has_mouse && r.contains(inp.mouse_x, inp.mouse_y);
        self.fb.button(b1, "RESUME", 0xFF3D_C97E, bsc, hov(&b1), false);
        self.fb.button(b2, "RESTART", 0xFF3D_84F2, bsc, hov(&b2), false);
        self.fb.button(b3, "QUIT TO MENU", 0xFFE8_4756, bsc, hov(&b3), false);
    }

    fn gameover_layout(&self) -> RectF {
        self.overlay_panel()
    }

    fn gameover_buttons(&mut self, inp: &FrameInput) -> (bool, bool) {
        let s = self.s();
        let panel = self.gameover_layout();
        let bw = panel.w - 56.0 * s;
        let bh = 52.0 * s;
        let gap = 14.0 * s;
        let bx = panel.x + (panel.w - bw) * 0.5;
        let top = panel.y + panel.h - 2.0 * bh - gap - 22.0 * s;
        let b1 = RectF::new(bx, top, bw, bh);
        let b2 = RectF::new(bx, top + bh + gap, bw, bh);
        (inp.clicked_rect(&b1), inp.clicked_rect(&b2))
    }

    fn draw_game_over(&mut self, inp: &FrameInput) {
        let s = self.s();
        let w = self.fb.w as f32;
        let h = self.fb.h as f32;
        self.fb.blend_rect(0, 0, w as i32, h as i32, rgba(8, 4, 10, 175));
        let panel = self.gameover_layout();
        let kind = self.go_kind;
        self.fb.panel(panel, (16.0 * s) as i32, rgba(22, 16, 32, 248), kind.accent());
        let tsc = ((3.6 * s) as i32).clamp(2, 6);
        self.fb.text_centered_shadow("GAME OVER", panel.cx() as i32, (panel.y + 24.0 * s) as i32, tsc, 0xFFFF_8F8F);
        let ssc = ((2.0 * s) as i32).clamp(1, 3);
        self.fb.text_centered(kind.title(), panel.cx() as i32, (panel.y + 24.0 * s + 8.0 * tsc as f32) as i32, ssc, mix(kind.accent(), WHITE, 0.45));
        // score
        let score = crate::games::fmt_num(self.go_score);
        let bsc = ((4.2 * s) as i32).clamp(2, 7);
        let score_y = panel.y + panel.h * 0.38;
        self.fb.text_centered_shadow(&score, panel.cx() as i32, score_y as i32, bsc, mix(kind.accent(), WHITE, 0.5));
        let best = self.save.best[kind.idx()];
        let best_txt = if self.go_new_best {
            format!("NEW BEST! {}", crate::games::fmt_num(best))
        } else {
            format!("BEST {}", crate::games::fmt_num(best))
        };
        let pulse = 1.0 + 0.06 * (self.time * 5.0).sin();
        let chip_sc = ((2.0 * s * pulse) as i32).clamp(1, 4);
        let chip_col = if self.go_new_best { 0xFFFF_D166 } else { rgba(255, 255, 255, 200) };
        self.fb.text_centered_shadow(&best_txt, panel.cx() as i32, (score_y + 9.0 * bsc as f32 * 1.3) as i32, chip_sc, chip_col);
        // buttons
        let bw = panel.w - 56.0 * s;
        let bh = 52.0 * s;
        let gap = 14.0 * s;
        let bx = panel.x + (panel.w - bw) * 0.5;
        let top = panel.y + panel.h - 2.0 * bh - gap - 22.0 * s;
        let b1 = RectF::new(bx, top, bw, bh);
        let b2 = RectF::new(bx, top + bh + gap, bw, bh);
        let btn_sc = ((2.2 * s) as i32).clamp(1, 4);
        let hov = |r: &RectF| inp.has_mouse && r.contains(inp.mouse_x, inp.mouse_y);
        self.fb.button(b1, "PLAY AGAIN", kind.accent(), btn_sc, hov(&b1), false);
        self.fb.button(b2, "MAIN MENU", 0xFF5A627A, btn_sc, hov(&b2), false);
    }
}
