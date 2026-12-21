//! Paper Turf — paper.io style. Leave your turf, draw a trail, return home
//! to claim the enclosed land. If anyone cuts your trail, you are out!

use crate::engine::*;
use crate::games::*;
use crate::{Game, GameCtx, GameEvent, GameKind};

const COLS: i32 = 110;
const ROWS: i32 = 80;
const CELL: f32 = 24.0;
const WORLD_W: f32 = COLS as f32 * CELL;
const WORLD_H: f32 = ROWS as f32 * CELL;
const BOT_COUNT: usize = 5;

fn cidx(cx: i32, cy: i32) -> usize {
    (cy * COLS + cx) as usize
}
fn cell_of(x: f32, y: f32) -> (i32, i32) {
    (
        ((x / CELL).floor() as i32).clamp(0, COLS - 1),
        ((y / CELL).floor() as i32).clamp(0, ROWS - 1),
    )
}
fn cell_center(cx: i32, cy: i32) -> (f32, f32) {
    (cx as f32 * CELL + CELL * 0.5, cy as f32 * CELL + CELL * 0.5)
}

struct Actor {
    name: String,
    color: u32,
    is_player: bool,
    id: u8,
    alive: bool,
    x: f32,
    y: f32,
    angle: f32,
    speed: f32,
    trail: Vec<(i32, i32)>,
    last_cell: (i32, i32),
    walk: f32,
    seed: f32,
    // AI
    ai_mode: u8, // 0 home, 1 going out, 2 returning
    ai_tx: f32,
    ai_ty: f32,
    ai_t: f32,
    respawn_t: f32,
}

pub struct PaperGame {
    rng: Rng,
    cam: Camera,
    actors: Vec<Actor>,
    owners: Vec<u8>,
    counts: Vec<u32>,
    particles: Particles,
    floats: FloatTexts,
    time: f32,
}

impl PaperGame {
    pub fn new(seed: u64, ctx: &GameCtx) -> PaperGame {
        let mut rng = Rng::new(seed);
        let mut owners = vec![0u8; (COLS * ROWS) as usize];
        let mut actors: Vec<Actor> = Vec::new();
        let colors = [0xFFF2_8C28, 0xFFF2_5FA8, 0xFF9B5DE8, 0xFFF2_D13D, 0xFFE8_4756];
        // player at left-center
        let pcell = (16, ROWS / 2);
        actors.push(Self::make_actor(&mut owners, ctx.player_name.clone(), ctx.player_color, true, 1, pcell, 208.0, 1.0));
        for i in 0..BOT_COUNT {
            // scatter bots away from player pocket
            let cell = loop {
                let cx = rng.int((COLS - 20) as usize) as i32 + 10;
                let cy = rng.int((ROWS - 20) as usize) as i32 + 10;
                if (cx - pcell.0).abs() > 28 || (cy - pcell.1).abs() > 22 {
                    break (cx, cy);
                }
            };
            let sp = rng.range(178.0, 212.0);
            actors.push(Self::make_actor(
                &mut owners,
                pick_bot_name(&mut rng),
                colors[i % colors.len()],
                false,
                (i + 2) as u8,
                cell,
                sp,
                rng.f32() * 10.0,
            ));
        }
        let n = actors.len();
        let mut g = PaperGame {
            rng,
            cam: Camera::new(0.0, 0.0, 1.0),
            actors,
            owners,
            counts: vec![0; n],
            particles: Particles::new(),
            floats: FloatTexts::new(),
            time: 0.0,
        };
        let (px, py) = (g.actors[0].x, g.actors[0].y);
        g.cam.x = px;
        g.cam.y = py;
        g.recalc_counts();
        g
    }

    fn make_actor(
        owners: &mut Vec<u8>,
        name: String,
        color: u32,
        is_player: bool,
        id: u8,
        cell: (i32, i32),
        speed: f32,
        seed: f32,
    ) -> Actor {
        // home pocket 9x7
        for dy in -3..=3 {
            for dx in -4..=4 {
                let cx = cell.0 + dx;
                let cy = cell.1 + dy;
                if cx >= 0 && cy >= 0 && cx < COLS && cy < ROWS {
                    owners[cidx(cx, cy)] = id;
                }
            }
        }
        let (x, y) = cell_center(cell.0, cell.1);
        Actor {
            name,
            color,
            is_player,
            id,
            alive: true,
            x,
            y,
            angle: 0.0,
            speed,
            trail: Vec::new(),
            last_cell: cell,
            walk: 0.0,
            seed,
            ai_mode: 0,
            ai_tx: x,
            ai_ty: y,
            ai_t: 0.0,
            respawn_t: 0.0,
        }
    }

    fn recalc_counts(&mut self) {
        for c in self.counts.iter_mut() {
            *c = 0;
        }
        for &o in self.owners.iter() {
            if o > 0 {
                let ai = (o - 1) as usize;
                if ai < self.counts.len() {
                    self.counts[ai] += 1;
                }
            }
        }
    }

    fn percent_bp(&self, actor_idx: usize) -> u32 {
        let total = (COLS * ROWS) as u32;
        self.counts[actor_idx] * 10000 / total.max(1)
    }

    fn capture(&mut self, ai: usize) {
        let id = self.actors[ai].id;
        let trail = std::mem::take(&mut self.actors[ai].trail);
        if trail.is_empty() {
            return;
        }
        for &(cx, cy) in trail.iter() {
            self.owners[cidx(cx, cy)] = id;
        }
        // flood the outside through unclaimed cells
        let n = (COLS * ROWS) as usize;
        let mut visited = vec![false; n];
        let mut stack: Vec<(i32, i32)> = Vec::new();
        for cx in 0..COLS {
            for cy in [0, ROWS - 1] {
                if self.owners[cidx(cx, cy)] == 0 && !visited[cidx(cx, cy)] {
                    visited[cidx(cx, cy)] = true;
                    stack.push((cx, cy));
                }
            }
        }
        for cy in 0..ROWS {
            for cx in [0, COLS - 1] {
                if self.owners[cidx(cx, cy)] == 0 && !visited[cidx(cx, cy)] {
                    visited[cidx(cx, cy)] = true;
                    stack.push((cx, cy));
                }
            }
        }
        while let Some((cx, cy)) = stack.pop() {
            for (nx, ny) in [(cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)] {
                if nx >= 0 && ny >= 0 && nx < COLS && ny < ROWS {
                    let ni = cidx(nx, ny);
                    if self.owners[ni] == 0 && !visited[ni] {
                        visited[ni] = true;
                        stack.push((nx, ny));
                    }
                }
            }
        }
        let mut gained = 0u32;
        for i in 0..n {
            if self.owners[i] == 0 && !visited[i] {
                self.owners[i] = id;
                gained += 1;
            }
        }
        self.recalc_counts();
        let (ax, ay, acol, is_p) = (self.actors[ai].x, self.actors[ai].y, self.actors[ai].color, self.actors[ai].is_player);
        self.particles.burst(ax, ay, acol, 18, 200.0, 0.6, 5.0, &mut self.rng);
        if gained > 12 {
            let bp = self.percent_bp(ai);
            self.floats.add(ax, ay - 34.0, &format!("+{}.{:02}%", bp / 100, bp % 100), mix(acol, WHITE, 0.4), if is_p { 2 } else { 2 });
        }
    }

    fn kill_actor(&mut self, ai: usize) -> u32 {
        // returns score (percent in basis points x100) at moment of death
        let score = self.percent_bp(ai);
        let id = self.actors[ai].id;
        for o in self.owners.iter_mut() {
            if *o == id {
                *o = 0;
            }
        }
        let a = &mut self.actors[ai];
        a.alive = false;
        a.trail.clear();
        a.respawn_t = 3.5;
        let (ax, ay, acol) = (a.x, a.y, a.color);
        self.particles.burst(ax, ay, acol, 36, 320.0, 0.9, 6.0, &mut self.rng);
        self.particles.burst(ax, ay, WHITE, 14, 200.0, 0.6, 4.0, &mut self.rng);
        self.recalc_counts();
        score
    }

    fn respawn_bot(&mut self, ai: usize) {
        let cell = (
            self.rng.int((COLS - 20) as usize) as i32 + 10,
            self.rng.int((ROWS - 20) as usize) as i32 + 10,
        );
        let id = self.actors[ai].id;
        for dy in -3..=3 {
            for dx in -4..=4 {
                let cx = cell.0 + dx;
                let cy = cell.1 + dy;
                if cx >= 0 && cy >= 0 && cx < COLS && cy < ROWS {
                    self.owners[cidx(cx, cy)] = id;
                }
            }
        }
        let (x, y) = cell_center(cell.0, cell.1);
        let a = &mut self.actors[ai];
        a.x = x;
        a.y = y;
        a.last_cell = cell;
        a.trail.clear();
        a.ai_mode = 0;
        a.ai_t = 0.0;
        a.alive = true;
        self.recalc_counts();
    }

    fn own_centroid(&self, ai: usize) -> (f32, f32) {
        let id = self.actors[ai].id;
        let mut sx = 0.0f32;
        let mut sy = 0.0f32;
        let mut n = 0u32;
        let mut i = 0usize;
        while i < self.owners.len() {
            if self.owners[i] == id {
                let cx = (i % COLS as usize) as i32;
                let cy = (i / COLS as usize) as i32;
                let (wx, wy) = cell_center(cx, cy);
                sx += wx;
                sy += wy;
                n += 1;
            }
            i += 37; // sample
        }
        if n == 0 {
            (WORLD_W * 0.5, WORLD_H * 0.5)
        } else {
            (sx / n as f32, sy / n as f32)
        }
    }

    fn bot_steer(&mut self, ai: usize, dt: f32) -> (f32, f32) {
        let (x, y, mode, seed) = {
            let a = &self.actors[ai];
            (a.x, a.y, a.ai_mode, a.seed)
        };
        let mut mode = mode;
        let (mut tx, mut ty) = (self.actors[ai].ai_tx, self.actors[ai].ai_ty);
        self.actors[ai].ai_t += dt;
        let at_target = dist(x, y, tx, ty) < 42.0;
        let timed_out = self.actors[ai].ai_t > 7.0;
        match mode {
            0 => {
                // wander home turf
                if at_target || self.actors[ai].ai_t > 2.2 {
                    // decide: go out for an excursion sometimes
                    if self.rng.f32() < 0.45 {
                        mode = 1;
                        let a = self.rng.f32() * std::f32::consts::TAU;
                        let d = self.rng.range(320.0, 720.0);
                        tx = (x + a.cos() * d).clamp(50.0, WORLD_W - 50.0);
                        ty = (y + a.sin() * d).clamp(50.0, WORLD_H - 50.0);
                    } else {
                        // pick a random own cell as wander target
                        let id = self.actors[ai].id;
                        for _ in 0..12 {
                            let cx = self.rng.int(COLS as usize) as i32;
                            let cy = self.rng.int(ROWS as usize) as i32;
                            if self.owners[cidx(cx, cy)] == id {
                                let (ccx, ccy) = cell_center(cx, cy);
                                tx = ccx;
                                ty = ccy;
                                break;
                            }
                        }
                    }
                    self.actors[ai].ai_t = 0.0;
                }
            }
            1 => {
                if at_target || timed_out {
                    mode = 2;
                    let (cx2, cy2) = self.own_centroid(ai);
                    tx = cx2;
                    ty = cy2;
                    self.actors[ai].ai_t = 0.0;
                }
            }
            _ => {
                // returning: head for centroid
                let (cx2, cy2) = self.own_centroid(ai);
                tx = cx2;
                ty = cy2;
                let cell = cell_of(x, y);
                if self.owners[cidx(cell.0, cell.1)] == self.actors[ai].id {
                    mode = 0;
                    self.actors[ai].ai_t = 0.0;
                }
            }
        }
        // trail danger -> run home now
        let has_trail = !self.actors[ai].trail.is_empty();
        if has_trail && mode == 1 {
            let trail = self.actors[ai].trail.clone();
            let mut danger = false;
            for other in self.actors.iter() {
                if other.id == self.actors[ai].id || !other.alive {
                    continue;
                }
                if dist(x, y, other.x, other.y) < 260.0 {
                    danger = true;
                    break;
                }
                for &(tcx, tcy) in trail.iter().step_by(3) {
                    let (wx, wy) = cell_center(tcx, tcy);
                    if dist(wx, wy, other.x, other.y) < 95.0 {
                        danger = true;
                        break;
                    }
                }
                if danger {
                    break;
                }
            }
            if danger {
                mode = 2;
                let (cx2, cy2) = self.own_centroid(ai);
                tx = cx2;
                ty = cy2;
                self.actors[ai].ai_t = 0.0;
            }
        }
        self.actors[ai].ai_mode = mode;
        self.actors[ai].ai_tx = tx;
        self.actors[ai].ai_ty = ty;
        let dx = tx - x;
        let dy = ty - y;
        let l = (dx * dx + dy * dy).sqrt().max(1.0);
        let wob = (self.time * 1.3 + seed).sin() * 0.12;
        let ang = dy.atan2(dx) + wob;
        (ang.cos(), ang.sin())
    }
}

impl Game for PaperGame {
    fn kind(&self) -> GameKind {
        GameKind::Paper
    }

    fn update(&mut self, inp: &FrameInput, ctx: &GameCtx, dt: f32) -> GameEvent {
        self.time += dt;
        let dt = dt.min(0.05);

        // steer targets
        let mut dirs: Vec<(f32, f32)> = Vec::with_capacity(self.actors.len());
        for i in 0..self.actors.len() {
            if !self.actors[i].alive {
                dirs.push((0.0, 0.0));
                continue;
            }
            if i == 0 {
                let (mx, my) = inp.move_vec();
                let (x, y) = (self.actors[0].x, self.actors[0].y);
                let mut d = (0.0f32, 0.0f32);
                if ctx.joy_active && (inp.joy_x * inp.joy_x + inp.joy_y * inp.joy_y).sqrt() > 0.18 {
                    d = (inp.joy_x, inp.joy_y);
                } else if (mx * mx + my * my).sqrt() > 0.12 {
                    d = (mx, my);
                } else if inp.has_mouse {
                    let (wx, wy) = self.cam.screen_to_world(inp.mouse_x, inp.mouse_y, ctx);
                    if dist(x, y, wx, wy) > 16.0 {
                        let dx = wx - x;
                        let dy = wy - y;
                        let l = (dx * dx + dy * dy).sqrt();
                        d = (dx / l, dy / l);
                    }
                }
                dirs.push(d);
            } else {
                dirs.push(self.bot_steer(i, dt));
            }
        }

        // move + trail/capture bookkeeping
        let mut captures: Vec<usize> = Vec::new();
        for i in 0..self.actors.len() {
            if !self.actors[i].alive {
                self.actors[i].respawn_t -= dt;
                if self.actors[i].respawn_t <= 0.0 && !self.actors[i].is_player {
                    self.respawn_bot(i);
                }
                continue;
            }
            let (dx, dy) = dirs[i];
            let mag = (dx * dx + dy * dy).sqrt();
            let a = &mut self.actors[i];
            if mag > 0.05 {
                let target_ang = dy.atan2(dx);
                if a.is_player {
                    a.angle = target_ang;
                } else {
                    a.angle = turn_toward(a.angle, target_ang, 4.2 * dt);
                }
                let sp = a.speed * if mag > 1.0 { 1.0 } else { mag.max(0.35) };
                a.x = (a.x + a.angle.cos() * sp * dt).clamp(14.0, WORLD_W - 14.0);
                a.y = (a.y + a.angle.sin() * sp * dt).clamp(14.0, WORLD_H - 14.0);
                a.walk += dt * sp * 0.055;
            }
        }
        for i in 0..self.actors.len() {
            if !self.actors[i].alive {
                continue;
            }
            let cell = cell_of(self.actors[i].x, self.actors[i].y);
            if cell != self.actors[i].last_cell {
                let id = self.actors[i].id;
                let owner = self.owners[cidx(cell.0, cell.1)];
                if owner == id {
                    if !self.actors[i].trail.is_empty() {
                        captures.push(i);
                    }
                } else {
                    let a = &mut self.actors[i];
                    if a.trail.last() != Some(&cell) && !a.trail.contains(&cell) {
                        a.trail.push(cell);
                    }
                }
                self.actors[i].last_cell = cell;
            }
        }
        for &i in captures.iter() {
            // trail of captor might have been already captured if double-triggered; capture() guards
            if self.actors[i].alive {
                self.capture(i);
            }
        }

        // trail cuts
        let mut victims: Vec<usize> = Vec::new();
        for vi in 0..self.actors.len() {
            if !self.actors[vi].alive || self.actors[vi].trail.is_empty() {
                continue;
            }
            let trail = self.actors[vi].trail.clone();
            for ai in 0..self.actors.len() {
                if ai == vi || !self.actors[ai].alive {
                    continue;
                }
                let cell = self.actors[ai].last_cell;
                if trail.contains(&cell) {
                    victims.push(vi);
                    break;
                }
            }
        }
        let mut player_score = 0u32;
        let mut player_died = false;
        for &v in victims.iter() {
            if self.actors[v].alive {
                let sc = self.kill_actor(v);
                if v == 0 {
                    player_died = true;
                    player_score = sc;
                }
            }
        }

        self.particles.update(dt);
        self.floats.update(dt);

        let (px, py) = (self.actors[0].x, self.actors[0].y);
        self.cam.follow(px, py, dt, 7.0);
        let tz = (ctx.w / 1050.0).clamp(0.55, 1.25);
        self.cam.zoom += (tz - self.cam.zoom) * (dt * 3.0).clamp(0.0, 1.0);

        if player_died {
            return GameEvent::Died(player_score);
        }
        GameEvent::None
    }

    fn draw(&mut self, fb: &mut FrameBuffer, ctx: &GameCtx) {
        fb.clear(0xFF0E_2C22);
        let cam = self.cam;
        let half_w = cam.half_view_w(ctx);
        let half_h = cam.half_view_h(ctx);
        let cx0 = ((cam.x - half_w) / CELL).floor() as i32;
        let cy0 = ((cam.y - half_h) / CELL).floor() as i32;
        let cx1 = ((cam.x + half_w) / CELL).ceil() as i32;
        let cy1 = ((cam.y + half_h) / CELL).ceil() as i32;
        let cs = CELL * cam.zoom;
        let thick = (2.0 * cam.zoom).max(1.0) as i32;

        // ground + territories
        for cy in cy0..=cy1 {
            if cy < 0 || cy >= ROWS {
                continue;
            }
            for cx in cx0..=cx1 {
                if cx < 0 || cx >= COLS {
                    continue;
                }
                let (sx, sy) = cam.to_screen(cx as f32 * CELL, cy as f32 * CELL, ctx);
                let owner = self.owners[cidx(cx, cy)];
                let checker = ((cx + cy) % 2) == 0;
                let base = if checker { 0xFF14382B } else { 0xFF102E24 };
                fb.fill_rect(sx as i32, sy as i32, cs.ceil() as i32 + 1, cs.ceil() as i32 + 1, base);
                if owner > 0 {
                    let ai = (owner - 1) as usize;
                    let col = self.actors[ai].color;
                    let c = if checker { col } else { shade(col, 0.86) };
                    fb.fill_rect(sx as i32, sy as i32, cs.ceil() as i32 + 1, cs.ceil() as i32 + 1, c);
                    // boundary light
                    let bc = mix(col, WHITE, 0.45);
                    let wpx = cs.ceil() as i32 + 1;
                    if cx == 0 || self.owners[cidx(cx - 1, cy)] != owner {
                        fb.fill_rect(sx as i32, sy as i32, thick, wpx, bc);
                    }
                    if cx == COLS - 1 || self.owners[cidx(cx + 1, cy)] != owner {
                        fb.fill_rect(sx as i32 + wpx - thick, sy as i32, thick, wpx, bc);
                    }
                    if cy == 0 || self.owners[cidx(cx, cy - 1)] != owner {
                        fb.fill_rect(sx as i32, sy as i32, wpx, thick, bc);
                    }
                    if cy == ROWS - 1 || self.owners[cidx(cx, cy + 1)] != owner {
                        fb.fill_rect(sx as i32, sy as i32 + wpx - thick, wpx, thick, bc);
                    }
                }
            }
        }

        // trails
        for a in self.actors.iter() {
            if !a.alive || a.trail.is_empty() {
                continue;
            }
            let pulse = 0.75 + 0.25 * (self.time * 6.0).sin();
            let danger = danger_level(self, a);
            for &(cx, cy) in a.trail.iter() {
                let owner_here = self.owners[cidx(cx, cy)];
                if owner_here == a.id {
                    continue;
                }
                let (sx, sy) = cam.to_screen(cx as f32 * CELL, cy as f32 * CELL, ctx);
                let col = if danger && a.is_player {
                    mix(0xFFE8_4756, WHITE, 0.35 * pulse)
                } else {
                    mix(a.color, WHITE, 0.55 * pulse)
                };
                let inset = cs * 0.16;
                fb.fill_rect_f(sx + inset, sy + inset, cs - inset * 2.0, cs - inset * 2.0, col);
            }
        }

        // actors (bots first, player on top)
        let mut order: Vec<usize> = (0..self.actors.len()).collect();
        order.sort_by_key(|&i| if i == 0 { 1 } else { 0 });
        let name_scale = ((ctx.scale() * 1.8) as i32).max(1);
        for &i in order.iter() {
            let a = &self.actors[i];
            if !a.alive {
                continue;
            }
            let (sx, sy) = cam.to_screen(a.x, a.y, ctx);
            if sx < -60.0 || sy < -60.0 || sx > ctx.w + 60.0 || sy > ctx.h + 60.0 {
                continue;
            }
            let size = 52.0 * cam.zoom;
            fb.fill_circle(sx, sy + size * 0.34, size * 0.30, rgba(0, 0, 0, 100));
            let frame = (a.walk as usize) % 4;
            let moving = a.walk > 0.0;
            let f = if moving { frame } else { 0 };
            if a.is_player {
                let (frames, flip) = hero_frames(a.angle);
                fb.draw_sprite(frames[f % frames.len()], sx, sy, size, WHITE, flip);
            } else {
                let (frames, flip) = bot_frames(a.angle);
                fb.draw_sprite(frames[f % frames.len()], sx, sy, size, WHITE, flip);
            }
            if !a.is_player {
                fb.text_centered_shadow(&a.name, sx as i32, (sy - size * 0.68) as i32, name_scale, rgba(255, 255, 255, 200));
            }
        }

        self.particles.draw(fb, &cam, ctx);
        self.floats.draw(fb, &cam, ctx);

        // danger warning
        if !self.actors[0].trail.is_empty() && danger_level(self, &self.actors[0]) {
            let blink = (self.time * 6.0).fract() < 0.7;
            if blink {
                let sc = ((ctx.scale() * 2.6) as i32).max(2);
                fb.text_centered_shadow("TRAIL IN DANGER!", (ctx.w * 0.5) as i32, (ctx.h * 0.11) as i32, sc, 0xFFFF_6B6B);
            }
        }

        // leaderboard (% x10)
        let mut rows: Vec<(String, u32, bool)> = Vec::new();
        for i in 0..self.actors.len() {
            if self.actors[i].alive {
                rows.push((self.actors[i].name.clone(), self.percent_bp(i) / 10, self.actors[i].is_player));
            }
        }
        rows.sort_by(|a, b| b.1.cmp(&a.1));
        let ls = ((ctx.scale() * 1.8) as i32).max(1);
        draw_leaderboard(fb, &rows, 10, 10, ls, 0xFF2E_C4D7);

        // minimap
        let mw = 118.0 * ctx.scale().max(0.7);
        let mh = mw * (ROWS as f32 / COLS as f32);
        let mx = ctx.w - mw - 10.0;
        let my = 64.0 * ctx.scale() + 8.0;
        fb.panel(RectF::new(mx, my, mw, mh), 8, rgba(8, 18, 14, 210), rgba(255, 255, 255, 70));
        let sx_step = mw / COLS as f32;
        let sy_step = mh / ROWS as f32;
        for cy in 0..ROWS {
            for cx in 0..COLS {
                let o = self.owners[cidx(cx, cy)];
                if o > 0 {
                    let ai = (o - 1) as usize;
                    fb.fill_rect_f(mx + cx as f32 * sx_step, my + cy as f32 * sy_step, sx_step.ceil(), sy_step.ceil(), self.actors[ai].color);
                }
            }
        }
        for a in self.actors.iter() {
            if a.alive {
                fb.fill_circle(mx + a.x / WORLD_W * mw, my + a.y / WORLD_H * mh, if a.is_player { 3.0 } else { 2.0 }, WHITE);
            }
        }

        // percent HUD
        let bp = self.percent_bp(0);
        let big = ((ctx.scale() * 3.2) as i32).max(2);
        let small = ((ctx.scale() * 2.0) as i32).max(1);
        let pct = format!("{}.{:02}%", bp / 100, bp % 100);
        let y = ctx.h as i32 - 14 - 7 * big;
        fb.text_shadow("TERRITORY", 14, y - 7 * small - 4, small, rgba(255, 255, 255, 200));
        fb.text_shadow(&pct, 14, y, big, mix(0xFF2E_C4D7, WHITE, 0.35));

        draw_touch_controls(fb, ctx, "MOVE", 0xFF2E_C4D7);
        fb.vignette(80);
    }
}

// Player trail-danger check (needs &PaperGame, so implemented as free fn).
fn danger_level(g: &PaperGame, victim: &Actor) -> bool {
    if victim.trail.is_empty() {
        return false;
    }
    for other in g.actors.iter() {
        if other.id == victim.id || !other.alive {
            continue;
        }
        for &(tcx, tcy) in victim.trail.iter().step_by(2) {
            let (wx, wy) = cell_center(tcx, tcy);
            if dist(wx, wy, other.x, other.y) < 110.0 {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_ctx() -> GameCtx {
        GameCtx {
            w: 960.0,
            h: 540.0,
            player_name: "TESTER".to_string(),
            player_color: 0xFF3D_84F2,
            touch_mode: false,
            joy_active: false,
            joy_ox: 0.0,
            joy_oy: 0.0,
            joy_kx: 0.0,
            joy_ky: 0.0,
            aim_active: false,
            aim_ox: 0.0,
            aim_oy: 0.0,
            aim_kx: 0.0,
            aim_ky: 0.0,
            time: 0.0,
        }
    }

    #[test]
    fn capture_grows_territory() {
        let ctx = test_ctx();
        let mut g = PaperGame::new(12345, &ctx);
        // freeze bots so the test is deterministic
        for a in g.actors.iter_mut().skip(1) {
            a.alive = false;
            a.respawn_t = 999.0;
        }
        let before = g.counts[0];
        assert!(before > 0);
        let dt = 1.0 / 60.0;
        let run = |g: &mut PaperGame, kx: f32, ky: f32, secs: f32| {
            let steps = (secs / dt) as i32;
            for _ in 0..steps {
                let inp = FrameInput { keys_x: kx, keys_y: ky, ..Default::default() };
                let _ = g.update(&inp, &ctx, dt);
            }
        };
        // go east out of turf, then north, then west back home
        run(&mut g, 1.0, 0.0, 1.4);
        assert!(!g.actors[0].trail.is_empty(), "trail should exist outside turf");
        run(&mut g, 0.0, -1.0, 0.35);
        run(&mut g, -1.0, 0.0, 2.2);
        assert!(
            g.counts[0] > before,
            "capturing a loop should grow territory ({} -> {})",
            before,
            g.counts[0]
        );
        assert!(g.actors[0].trail.is_empty(), "trail consumed by capture");
    }
}
