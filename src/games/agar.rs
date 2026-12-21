//! Blob Arena — agar.io style. Eat pellets, devour smaller blobs, eject mass.

use crate::engine::*;
use crate::games::*;
use crate::sprites_data::SLIME;
use crate::{Game, GameCtx, GameEvent, GameKind};

const HALF: f32 = 1600.0;
const PELLET_TARGET: usize = 520;
const BOT_COUNT: usize = 13;
const VIRUS_COUNT: usize = 16;

fn mass_of(r: f32) -> u32 {
    ((r * r) * 0.0625).round() as u32
}

#[derive(Clone)]
struct Pellet {
    x: f32,
    y: f32,
    color: u32,
    seed: f32,
}

struct Cell {
    name: String,
    color: u32,
    is_player: bool,
    alive: bool,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    r: f32,
    seed: f32,
    eat_t: f32,
    happy_t: f32,
    virus_cd: f32,
    respawn_t: f32,
}

struct Eject {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    r: f32,
    color: u32,
    age: f32,
}

pub struct AgarGame {
    rng: Rng,
    cam: Camera,
    cells: Vec<Cell>,
    pellets: Vec<Pellet>,
    viruses: Vec<(f32, f32)>,
    ejects: Vec<Eject>,
    particles: Particles,
    floats: FloatTexts,
    time: f32,
    best_mass: u32,
}

const PELLET_COLORS: [u32; 10] = [
    0xFFF2_5FA8, 0xFF2E_C4D7, 0xFFF2_D13D, 0xFF3D_C97E, 0xFF9B5DE8, 0xFFF2_8C28, 0xFFE8_4756,
    0xFF3D_84F2, 0xFFFF_8FAB, 0xFF7B_E8C3,
];

impl AgarGame {
    pub fn new(seed: u64, ctx: &GameCtx) -> AgarGame {
        let mut rng = Rng::new(seed);
        let mut cells = Vec::new();
        cells.push(Cell {
            name: ctx.player_name.clone(),
            color: ctx.player_color,
            is_player: true,
            alive: true,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            r: 17.0,
            seed: 3.7,
            eat_t: 0.0,
            happy_t: 0.0,
            virus_cd: 0.0,
            respawn_t: 0.0,
        });
        for _ in 0..BOT_COUNT {
            let (x, y) = loop {
                let x = rng.range(-HALF * 0.9, HALF * 0.9);
                let y = rng.range(-HALF * 0.9, HALF * 0.9);
                if dist(x, y, 0.0, 0.0) > 420.0 {
                    break (x, y);
                }
            };
            cells.push(Cell {
                name: pick_bot_name(&mut rng),
                color: PELLET_COLORS[rng.int(PELLET_COLORS.len())],
                is_player: false,
                alive: true,
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                r: rng.range(14.0, 30.0),
                seed: rng.f32() * 10.0,
                eat_t: 0.0,
                happy_t: 0.0,
                virus_cd: 0.0,
                respawn_t: 0.0,
            });
        }
        let mut pellets = Vec::with_capacity(PELLET_TARGET);
        for _ in 0..PELLET_TARGET {
            pellets.push(Self::make_pellet(&mut rng, None));
        }
        let mut viruses = Vec::new();
        for _ in 0..VIRUS_COUNT {
            viruses.push((rng.range(-HALF + 80.0, HALF - 80.0), rng.range(-HALF + 80.0, HALF - 80.0)));
        }
        AgarGame {
            rng,
            cam: Camera::new(0.0, 0.0, 1.1),
            cells,
            pellets,
            viruses,
            ejects: Vec::new(),
            particles: Particles::new(),
            floats: FloatTexts::new(),
            time: 0.0,
            best_mass: mass_of(17.0),
        }
    }

    fn make_pellet(rng: &mut Rng, color: Option<u32>) -> Pellet {
        Pellet {
            x: rng.range(-HALF + 30.0, HALF - 30.0),
            y: rng.range(-HALF + 30.0, HALF - 30.0),
            color: color.unwrap_or(PELLET_COLORS[rng.int(PELLET_COLORS.len())]),
            seed: rng.f32() * 10.0,
        }
    }

    fn speed_of(r: f32) -> f32 {
        (315.0 * (20.0 / (r + 14.0)).powf(0.55)).clamp(65.0, 300.0)
    }

    fn bot_dir(&self, idx: usize) -> (f32, f32) {
        let c = &self.cells[idx];
        let (x, y, r) = (c.x, c.y, c.r);
        let mut tx = x + (self.time * 0.4 + c.seed).cos() * 300.0;
        let mut ty = y + (self.time * 0.33 + c.seed * 2.0).sin() * 300.0;
        // nearest pellet
        let mut bd = 650.0;
        for p in self.pellets.iter() {
            let d = dist(x, y, p.x, p.y);
            if d < bd {
                bd = d;
                tx = p.x;
                ty = p.y;
            }
        }
        // flee bigger, chase smaller
        for (j, o) in self.cells.iter().enumerate() {
            if j == idx || !o.alive {
                continue;
            }
            let d = dist(x, y, o.x, o.y);
            if o.r > r * 1.12 && d < o.r + 230.0 {
                tx = x - (o.x - x);
                ty = y - (o.y - y);
            } else if o.r < r * 0.88 && d < 420.0 && r > o.r * 1.15 {
                tx = o.x + o.vx * 0.35;
                ty = o.y + o.vy * 0.35;
            }
        }
        // avoid viruses when big
        if r > 34.0 {
            for &(vx, vy) in self.viruses.iter() {
                if dist(x, y, vx, vy) < r + 90.0 {
                    tx = x - (vx - x) * 2.0;
                    ty = y - (vy - y) * 2.0;
                }
            }
        }
        // steer inside world
        if tx < -HALF + 60.0 { tx = -HALF + 60.0; }
        if tx > HALF - 60.0 { tx = HALF - 60.0; }
        if ty < -HALF + 60.0 { ty = -HALF + 60.0; }
        if ty > HALF - 60.0 { ty = HALF - 60.0; }
        let dx = tx - x;
        let dy = ty - y;
        let l = (dx * dx + dy * dy).sqrt().max(1.0);
        (dx / l, dy / l)
    }
}

impl Game for AgarGame {
    fn kind(&self) -> GameKind {
        GameKind::Agar
    }

    fn update(&mut self, inp: &FrameInput, ctx: &GameCtx, dt: f32) -> GameEvent {
        self.time += dt;
        let dt = dt.min(0.05);

        // player direction
        let (pdx, pdy) = {
            let (mx, my) = inp.move_vec();
            if ctx.joy_active && (inp.joy_x * inp.joy_x + inp.joy_y * inp.joy_y).sqrt() > 0.2 {
                (inp.joy_x, inp.joy_y)
            } else if (mx * mx + my * my).sqrt() > 0.12 {
                (mx, my)
            } else if inp.has_mouse {
                let (wx, wy) = self.cam.screen_to_world(inp.mouse_x, inp.mouse_y, ctx);
                let p = &self.cells[0];
                let dx = wx - p.x;
                let dy = wy - p.y;
                let l = (dx * dx + dy * dy).sqrt();
                if l > 6.0 { (dx / l, dy / l) } else { (0.0, 0.0) }
            } else {
                (0.0, 0.0)
            }
        };

        // eject (space, or right-side tap on touch)
        let eject_now = inp.key(KeyCode::Space)
            || (ctx.touch_mode && inp.just_down.iter().any(|&(x, _)| x > ctx.w * 0.45));
        if eject_now && self.cells[0].alive && self.cells[0].r > 24.0 {
            let (mut dx, mut dy) = (pdx, pdy);
            if dx == 0.0 && dy == 0.0 {
                dx = 1.0;
            }
            let l = (dx * dx + dy * dy).sqrt();
            dx /= l;
            dy /= l;
            let p = &mut self.cells[0];
            let old_r2 = p.r * p.r;
            p.r = (old_r2 * 0.90).sqrt();
            let ex = p.x - dx * (p.r + 8.0);
            let ey = p.y - dy * (p.r + 8.0);
            let col = p.color;
            self.ejects.push(Eject { x: ex, y: ey, vx: -dx * 520.0, vy: -dy * 520.0, r: 8.0, color: col, age: 0.0 });
            self.particles.burst(ex, ey, col, 6, 120.0, 0.3, 4.0, &mut self.rng);
        }

        // move cells
        let dirs: Vec<(f32, f32)> = {
            let mut v = Vec::with_capacity(self.cells.len());
            for i in 0..self.cells.len() {
                if i == 0 {
                    v.push((pdx, pdy));
                } else if self.cells[i].alive {
                    v.push(self.bot_dir(i));
                } else {
                    v.push((0.0, 0.0));
                }
            }
            v
        };
        for i in 0..self.cells.len() {
            let c = &mut self.cells[i];
            if !c.alive {
                c.respawn_t -= dt;
                if c.respawn_t <= 0.0 && !c.is_player {
                    c.x = self.rng.range(-HALF * 0.85, HALF * 0.85);
                    c.y = self.rng.range(-HALF * 0.85, HALF * 0.85);
                    c.r = self.rng.range(14.0, 22.0);
                    c.vx = 0.0;
                    c.vy = 0.0;
                    c.alive = true;
                }
                continue;
            }
            let (dx, dy) = dirs[i];
            let sp = Self::speed_of(c.r);
            let accel = 1.0 - (-dt * 5.5).exp();
            c.vx += (dx * sp - c.vx) * accel;
            c.vy += (dy * sp - c.vy) * accel;
            c.x = (c.x + c.vx * dt).clamp(-HALF + c.r, HALF - c.r);
            c.y = (c.y + c.vy * dt).clamp(-HALF + c.r, HALF - c.r);
            c.eat_t = (c.eat_t - dt).max(0.0);
            c.happy_t = (c.happy_t - dt).max(0.0);
            c.virus_cd = (c.virus_cd - dt).max(0.0);
        }

        // ejects physics + merge back
        let mut ei = 0;
        let mut merged: Vec<usize> = Vec::new();
        while ei < self.ejects.len() {
            let e = &mut self.ejects[ei];
            e.age += dt;
            let drag = 2.6;
            e.vx *= (-dt * drag).exp();
            e.vy *= (-dt * drag).exp();
            e.x = (e.x + e.vx * dt).clamp(-HALF + e.r, HALF - e.r);
            e.y = (e.y + e.vy * dt).clamp(-HALF + e.r, HALF - e.r);
            // eat pellets
            let ex = e.x;
            let ey = e.y;
            let mut ate_r = e.r;
            let mut eaten_idx: Vec<usize> = Vec::new();
            for (pi, p) in self.pellets.iter().enumerate() {
                if dist(ex, ey, p.x, p.y) < ate_r + 5.0 {
                    eaten_idx.push(pi);
                    ate_r = (ate_r * ate_r + 7.0).sqrt();
                }
            }
            self.ejects[ei].r = ate_r;
            eaten_idx.sort_unstable_by(|a, b| b.cmp(a));
            for pi in eaten_idx {
                self.pellets.swap_remove(pi);
            }
            ei += 1;
        }
        // merge ejects into player when touching after 0.5s
        let mut keep: Vec<Eject> = Vec::new();
        for e in self.ejects.drain(..) {
            let p = &self.cells[0];
            if e.age > 0.5 && p.alive && dist(e.x, e.y, p.x, p.y) < p.r + e.r * 0.4 {
                let pr = (p.r * p.r + e.r * e.r).sqrt();
                self.cells[0].r = pr;
                self.particles.burst(e.x, e.y, e.color, 8, 140.0, 0.35, 4.0, &mut self.rng);
            } else {
                keep.push(e);
            }
        }
        self.ejects = keep;
        while self.pellets.len() < PELLET_TARGET {
            let p = Self::make_pellet(&mut self.rng, None);
            self.pellets.push(p);
        }

        // eat pellets
        let mut pi = 0;
        while pi < self.pellets.len() {
            let pellet = self.pellets[pi].clone();
            let mut eaten_by: Option<usize> = None;
            for i in 0..self.cells.len() {
                let c = &self.cells[i];
                if c.alive && dist(c.x, c.y, pellet.x, pellet.y) < c.r {
                    eaten_by = Some(i);
                    break;
                }
            }
            if let Some(i) = eaten_by {
                let c = &mut self.cells[i];
                c.r = (c.r * c.r + 9.0).sqrt();
                c.eat_t = 0.22;
                if c.is_player {
                    self.best_mass = self.best_mass.max(mass_of(c.r));
                    if mass_of(c.r) % 7 == 0 {
                        self.particles.spawn(pellet.x, pellet.y, 0.0, -40.0, 0.3, pellet.color, 4.0, &mut self.rng);
                    }
                }
                self.pellets.swap_remove(pi);
                continue;
            }
            pi += 1;
        }

        // viruses vs cells
        for i in 0..self.cells.len() {
            if !self.cells[i].alive || self.cells[i].virus_cd > 0.0 || self.cells[i].r < 36.0 {
                continue;
            }
            for &(vx, vy) in self.viruses.iter() {
                let c = &self.cells[i];
                if dist(c.x, c.y, vx, vy) < c.r + 16.0 {
                    let is_p = c.is_player;
                    let col = c.color;
                    let (cx, cy) = (c.x, c.y);
                    let c2 = &mut self.cells[i];
                    c2.r = (c2.r * 0.74).max(15.0);
                    c2.virus_cd = 1.0;
                    self.particles.burst(cx, cy, 0xFF3D_C97E, 22, 260.0, 0.6, 5.0, &mut self.rng);
                    for _ in 0..5 {
                        let p = Pellet {
                            x: cx + self.rng.range(-60.0, 60.0),
                            y: cy + self.rng.range(-60.0, 60.0),
                            color: col,
                            seed: self.rng.f32() * 10.0,
                        };
                        self.pellets.push(p);
                    }
                    if is_p {
                        self.floats.add(cx, cy - c2.r - 10.0, "POP! VIRUS!", 0xFF3D_C97E, 2);
                    }
                    break;
                }
            }
        }

        // cells eat cells
        let mut deaths: Vec<usize> = Vec::new();
        for i in 0..self.cells.len() {
            if !self.cells[i].alive {
                continue;
            }
            for j in 0..self.cells.len() {
                if i == j || !self.cells[j].alive {
                    continue;
                }
                let (big_i, small_j) = (self.cells[i].r, self.cells[j].r);
                if big_i > small_j * 1.12 {
                    let (bx, by) = (self.cells[i].x, self.cells[i].y);
                    let (sx, sy) = (self.cells[j].x, self.cells[j].y);
                    if dist(bx, by, sx, sy) < big_i - small_j * 0.25 {
                        deaths.push(j);
                    }
                }
            }
        }
        let mut player_died = false;
        for &j in deaths.iter() {
            if self.cells[j].is_player {
                player_died = true;
            }
            // find eater = biggest other alive cell overlapping victim
            let (sx, sy, sr, scol) = {
                let c = &self.cells[j];
                (c.x, c.y, c.r, c.color)
            };
            let mut eater: Option<usize> = None;
            for i in 0..self.cells.len() {
                if i == j || !self.cells[i].alive {
                    continue;
                }
                let c = &self.cells[i];
                if c.r > sr * 1.12 && dist(c.x, c.y, sx, sy) < c.r - sr * 0.25 {
                    eater = Some(i);
                    break;
                }
            }
            if let Some(i) = eater {
                let c = &mut self.cells[i];
                c.r = (c.r * c.r + sr * sr * 0.88).sqrt();
                c.happy_t = 0.9;
                c.eat_t = 0.4;
                if c.is_player {
                    self.best_mass = self.best_mass.max(mass_of(c.r));
                    self.particles.burst(sx, sy, scol, 30, 300.0, 0.8, 6.0, &mut self.rng);
                    self.floats.add(sx, sy - sr - 12.0, "DEVOURED!", mix(c.color, WHITE, 0.5), 2);
                }
            }
            let c = &mut self.cells[j];
            c.alive = false;
            c.respawn_t = 2.0;
            self.particles.burst(sx, sy, scol, 24, 280.0, 0.7, 6.0, &mut self.rng);
        }

        self.particles.update(dt);
        self.floats.update(dt);

        // camera
        let (px, py, pr) = (self.cells[0].x, self.cells[0].y, self.cells[0].r);
        self.cam.follow(px, py, dt, 6.0);
        let tz = ((27.0 / (pr + 9.0)).sqrt() * 1.18).clamp(0.30, 1.45);
        self.cam.zoom += (tz - self.cam.zoom) * (dt * 3.5).clamp(0.0, 1.0);

        if player_died {
            return GameEvent::Died(self.best_mass);
        }
        GameEvent::None
    }

    fn draw(&mut self, fb: &mut FrameBuffer, ctx: &GameCtx) {
        fb.vertical_gradient(0, 0, ctx.w as i32, ctx.h as i32, 0xFF1D1438, 0xFF100B24);
        let cam = self.cam;
        // grid
        let half_w = cam.half_view_w(ctx);
        let half_h = cam.half_view_h(ctx);
        let cell = 130.0f32;
        let gx0 = ((cam.x - half_w) / cell).floor() * cell;
        let gy0 = ((cam.y - half_h) / cell).floor() * cell;
        let grid_col = rgba(180, 150, 255, 24);
        let mut gx = gx0;
        while gx <= cam.x + half_w {
            let (sx, _) = cam.to_screen(gx, cam.y, ctx);
            fb.line(sx as i32, -2, sx as i32, ctx.h as i32 + 2, grid_col, 1);
            gx += cell;
        }
        let mut gy = gy0;
        while gy <= cam.y + half_h {
            let (_, sy) = cam.to_screen(cam.x, gy, ctx);
            fb.line(-2, sy as i32, ctx.w as i32 + 2, sy as i32, grid_col, 1);
            gy += cell;
        }
        // border
        let corners = [(-HALF, -HALF), (HALF, -HALF), (HALF, HALF), (-HALF, HALF)];
        for i in 0..4 {
            let (x0, y0) = corners[i];
            let (x1, y1) = corners[(i + 1) % 4];
            let (sx0, sy0) = cam.to_screen(x0, y0, ctx);
            let (sx1, sy1) = cam.to_screen(x1, y1, ctx);
            fb.line_f(sx0, sy0, sx1, sy1, rgba(232, 71, 86, 170), (6.0 * cam.zoom).max(2.0) as i32);
        }

        // pellets
        for p in self.pellets.iter() {
            let (sx, sy) = cam.to_screen(p.x, p.y, ctx);
            if sx < -12.0 || sy < -12.0 || sx > ctx.w + 12.0 || sy > ctx.h + 12.0 {
                continue;
            }
            let r = (4.6 * cam.zoom).max(1.4);
            let wob = 1.0 + 0.14 * (self.time * 2.5 + p.seed).sin();
            fb.fill_circle(sx, sy, r * wob * 1.7, rgba(red(p.color), green(p.color), blue(p.color), 55));
            fb.fill_circle(sx, sy, r * wob, p.color);
        }

        // viruses
        for &(vx, vy) in self.viruses.iter() {
            let (sx, sy) = cam.to_screen(vx, vy, ctx);
            if sx < -70.0 || sy < -70.0 || sx > ctx.w + 70.0 || sy > ctx.h + 70.0 {
                continue;
            }
            let vr = 27.0 * cam.zoom;
            let pulse = 1.0 + 0.05 * (self.time * 2.0 + vx * 0.01).sin();
            // spikes
            for k in 0..10 {
                let a = k as f32 * std::f32::consts::TAU / 10.0 + self.time * 0.25;
                let x0 = sx + a.cos() * vr * 0.8;
                let y0 = sy + a.sin() * vr * 0.8;
                let x1 = sx + a.cos() * vr * 1.3 * pulse;
                let y1 = sy + a.sin() * vr * 1.3 * pulse;
                fb.line_f(x0, y0, x1, y1, 0xFF2E_9E5B, (4.0 * cam.zoom).max(1.5) as i32);
                fb.fill_circle(x1, y1, (4.5 * cam.zoom).max(1.5), 0xFF3D_C97E);
            }
            fb.fill_circle(sx, sy, vr * pulse, 0xFF3D_C97E);
            fb.fill_circle(sx, sy, vr * 0.72 * pulse, 0xFF57_D98A);
            fb.fill_circle(sx - vr * 0.25, sy - vr * 0.3, vr * 0.3, rgba(255, 255, 255, 90));
        }

        // cells sorted by radius (big on top), player last
        let mut order: Vec<usize> = (0..self.cells.len()).collect();
        order.sort_by(|&a, &b| {
            let ka = if a == 0 { f32::MAX } else { self.cells[a].r };
            let kb = if b == 0 { f32::MAX } else { self.cells[b].r };
            ka.partial_cmp(&kb).unwrap_or(std::cmp::Ordering::Equal)
        });
        for &idx in order.iter() {
            let c = &self.cells[idx];
            if !c.alive {
                continue;
            }
            let (sx, sy) = cam.to_screen(c.x, c.y, ctx);
            let sr = c.r * cam.zoom;
            if sx < -sr - 60.0 || sy < -sr - 60.0 || sx > ctx.w + sr + 60.0 || sy > ctx.h + sr + 60.0 {
                continue;
            }
            // shadow + body
            fb.fill_circle(sx, sy + sr * 0.14, sr * 1.02, rgba(0, 0, 0, 90));
            fb.fill_circle(sx, sy, sr, shade(c.color, 0.62));
            fb.fill_circle(sx, sy, sr * 0.96, c.color);
            // slime sprite frame
            let frame = if c.happy_t > 0.0 {
                3
            } else if c.eat_t > 0.0 {
                2
            } else if (self.time + c.seed) % 3.7 < 0.14 {
                1
            } else {
                0
            };
            let tint = mix(c.color, WHITE, 0.22);
            fb.draw_sprite(SLIME[frame], sx, sy, sr * 1.86, tint, false);
            // player marker ring
            if c.is_player {
                let puls = 1.0 + 0.04 * (self.time * 4.0).sin();
                fb.circle_outline(sx, sy, sr * 1.12 * puls, (2.5 * ctx.scale()).max(1.5), rgba(255, 255, 255, 190));
            }
            // name + mass
            if sr > 22.0 {
                let mut sc = ((sr * 0.42) / 7.0).ceil() as i32;
                sc = sc.clamp(1, 5);
                while sc > 1 && FrameBuffer::text_width(&c.name, sc) as f32 > sr * 1.75 {
                    sc -= 1;
                }
                let ty = sy - (7 * sc) as f32 * 0.5 - sr * 0.08;
                let name_col = if sr > 40.0 || c.is_player { WHITE } else { rgba(255, 255, 255, 230) };
                fb.text_centered_shadow(&c.name, sx as i32, ty as i32, sc, name_col);
                if sr > 55.0 {
                    let ms = (sc - 1).max(1);
                    fb.text_centered(
                        &format!("{}", mass_of(c.r)),
                        sx as i32,
                        (ty + 7.0 * sc as f32 * 0.9) as i32,
                        ms,
                        rgba(255, 255, 255, 200),
                    );
                }
            }
        }

        // ejects
        for e in self.ejects.iter() {
            let (sx, sy) = cam.to_screen(e.x, e.y, ctx);
            let sr = e.r * cam.zoom;
            fb.fill_circle(sx, sy, sr, shade(e.color, 0.7));
            fb.draw_sprite(SLIME[0], sx, sy, sr * 1.7, mix(e.color, WHITE, 0.25), false);
        }

        self.particles.draw(fb, &cam, ctx);
        self.floats.draw(fb, &cam, ctx);

        let mut rows: Vec<(String, u32, bool)> = self
            .cells
            .iter()
            .filter(|c| c.alive)
            .map(|c| (c.name.clone(), mass_of(c.r), c.is_player))
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1));
        rows.truncate(5);
        let ls = ((ctx.scale() * 1.8) as i32).max(1);
        draw_leaderboard(fb, &rows, 10, 10, ls, 0xFFF2_5FA8);

        draw_score_hud(fb, mass_of(self.cells[0].r), "MASS", ctx, 0xFFF2_5FA8);
        draw_touch_controls(fb, ctx, "EJECT", 0xFFF2_5FA8);
        fb.vignette(85);
    }
}
