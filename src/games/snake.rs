//! Snake Arena — slither.io style. Eat orbs, grow, boost, avoid other snakes.

use crate::engine::*;
use crate::games::*;
use crate::sprites_data::SNAKE_HEAD;
use crate::{Game, GameCtx, GameEvent, GameKind};

const HALF: f32 = 2100.0; // world is 4200x4200 centered on 0,0
const ORB_TARGET: usize = 650;
const BOT_COUNT: usize = 11;

#[derive(Clone)]
struct Orb {
    x: f32,
    y: f32,
    color: u32,
    r: f32,
    val: f32,
    seed: f32,
}

struct SnakeEnt {
    name: String,
    color: u32,
    is_player: bool,
    alive: bool,
    hx: f32,
    hy: f32,
    angle: f32,
    trail: Vec<(f32, f32)>,
    mass: f32,
    boosting: bool,
    drop_t: f32,
    seed: f32,
    respawn_t: f32,
}

impl SnakeEnt {
    fn radius(&self) -> f32 {
        (9.0 + self.mass.sqrt() * 1.55).clamp(10.0, 64.0)
    }
    fn desired(&self) -> usize {
        (14.0 + self.mass * 0.14).clamp(14.0, 200.0) as usize
    }
}

pub struct SnakeGame {
    rng: Rng,
    cam: Camera,
    snakes: Vec<SnakeEnt>,
    orbs: Vec<Orb>,
    particles: Particles,
    floats: FloatTexts,
    time: f32,
    eat_count: u32,
    player_best_mass: f32,
}

const ORB_COLORS: [u32; 8] = [
    0xFFF2_5FA8, 0xFF2E_C4D7, 0xFFF2_D13D, 0xFF3D_C97E, 0xFF9B5DE8, 0xFFF2_8C28, 0xFFE8_4756,
    0xFF3D_84F2,
];

impl SnakeGame {
    pub fn new(seed: u64, ctx: &GameCtx) -> SnakeGame {
        let mut rng = Rng::new(seed);
        let mut snakes = Vec::new();
        snakes.push(SnakeEnt {
            name: ctx.player_name.clone(),
            color: ctx.player_color,
            is_player: true,
            alive: true,
            hx: 0.0,
            hy: 0.0,
            angle: -1.2,
            trail: vec![(0.0, 0.0)],
            mass: 10.0,
            boosting: false,
            drop_t: 0.0,
            seed: 0.0,
            respawn_t: 0.0,
        });
        for i in 0..BOT_COUNT {
            let a = rng.f32() * std::f32::consts::TAU;
            let d = rng.range(500.0, HALF * 0.8);
            let x = a.cos() * d;
            let y = a.sin() * d;
            snakes.push(SnakeEnt {
                name: pick_bot_name(&mut rng),
                color: ORB_COLORS[rng.int(ORB_COLORS.len())],
                is_player: false,
                alive: true,
                hx: x,
                hy: y,
                angle: rng.f32() * std::f32::consts::TAU,
                trail: vec![(x, y)],
                mass: rng.range(10.0, 90.0),
                boosting: false,
                drop_t: 0.0,
                seed: rng.f32() * 100.0,
                respawn_t: 0.0,
            });
            let _ = i;
        }
        // pre-fill player trail behind spawn so it looks long immediately
        let p0 = &mut snakes[0];
        let ang = p0.angle;
        for i in 1..16 {
            let d = i as f32 * 9.0;
            p0.trail.push((-ang.cos() * d, -ang.sin() * d));
        }
        let mut orbs = Vec::with_capacity(ORB_TARGET);
        for _ in 0..ORB_TARGET {
            orbs.push(Self::make_orb(&mut rng, None));
        }
        SnakeGame {
            rng,
            cam: Camera::new(0.0, 0.0, 1.0),
            snakes,
            orbs,
            particles: Particles::new(),
            floats: FloatTexts::new(),
            time: 0.0,
            eat_count: 0,
            player_best_mass: 10.0,
        }
    }

    fn make_orb(rng: &mut Rng, color: Option<u32>) -> Orb {
        Orb {
            x: rng.range(-HALF, HALF),
            y: rng.range(-HALF, HALF),
            color: color.unwrap_or(ORB_COLORS[rng.int(ORB_COLORS.len())]),
            r: rng.range(3.5, 6.5),
            val: rng.range(1.0, 2.6),
            seed: rng.f32() * 10.0,
        }
    }

    fn player(&mut self) -> &mut SnakeEnt {
        &mut self.snakes[0]
    }

    fn bot_ai(
        &mut self,
        idx: usize,
        dt: f32,
    ) -> (f32, bool) {
        let (hx, hy, angle, seed, mass) = {
            let s = &self.snakes[idx];
            (s.hx, s.hy, s.angle, s.seed, s.mass)
        };
        let mut target = angle + (self.time * 0.6 + seed).sin() * 0.8;
        let mut boost = false;
        // seek nearest orb
        let mut best_d = 700.0f32;
        let mut best: Option<(f32, f32)> = None;
        for o in self.orbs.iter() {
            let d = dist(hx, hy, o.x, o.y);
            if d < best_d {
                best_d = d;
                best = Some((o.x, o.y));
            }
        }
        if let Some((ox, oy)) = best {
            target = (oy - hy).atan2(ox - hx);
            if best_d < 130.0 && mass > 60.0 {
                boost = true;
            }
        }
        // walls: head to center
        if hx.abs() > HALF - 320.0 || hy.abs() > HALF - 320.0 {
            target = (0.0f32 - hy).atan2(0.0f32 - hx);
        }
        // avoid other snakes' bodies: probe two points ahead
        let ahead = 78.0;
        let probes = [
            (hx + (angle - 0.5).cos() * ahead, hy + (angle - 0.5).sin() * ahead),
            (hx + (angle + 0.5).cos() * ahead, hy + (angle + 0.5).sin() * ahead),
            (hx + angle.cos() * ahead * 1.5, hy + angle.sin() * ahead * 1.5),
        ];
        let avoid_r = 90.0 + mass.sqrt() * 2.0;
        for (j, other) in self.snakes.iter().enumerate() {
            if j == idx || !other.alive {
                continue;
            }
            let orad = other.radius();
            let mut danger: Option<(f32, f32)> = None;
            let step = 2usize.max(other.trail.len() / 40);
            let mut k = 0;
            while k < other.trail.len() {
                let (tx, ty) = other.trail[k];
                for &(px, py) in probes.iter() {
                    if dist(px, py, tx, ty) < orad + avoid_r * 0.35 {
                        danger = Some((tx, ty));
                        break;
                    }
                }
                if danger.is_some() {
                    break;
                }
                k += step;
            }
            if let Some((dx2, dy2)) = danger {
                // steer away, prefer side away from danger point
                let away = (hy - dy2).atan2(hx - dx2);
                let side = if angle_diff(angle, away) > 0.0 { 1.0 } else { -1.0 };
                target = angle + side * 1.5;
                boost = false;
            }
        }
        let _ = dt;
        (target, boost)
    }

    fn kill_snake(&mut self, idx: usize) {
        let s = &mut self.snakes[idx];
        if !s.alive {
            return;
        }
        s.alive = false;
        s.respawn_t = 2.5;
        let hx = s.hx;
        let hy = s.hy;
        let col = s.color;
        let trail = s.trail.clone();
        let is_player = s.is_player;
        self.particles.burst(hx, hy, col, 42, 340.0, 0.9, 6.0, &mut self.rng);
        self.particles.burst(hx, hy, WHITE, 18, 200.0, 0.6, 4.0, &mut self.rng);
        if is_player {
            self.floats.add(hx, hy - 30.0, "WRECKED!", 0xFFE8_4756, 3);
        } else {
            self.floats.add(hx, hy - 26.0, "ELIMINATED!", col, 2);
            // death feast: drop orbs along body
            let mut k = 0;
            while k < trail.len() {
                let (tx, ty) = trail[k];
                let mut o = Self::make_orb(&mut self.rng, Some(col));
                o.x = tx + self.rng.range(-14.0, 14.0);
                o.y = ty + self.rng.range(-14.0, 14.0);
                o.val = 2.2;
                self.orbs.push(o);
                k += 2;
            }
        }
    }
}

impl Game for SnakeGame {
    fn kind(&self) -> GameKind {
        GameKind::Snake
    }

    fn update(&mut self, inp: &FrameInput, ctx: &GameCtx, dt: f32) -> GameEvent {
        self.time += dt;
        let dt = dt.min(0.05);

        // --- steering targets ---
        let mut targets: Vec<(f32, bool)> = vec![(0.0, false); self.snakes.len()];
        for i in 0..self.snakes.len() {
            let alive = self.snakes[i].alive;
            if !alive {
                continue;
            }
            if i == 0 {
                let (hx, hy, angle) = (self.snakes[0].hx, self.snakes[0].hy, self.snakes[0].angle);
                let (mx, my) = inp.move_vec();
                let mut t = angle;
                let mut have = false;
                if ctx.joy_active && (inp.joy_x * inp.joy_x + inp.joy_y * inp.joy_y).sqrt() > 0.22 {
                    t = inp.joy_y.atan2(inp.joy_x);
                    have = true;
                } else if (mx * mx + my * my).sqrt() > 0.15 {
                    t = my.atan2(mx);
                    have = true;
                } else if inp.has_mouse {
                    let (wx, wy) = self.cam.screen_to_world(inp.mouse_x, inp.mouse_y, ctx);
                    if dist(hx, hy, wx, wy) > 14.0 {
                        t = (wy - hy).atan2(wx - hx);
                        have = true;
                    }
                }
                let _ = have;
                let boost = inp.act_down && self.snakes[0].mass > 26.0;
                targets[i] = (t, boost);
            } else {
                targets[i] = self.bot_ai(i, dt);
            }
        }

        // --- move snakes ---
        for i in 0..self.snakes.len() {
            let (target, want_boost) = targets[i];
            let mut died_by_wall_bounce = false;
            {
                let s = &mut self.snakes[i];
                if !s.alive {
                    s.respawn_t -= dt;
                    if s.respawn_t <= 0.0 && !s.is_player {
                        let a = self.rng.f32() * std::f32::consts::TAU;
                        s.hx = a.cos() * HALF * 0.75;
                        s.hy = a.sin() * HALF * 0.75;
                        s.angle = (-s.hy).atan2(-s.hx);
                        s.mass = 8.0;
                        s.trail.clear();
                        s.trail.push((s.hx, s.hy));
                        s.alive = true;
                    }
                    continue;
                }
                let rad = s.radius();
                let turn_rate = 3.4 * (16.0 / (rad + 7.0)).clamp(0.32, 1.1);
                // do not allow instant 180s for big snakes
                s.angle = turn_toward(s.angle, target, turn_rate * dt);
                s.boosting = want_boost && s.mass > 24.0;
                let mut speed = 172.0 * (22.0 / (rad + 10.0)).clamp(0.52, 1.18);
                if s.boosting {
                    speed *= 1.85;
                }
                s.hx += s.angle.cos() * speed * dt;
                s.hy += s.angle.sin() * speed * dt;
                // soft bounce at world edge
                if s.hx < -HALF + 16.0 || s.hx > HALF - 16.0 {
                    s.hx = s.hx.clamp(-HALF + 16.0, HALF - 16.0);
                    s.angle = std::f32::consts::PI - s.angle;
                    died_by_wall_bounce = true;
                }
                if s.hy < -HALF + 16.0 || s.hy > HALF - 16.0 {
                    s.hy = s.hy.clamp(-HALF + 16.0, HALF - 16.0);
                    s.angle = -s.angle;
                    died_by_wall_bounce = true;
                }
                let _ = died_by_wall_bounce;
                // trail history
                let spacing = (rad * 0.72).max(5.0);
                let need = s.trail.is_empty()
                    || dist(s.hx, s.hy, s.trail[0].0, s.trail[0].1) >= spacing;
                if need {
                    s.trail.insert(0, (s.hx, s.hy));
                    let des = s.desired();
                    while s.trail.len() > des {
                        s.trail.pop();
                    }
                }
                if s.boosting {
                    s.mass = (s.mass - 16.0 * dt).max(12.0);
                    s.drop_t -= dt;
                    if s.drop_t <= 0.0 {
                        s.drop_t = 0.085;
                        if let Some(&(tx, ty)) = s.trail.last() {
                            let mut o = Self::make_orb(&mut self.rng, Some(s.color));
                            o.x = tx;
                            o.y = ty;
                            o.val = 1.6;
                            self.orbs.push(o);
                        }
                    }
                    let bx = s.hx - s.angle.cos() * rad * 1.4;
                    let by = s.hy - s.angle.sin() * rad * 1.4;
                    let col = s.color;
                    self.particles.spawn(bx, by, -s.angle.cos() * 60.0, -s.angle.sin() * 60.0, 0.35, col, rad * 0.4, &mut self.rng);
                }
            }
            let _ = died_by_wall_bounce;
        }

        // --- eat orbs ---
        let mut oi = 0;
        while oi < self.orbs.len() {
            let orb = self.orbs[oi].clone();
            let mut eaten = false;
            for si in 0..self.snakes.len() {
                let s = &self.snakes[si];
                if !s.alive {
                    continue;
                }
                if dist(s.hx, s.hy, orb.x, orb.y) < s.radius() + orb.r + 2.0 {
                    eaten = true;
                    break;
                }
            }
            if eaten {
                // find eater (again, mutable)
                for si in 0..self.snakes.len() {
                    let s = &mut self.snakes[si];
                    if !s.alive {
                        continue;
                    }
                    if dist(s.hx, s.hy, orb.x, orb.y) < s.radius() + orb.r + 2.0 {
                        s.mass += orb.val;
                        if s.is_player {
                            self.eat_count += 1;
                            self.player_best_mass = self.player_best_mass.max(s.mass);
                            if self.eat_count % 12 == 0 {
                                self.floats.add(s.hx, s.hy - s.radius() - 8.0, "+12", mix(orb.color, WHITE, 0.4), 2);
                            }
                            self.particles.spawn(orb.x, orb.y, 0.0, -30.0, 0.3, orb.color, 4.0, &mut self.rng);
                        }
                        break;
                    }
                }
                self.orbs.swap_remove(oi);
                if self.orbs.len() < ORB_TARGET {
                    let o = Self::make_orb(&mut self.rng, None);
                    self.orbs.push(o);
                }
                continue;
            }
            oi += 1;
        }

        // --- collisions ---
        let mut dead: Vec<usize> = Vec::new();
        for i in 0..self.snakes.len() {
            if !self.snakes[i].alive {
                continue;
            }
            let (hx, hy, hr) = (self.snakes[i].hx, self.snakes[i].hy, self.snakes[i].radius());
            'outer: for j in 0..self.snakes.len() {
                if i == j || !self.snakes[j].alive {
                    continue;
                }
                let orad = self.snakes[j].radius();
                let trail = &self.snakes[j].trail;
                let skip = 3.min(trail.len());
                for k in skip..trail.len() {
                    let (tx, ty) = trail[k];
                    let rr = orad * (0.45 + 0.5 * (1.0 - k as f32 / trail.len().max(1) as f32));
                    if dist(hx, hy, tx, ty) < rr + hr * 0.45 {
                        dead.push(i);
                        break 'outer;
                    }
                }
            }
        }
        let player_died = dead.contains(&0);
        for &i in dead.iter() {
            self.kill_snake(i);
        }

        self.particles.update(dt);
        self.floats.update(dt);

        // camera
        let (px, py, prad) = (self.snakes[0].hx, self.snakes[0].hy, self.snakes[0].radius());
        self.cam.follow(px, py, dt, 7.0);
        let tz = (31.0 / (prad + 15.0)).clamp(0.30, 1.05);
        self.cam.zoom += (tz - self.cam.zoom) * (dt * 3.0).clamp(0.0, 1.0);

        if player_died {
            return GameEvent::Died(self.player_best_mass as u32);
        }
        GameEvent::None
    }

    fn draw(&mut self, fb: &mut FrameBuffer, ctx: &GameCtx) {
        // background
        fb.vertical_gradient(0, 0, ctx.w as i32, ctx.h as i32, 0xFF0D_2432, 0xFF08161F);
        let cam = self.cam;
        // grid
        let half_w = cam.half_view_w(ctx);
        let half_h = cam.half_view_h(ctx);
        let cell = 150.0f32;
        let gx0 = ((cam.x - half_w) / cell).floor() * cell;
        let gy0 = ((cam.y - half_h) / cell).floor() * cell;
        let grid_col = rgba(120, 220, 255, 26);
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
        // world border
        let corners = [(-HALF, -HALF), (HALF, -HALF), (HALF, HALF), (-HALF, HALF)];
        for i in 0..4 {
            let (x0, y0) = corners[i];
            let (x1, y1) = corners[(i + 1) % 4];
            let (sx0, sy0) = cam.to_screen(x0, y0, ctx);
            let (sx1, sy1) = cam.to_screen(x1, y1, ctx);
            fb.line_f(sx0, sy0, sx1, sy1, rgba(232, 71, 86, 150), (7.0 * cam.zoom).max(2.0) as i32);
            fb.line_f(sx0, sy0, sx1, sy1, rgba(255, 120, 130, 200), (2.5 * cam.zoom).max(1.0) as i32);
        }

        // orbs
        for o in self.orbs.iter() {
            let (sx, sy) = cam.to_screen(o.x, o.y, ctx);
            if sx < -20.0 || sy < -20.0 || sx > ctx.w + 20.0 || sy > ctx.h + 20.0 {
                continue;
            }
            let pulse = 1.0 + 0.16 * (self.time * 3.0 + o.seed).sin();
            let r = o.r * cam.zoom * pulse;
            fb.fill_circle(sx, sy, r * 1.9, rgba(red(o.color), green(o.color), blue(o.color), 70));
            fb.fill_circle(sx, sy, r, o.color);
            fb.fill_circle(sx - r * 0.3, sy - r * 0.35, r * 0.38, rgba(255, 255, 255, 170));
        }

        // snakes (bots first, player last/on top)
        let order: Vec<usize> = {
            let mut v: Vec<usize> = (0..self.snakes.len()).collect();
            v.sort_by_key(|&i| if i == 0 { 1 } else { 0 });
            v
        };
        let name_scale = ((ctx.scale() * 2.0) as i32).max(1);
        for &idx in order.iter() {
            let s = &self.snakes[idx];
            if !s.alive {
                continue;
            }
            let rad = s.radius();
            let n = s.trail.len();
            // body tail -> head
            for k in (0..n).rev() {
                let (wx, wy) = s.trail[k];
                let (sx, sy) = cam.to_screen(wx, wy, ctx);
                if sx < -80.0 || sy < -80.0 || sx > ctx.w + 80.0 || sy > ctx.h + 80.0 {
                    continue;
                }
                let t = if n > 1 { 1.0 - k as f32 / n as f32 } else { 1.0 };
                let r = rad * (0.34 + 0.66 * t) * cam.zoom;
                let stripe = if (k / 2) % 2 == 0 { 1.06 } else { 0.86 };
                fb.fill_circle(sx, sy, r + 2.2 * cam.zoom, shade(s.color, 0.5));
                fb.fill_circle(sx, sy, r, shade(s.color, stripe));
                fb.fill_circle(sx - r * 0.22, sy - r * 0.30, r * 0.45, rgba(255, 255, 255, 52));
            }
            // head sprite
            let (sx, sy) = cam.to_screen(s.hx, s.hy, ctx);
            let frame = if s.boosting {
                1
            } else {
                ((self.time * 1.6 + s.seed) as i32).rem_euclid(3) as usize
            };
            let tint = mix(s.color, WHITE, 0.30);
            fb.draw_sprite_rot(
                SNAKE_HEAD[frame % SNAKE_HEAD.len()],
                sx,
                sy,
                rad * 2.5 * cam.zoom,
                s.angle,
                tint,
            );
            // name
            if sx > -90.0 && sy > -40.0 && sx < ctx.w + 90.0 && sy < ctx.h + 40.0 {
                let col = if s.is_player {
                    rgba(255, 255, 255, 235)
                } else {
                    rgba(255, 255, 255, 175)
                };
                fb.text_centered_shadow(
                    &s.name,
                    sx as i32,
                    (sy - rad * cam.zoom - 30.0 * ctx.scale()) as i32,
                    name_scale,
                    col,
                );
            }
        }

        self.particles.draw(fb, &cam, ctx);
        self.floats.draw(fb, &cam, ctx);

        // leaderboard (mass)
        let mut rows: Vec<(String, u32, bool)> = self
            .snakes
            .iter()
            .filter(|s| s.alive)
            .map(|s| (s.name.clone(), (s.mass * 10.0) as u32, s.is_player))
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1));
        rows.truncate(5);
        let ls = ((ctx.scale() * 1.8) as i32).max(1);
        draw_leaderboard(fb, &rows, 10, 10, ls, 0xFF3D_C97E);

        // minimap (below pause button top-right)
        let ms = 96.0 * ctx.scale().max(0.7);
        let mx = ctx.w - ms - 10.0;
        let my = 64.0 * ctx.scale() + 8.0;
        fb.panel(RectF::new(mx, my, ms, ms), 8, rgba(10, 16, 24, 205), rgba(255, 255, 255, 70));
        let to_map = |wx: f32, wy: f32| -> (f32, f32) {
            (mx + (wx + HALF) / (HALF * 2.0) * ms, my + (wy + HALF) / (HALF * 2.0) * ms)
        };
        for s in self.snakes.iter() {
            if !s.alive {
                continue;
            }
            let (px2, py2) = to_map(s.hx, s.hy);
            let r = if s.is_player { 3.4 } else { 2.2 };
            fb.fill_circle(px2, py2, r, if s.is_player { WHITE } else { s.color });
        }
        fb.circle_outline(mx + ms * 0.5, my + ms * 0.5, 2.0, 1.0, WHITE);

        // score
        let score = (self.snakes[0].mass * 10.0) as u32;
        draw_score_hud(fb, score, "LENGTH", ctx, 0xFF3D_C97E);
        draw_touch_controls(fb, ctx, "BOOST", 0xFF3D_C97E);
        fb.vignette(90);
    }
}
