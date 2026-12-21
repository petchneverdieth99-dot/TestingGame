//! Bullet Arena — top-down shooter .io. Blast AI bots, grab powerups, top the board.

use crate::engine::*;
use crate::games::*;
use crate::{Game, GameCtx, GameEvent, GameKind};

const HALF_X: f32 = 1100.0;
const HALF_Y: f32 = 800.0;
const BOT_COUNT: usize = 9;
const BULLET_SPEED: f32 = 660.0;

#[derive(Clone, Copy)]
struct Rect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl Rect {
    fn contains(&self, x: f32, y: f32, pad: f32) -> bool {
        x >= self.x - pad && x <= self.x + self.w + pad && y >= self.y - pad && y <= self.y + self.h + pad
    }
}

struct Fighter {
    name: String,
    color: u32,
    is_player: bool,
    alive: bool,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    angle: f32,
    aim: f32,
    speed: f32,
    hp: f32,
    radius: f32,
    fire_cd: f32,
    flash_t: f32,
    hurt_t: f32,
    last_hurt_t: f32,
    walk: f32,
    seed: f32,
    respawn_t: f32,
    rapid_until: f32,
    shield_until: f32,
    strafe_sign: f32,
    strafe_t: f32,
    kills: u32,
}

struct Bullet {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    owner: usize,
    life: f32,
}

struct Pickup {
    x: f32,
    y: f32,
    kind: u8, // 0 hp, 1 rapid, 2 shield
    active: bool,
    respawn_t: f32,
    seed: f32,
}

pub struct ShooterGame {
    rng: Rng,
    cam: Camera,
    fighters: Vec<Fighter>,
    bullets: Vec<Bullet>,
    pickups: Vec<Pickup>,
    obstacles: Vec<Rect>,
    particles: Particles,
    floats: FloatTexts,
    time: f32,
    shake_t: f32,
    shake_mag: f32,
}

const BOT_COLORS: [u32; 9] = [
    0xFFE8_4756, 0xFFF2_8C28, 0xFF3D_C97E, 0xFF9B5DE8, 0xFFF2_5FA8, 0xFF3D_84F2, 0xFFF2_D13D,
    0xFF2E_C4D7, 0xFFFF_8FAB,
];

impl ShooterGame {
    pub fn new(seed: u64, ctx: &GameCtx) -> ShooterGame {
        let mut rng = Rng::new(seed);
        // obstacles
        let mut obstacles: Vec<Rect> = Vec::new();
        let mut tries = 0;
        while obstacles.len() < 14 && tries < 300 {
            tries += 1;
            let w = rng.range(90.0, 230.0);
            let h = rng.range(60.0, 150.0);
            let x = rng.range(-HALF_X + w, HALF_X - w * 2.0);
            let y = rng.range(-HALF_Y + h, HALF_Y - h * 2.0);
            let cx = x + w * 0.5;
            let cy = y + h * 0.5;
            if dist(cx, cy, 0.0, 0.0) < 320.0 {
                continue;
            }
            let mut overlap = false;
            for o in obstacles.iter() {
                if x < o.x + o.w + 70.0 && x + w + 70.0 > o.x && y < o.y + o.h + 70.0 && y + h + 70.0 > o.y {
                    overlap = true;
                    break;
                }
            }
            if !overlap {
                obstacles.push(Rect { x, y, w, h });
            }
        }
        let mk = |name: String, color: u32, is_player: bool, x: f32, y: f32, speed: f32, seedv: f32| Fighter {
            name,
            color,
            is_player,
            alive: true,
            x,
            y,
            vx: 0.0,
            vy: 0.0,
            angle: 0.0,
            aim: 0.0,
            speed,
            hp: 100.0,
            radius: 19.0,
            fire_cd: 0.0,
            flash_t: 0.0,
            hurt_t: 0.0,
            last_hurt_t: -99.0,
            walk: 0.0,
            seed: seedv,
            respawn_t: 0.0,
            rapid_until: 0.0,
            shield_until: 0.0,
            strafe_sign: 1.0,
            strafe_t: 0.0,
            kills: 0,
        };
        let mut fighters = Vec::new();
        fighters.push(mk(ctx.player_name.clone(), ctx.player_color, true, 0.0, 0.0, 274.0, 2.2));
        for i in 0..BOT_COUNT {
            let (x, y) = loop {
                let x = rng.range(-HALF_X + 120.0, HALF_X - 120.0);
                let y = rng.range(-HALF_Y + 120.0, HALF_Y - 120.0);
                if dist(x, y, 0.0, 0.0) > 480.0 && !obstacles.iter().any(|o| o.contains(x, y, 60.0)) {
                    break (x, y);
                }
            };
            fighters.push(mk(
                pick_bot_name(&mut rng),
                BOT_COLORS[i % BOT_COLORS.len()],
                false,
                x,
                y,
                rng.range(232.0, 262.0),
                rng.f32() * 10.0,
            ));
        }
        let mut pickups = Vec::new();
        for i in 0..5 {
            let (x, y) = loop {
                let x = rng.range(-HALF_X + 140.0, HALF_X - 140.0);
                let y = rng.range(-HALF_Y + 140.0, HALF_Y - 140.0);
                if !obstacles.iter().any(|o| o.contains(x, y, 50.0)) {
                    break (x, y);
                }
            };
            pickups.push(Pickup { x, y, kind: (i % 3) as u8, active: true, respawn_t: 0.0, seed: rng.f32() * 10.0 });
        }
        ShooterGame {
            rng,
            cam: Camera::new(0.0, 0.0, 0.95),
            fighters,
            bullets: Vec::new(),
            pickups,
            obstacles,
            particles: Particles::new(),
            floats: FloatTexts::new(),
            time: 0.0,
            shake_t: 0.0,
            shake_mag: 0.0,
        }
    }

    fn resolve_obstacles(&self, x: &mut f32, y: &mut f32, r: f32) {
        for o in self.obstacles.iter() {
            let cx = x.clamp(o.x, o.x + o.w);
            let cy = y.clamp(o.y, o.y + o.h);
            let dx = *x - cx;
            let dy = *y - cy;
            let d2 = dx * dx + dy * dy;
            if d2 < r * r {
                if d2 > 0.0001 {
                    let d = d2.sqrt();
                    *x = cx + dx / d * r;
                    *y = cy + dy / d * r;
                } else {
                    // inside rect: push out along smallest penetration
                    let left = *x - o.x;
                    let right = o.x + o.w - *x;
                    let top = *y - o.y;
                    let bot = o.y + o.h - *y;
                    let m = left.min(right).min(top).min(bot);
                    if m == left { *x = o.x - r; }
                    else if m == right { *x = o.x + o.w + r; }
                    else if m == top { *y = o.y - r; }
                    else { *y = o.y + o.h + r; }
                }
            }
        }
    }

    fn los_clear(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        let d = dist(x0, y0, x1, y1);
        let steps = (d / 32.0) as i32;
        for i in 1..steps.max(1) {
            let t = i as f32 / steps.max(1) as f32;
            let x = x0 + (x1 - x0) * t;
            let y = y0 + (y1 - y0) * t;
            for o in self.obstacles.iter() {
                if o.contains(x, y, 2.0) {
                    return false;
                }
            }
        }
        true
    }

    fn fire(&mut self, idx: usize, aim: f32) {
        let f = &self.fighters[idx];
        let spread = if f.is_player { 0.030 } else { 0.075 };
        let a = aim + self.rng.range(-spread, spread);
        let gx = f.x + a.cos() * 30.0;
        let gy = f.y + a.sin() * 30.0;
        let col = if f.is_player { 0xFFFF_D166 } else { 0xFFFF_8F6B };
        self.bullets.push(Bullet {
            x: gx,
            y: gy,
            vx: a.cos() * BULLET_SPEED,
            vy: a.sin() * BULLET_SPEED,
            owner: idx,
            life: 1.15,
        });
        self.particles.spawn(gx, gy, a.cos() * 60.0, a.sin() * 60.0, 0.09, col, 6.0, &mut self.rng);
        let rapid = self.time < f.rapid_until;
        let cd = if f.is_player {
            if rapid { 0.085 } else { 0.155 }
        } else if rapid {
            0.16
        } else {
            0.27
        };
        let pflash = &mut self.fighters[idx];
        pflash.fire_cd = cd;
        pflash.flash_t = 0.05;
        if pflash.is_player {
            pflash.vx -= a.cos() * 14.0;
            pflash.vy -= a.sin() * 14.0;
        }
    }

    fn hurt(&mut self, idx: usize, dmg: f32, from_x: f32, from_y: f32, owner: usize) {
        let shielded = self.time < self.fighters[idx].shield_until;
        let real = if shielded { dmg * 0.30 } else { dmg };
        let (x, y, col, is_p) = {
            let f = &self.fighters[idx];
            (f.x, f.y, f.color, f.is_player)
        };
        {
            let f = &mut self.fighters[idx];
            f.hp -= real;
            f.hurt_t = 0.16;
            f.last_hurt_t = self.time;
            let dx = x - from_x;
            let dy = y - from_y;
            let l = (dx * dx + dy * dy).sqrt().max(1.0);
            f.vx += dx / l * 110.0;
            f.vy += dy / l * 110.0;
        }
        let spark = if shielded { 0xFF6B_D5FF } else { 0xFFFF_B347 };
        self.particles.burst(x, y, spark, 7, 190.0, 0.35, 4.5, &mut self.rng);
        if is_p {
            self.shake_t = 0.18;
            self.shake_mag = 5.0;
        }
        if self.fighters[idx].hp <= 0.0 && self.fighters[idx].alive {
            self.kill(idx, owner);
        }
        let _ = col;
    }

    fn kill(&mut self, idx: usize, owner: usize) {
        let (x, y, col, is_p, name) = {
            let f = &self.fighters[idx];
            (f.x, f.y, f.color, f.is_player, f.name.clone())
        };
        {
            let f = &mut self.fighters[idx];
            f.alive = false;
            f.hp = 0.0;
            f.respawn_t = 2.4;
        }
        if owner != idx {
            self.fighters[owner].kills += 1;
        }
        self.particles.burst(x, y, col, 34, 330.0, 0.8, 6.0, &mut self.rng);
        self.particles.burst(x, y, 0xFFFF_C46B, 18, 240.0, 0.6, 5.0, &mut self.rng);
        self.particles.burst(x, y, WHITE, 10, 160.0, 0.45, 4.0, &mut self.rng);
        if self.fighters[owner].is_player {
            self.floats.add(x, y - 30.0, "+150 KILL!", 0xFFFF_D166, 2);
            self.shake_t = 0.12;
            self.shake_mag = 3.0;
        } else if is_p {
            self.floats.add(x, y - 30.0, "TAKEN DOWN!", 0xFFE8_4756, 2);
        } else {
            self.floats.add(x, y - 26.0, &format!("{} OUT!", name), mix(col, WHITE, 0.3), 2);
        }
        // drop a random pickup sometimes
        if self.rng.f32() < 0.5 {
            let kind = self.rng.int(3) as u8;
            self.pickups.push(Pickup { x, y, kind, active: true, respawn_t: 0.0, seed: self.rng.f32() * 10.0 });
        }
    }

    fn bot_control(&mut self, idx: usize, dt: f32) -> (f32, f32, f32, bool) {
        let (x, y) = (self.fighters[idx].x, self.fighters[idx].y);
        // nearest enemy (bias to player when close)
        let mut target: Option<usize> = None;
        let mut td = f32::MAX;
        for j in 0..self.fighters.len() {
            if j == idx || !self.fighters[j].alive {
                continue;
            }
            let d = dist(x, y, self.fighters[j].x, self.fighters[j].y);
            let score = if j == 0 { d * 0.72 } else { d };
            if score < td {
                td = score;
                target = Some(j);
            }
        }
        let (mut mx, mut my) = (0.0f32, 0.0f32);
        let mut aim = self.fighters[idx].aim;
        let mut fire = false;
        self.fighters[idx].strafe_t -= dt;
        if self.fighters[idx].strafe_t <= 0.0 {
            self.fighters[idx].strafe_t = self.rng.range(1.2, 2.8);
            self.fighters[idx].strafe_sign = if self.rng.f32() < 0.5 { -1.0 } else { 1.0 };
        }
        if let Some(t) = target {
            let (tx, ty, tvx, tvy) = {
                let f = &self.fighters[t];
                (f.x, f.y, f.vx, f.vy)
            };
            let d = dist(x, y, tx, ty);
            let dx = tx - x;
            let dy = ty - y;
            let l = d.max(1.0);
            let (nx, ny) = (dx / l, dy / l);
            let sgn = self.fighters[idx].strafe_sign;
            if d > 430.0 {
                mx = nx;
                my = ny;
            } else if d < 230.0 {
                mx = -nx * 0.8 + -ny * sgn * 0.6;
                my = -ny * 0.8 + nx * sgn * 0.6;
            } else {
                mx = -ny * sgn;
                my = nx * sgn;
            }
            // aim with lead + noise
            let lead = (d / BULLET_SPEED) * 0.72;
            let ax = tx + tvx * lead;
            let ay = ty + tvy * lead;
            aim = (ay - y).atan2(ax - x) + (self.time * 2.1 + self.fighters[idx].seed).sin() * 0.05;
            if d < 580.0 && self.los_clear(x, y, tx, ty) {
                fire = true;
            }
        }
        // obstacle avoidance probe
        let probe_x = x + mx * 70.0;
        let probe_y = y + my * 70.0;
        for o in self.obstacles.iter() {
            if o.contains(probe_x, probe_y, 26.0) {
                let sgn = self.fighters[idx].strafe_sign;
                let (tmp_x, tmp_y) = (mx, my);
                mx = tmp_x + -tmp_y * sgn * 1.4;
                my = tmp_y + tmp_x * sgn * 1.4;
                break;
            }
        }
        // keep inside arena
        if x < -HALF_X + 90.0 { mx += 1.2; }
        if x > HALF_X - 90.0 { mx -= 1.2; }
        if y < -HALF_Y + 90.0 { my += 1.2; }
        if y > HALF_Y - 90.0 { my -= 1.2; }
        let l = (mx * mx + my * my).sqrt();
        if l > 0.01 {
            mx /= l;
            my /= l;
        }
        (mx, my, aim, fire)
    }
}

impl Game for ShooterGame {
    fn kind(&self) -> GameKind {
        GameKind::Shooter
    }

    fn update(&mut self, inp: &FrameInput, ctx: &GameCtx, dt: f32) -> GameEvent {
        self.time += dt;
        let dt = dt.min(0.05);

        // player control
        let (pmx, pmy) = inp.move_vec();
        let (mut jx, mut jy) = (pmx, pmy);
        if ctx.joy_active {
            jx = inp.joy_x;
            jy = inp.joy_y;
        }
        // player aim
        let p_aim = {
            let p = &self.fighters[0];
            let (px, py) = (p.x, p.y);
            if inp.has_mouse {
                let (wx, wy) = self.cam.screen_to_world(inp.mouse_x, inp.mouse_y, ctx);
                (wy - py).atan2(wx - px)
            } else if ctx.aim_active {
                (ctx.aim_ky - ctx.aim_oy).atan2(ctx.aim_kx - ctx.aim_ox)
            } else {
                // auto-aim nearest
                let mut best: Option<usize> = None;
                let mut bd = 600.0f32;
                for j in 1..self.fighters.len() {
                    if !self.fighters[j].alive {
                        continue;
                    }
                    let d = dist(px, py, self.fighters[j].x, self.fighters[j].y);
                    if d < bd {
                        bd = d;
                        best = Some(j);
                    }
                }
                match best {
                    Some(j) => {
                        let f = &self.fighters[j];
                        (f.y - py).atan2(f.x - px)
                    }
                    None => p.angle,
                }
            }
        };

        // bots control (precompute)
        let mut bot_cmds: Vec<(f32, f32, f32, bool)> = vec![(0.0, 0.0, 0.0, false); self.fighters.len()];
        for i in 1..self.fighters.len() {
            if self.fighters[i].alive {
                bot_cmds[i] = self.bot_control(i, dt);
            }
        }

        // apply movement + firing
        for i in 0..self.fighters.len() {
            let alive = self.fighters[i].alive;
            if !alive {
                self.fighters[i].respawn_t -= dt;
                if self.fighters[i].respawn_t <= 0.0 && !self.fighters[i].is_player {
                    let (nx, ny) = loop {
                        let x = self.rng.range(-HALF_X + 130.0, HALF_X - 130.0);
                        let y = self.rng.range(-HALF_Y + 130.0, HALF_Y - 130.0);
                        if dist(x, y, self.fighters[0].x, self.fighters[0].y) > 500.0
                            && !self.obstacles.iter().any(|o| o.contains(x, y, 60.0))
                        {
                            break (x, y);
                        }
                    };
                    let f = &mut self.fighters[i];
                    f.x = nx;
                    f.y = ny;
                    f.vx = 0.0;
                    f.vy = 0.0;
                    f.hp = 100.0;
                    f.alive = true;
                    f.rapid_until = 0.0;
                    f.shield_until = 0.0;
                }
                continue;
            }
            let (mvx, mvy, aim, want_fire) = if i == 0 {
                (jx, jy, p_aim, inp.act_down)
            } else {
                let c = bot_cmds[i];
                (c.0, c.1, c.2, c.3)
            };
            let f = &mut self.fighters[i];
            f.aim = aim;
            let mag = (mvx * mvx + mvy * mvy).sqrt();
            if mag > 0.08 {
                if f.is_player {
                    f.angle = if inp.has_mouse || ctx.aim_active { aim } else { mvy.atan2(mvx) };
                } else {
                    f.angle = aim;
                }
                f.walk += dt * f.speed * mag * 0.045;
            } else if !f.is_player {
                f.angle = aim;
            }
            let tx = mvx * f.speed;
            let ty = mvy * f.speed;
            let acc = 1.0 - (-dt * 9.0).exp();
            f.vx += (tx - f.vx) * acc;
            f.vy += (ty - f.vy) * acc;
            f.x += f.vx * dt;
            f.y += f.vy * dt;
            f.x = f.x.clamp(-HALF_X + f.radius, HALF_X - f.radius);
            f.y = f.y.clamp(-HALF_Y + f.radius, HALF_Y - f.radius);
            let (fx, fy, fr) = (f.x, f.y, f.radius);
            f.fire_cd -= dt;
            f.flash_t = (f.flash_t - dt).max(0.0);
            f.hurt_t = (f.hurt_t - dt).max(0.0);
            // regen
            if self.time - f.last_hurt_t > 4.0 && f.hp < 100.0 {
                f.hp = (f.hp + 7.0 * dt).min(100.0);
            }
            let _ = (fx, fy, fr);
            let should_fire = want_fire && f.fire_cd <= 0.0;
            drop(f);
            if should_fire {
                self.fire(i, aim);
            }
        }
        // obstacle collision after moves (needs indices, do separate pass)
        for i in 0..self.fighters.len() {
            if self.fighters[i].alive {
                let (mut fx, mut fy, fr) = (self.fighters[i].x, self.fighters[i].y, self.fighters[i].radius);
                self.resolve_obstacles(&mut fx, &mut fy, fr);
                self.fighters[i].x = fx;
                self.fighters[i].y = fy;
            }
        }

        // bullets
        let mut bi = 0;
        while bi < self.bullets.len() {
            let b = &mut self.bullets[bi];
            b.x += b.vx * dt;
            b.y += b.vy * dt;
            b.life -= dt;
            let (bx, by, bvx, bvy, owner, life) = (b.x, b.y, b.vx, b.vy, b.owner, b.life);
            let mut dead = life <= 0.0 || bx < -HALF_X || bx > HALF_X || by < -HALF_Y || by > HALF_Y;
            if !dead {
                for o in self.obstacles.iter() {
                    if o.contains(bx, by, 0.0) {
                        dead = true;
                        self.particles.burst(bx, by, 0xFFFF_C46B, 4, 150.0, 0.25, 3.5, &mut self.rng);
                        break;
                    }
                }
            }
            if !dead {
                for j in 0..self.fighters.len() {
                    if j == owner || !self.fighters[j].alive {
                        continue;
                    }
                    let f = &self.fighters[j];
                    if dist(bx, by, f.x, f.y) < f.radius + 4.0 {
                        dead = true;
                        self.hurt(j, 13.0, bx - bvx * 0.05, by - bvy * 0.05, owner);
                        break;
                    }
                }
            }
            if dead {
                self.bullets.swap_remove(bi);
            } else {
                bi += 1;
            }
        }

        // pickups
        for p in self.pickups.iter_mut() {
            if !p.active {
                p.respawn_t -= dt;
                if p.respawn_t <= 0.0 {
                    p.active = true;
                }
            }
        }
        let mut taken: Vec<usize> = Vec::new();
        for i in 0..self.fighters.len() {
            if !self.fighters[i].alive {
                continue;
            }
            let (fx, fy) = (self.fighters[i].x, self.fighters[i].y);
            for (pi, p) in self.pickups.iter().enumerate() {
                if p.active && dist(fx, fy, p.x, p.y) < 34.0 {
                    taken.push(pi);
                    let kind = p.kind;
                    let is_p = self.fighters[i].is_player;
                    let f = &mut self.fighters[i];
                    let (msg, col): (&str, u32) = match kind {
                        0 => {
                            f.hp = (f.hp + 42.0).min(100.0);
                            ("+42 HP!", 0xFF3D_C97E)
                        }
                        1 => {
                            f.rapid_until = self.time + 6.0;
                            ("RAPID FIRE!", 0xFFFF_D13D)
                        }
                        _ => {
                            f.shield_until = self.time + 5.0;
                            ("SHIELD UP!", 0xFF6B_D5FF)
                        }
                    };
                    self.particles.burst(fx, fy, col, 16, 180.0, 0.5, 5.0, &mut self.rng);
                    if is_p {
                        self.floats.add(fx, fy - 36.0, msg, col, 2);
                    }
                    break;
                }
            }
        }
        for &pi in taken.iter() {
            self.pickups[pi].active = false;
            self.pickups[pi].respawn_t = 12.0;
        }

        self.particles.update(dt);
        self.floats.update(dt);
        self.shake_t = (self.shake_t - dt).max(0.0);
        if self.shake_t <= 0.0 {
            self.shake_mag = 0.0;
        }

        let (px, py) = (self.fighters[0].x, self.fighters[0].y);
        self.cam.follow(px, py, dt, 8.0);
        let tz = (ctx.w / 1180.0).clamp(0.58, 1.12);
        self.cam.zoom += (tz - self.cam.zoom) * (dt * 3.0).clamp(0.0, 1.0);

        if !self.fighters[0].alive {
            let score = self.fighters[0].kills * 150 + (self.time * 5.0) as u32;
            return GameEvent::Died(score);
        }
        GameEvent::None
    }

    fn draw(&mut self, fb: &mut FrameBuffer, ctx: &GameCtx) {
        fb.vertical_gradient(0, 0, ctx.w as i32, ctx.h as i32, 0xFF14203A, 0xFF0B1322);
        let mut cam = self.cam;
        if self.shake_t > 0.0 && self.shake_mag > 0.0 {
            cam.x += self.rng.range(-self.shake_mag, self.shake_mag);
            cam.y += self.rng.range(-self.shake_mag, self.shake_mag);
        }
        let half_w = cam.half_view_w(ctx);
        let half_h = cam.half_view_h(ctx);
        // floor tiles
        let tile = 120.0f32;
        let tx0 = ((cam.x - half_w) / tile).floor() as i32;
        let ty0 = ((cam.y - half_h) / tile).floor() as i32;
        let tx1 = ((cam.x + half_w) / tile).ceil() as i32;
        let ty1 = ((cam.y + half_h) / tile).ceil() as i32;
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                let (sx, sy) = cam.to_screen(tx as f32 * tile, ty as f32 * tile, ctx);
                let sz = tile * cam.zoom;
                let col = if (tx + ty) % 2 == 0 { rgba(255, 255, 255, 10) } else { rgba(0, 0, 0, 16) };
                fb.fill_rect(sx as i32, sy as i32, sz.ceil() as i32 + 1, sz.ceil() as i32 + 1, col);
            }
        }
        // outside-arena darkness
        let (ax0, ay0) = cam.to_screen(-HALF_X, -HALF_Y, ctx);
        let (ax1, ay1) = cam.to_screen(HALF_X, HALF_Y, ctx);
        fb.blend_rect(0, 0, ctx.w as i32, ay0.max(0.0) as i32, rgba(40, 6, 12, 120));
        fb.blend_rect(0, ay1.min(ctx.h as f32) as i32, ctx.w as i32, (ctx.h - ay1).max(0.0) as i32, rgba(40, 6, 12, 120));
        if ay0 < ay1 {
            let lw = (ax0).max(0.0) as i32;
            let rw = (ctx.w as f32 - ax1).max(0.0) as i32;
            fb.blend_rect(0, ay0 as i32, lw, (ay1 - ay0) as i32, rgba(40, 6, 12, 120));
            fb.blend_rect(ax1 as i32, ay0 as i32, rw, (ay1 - ay0) as i32, rgba(40, 6, 12, 120));
        }
        fb.line_f(ax0, ay0, ax1, ay0, 0xFFE8_4756, 5);
        fb.line_f(ax0, ay1, ax1, ay1, 0xFFE8_4756, 5);
        fb.line_f(ax0, ay0, ax0, ay1, 0xFFE8_4756, 5);
        fb.line_f(ax1, ay0, ax1, ay1, 0xFFE8_4756, 5);

        // obstacles
        for o in self.obstacles.iter() {
            let (sx, sy) = cam.to_screen(o.x, o.y, ctx);
            let w = o.w * cam.zoom;
            let h = o.h * cam.zoom;
            if sx > ctx.w + w || sy > ctx.h + h || sx + w < 0.0 || sy + h < 0.0 {
                continue;
            }
            fb.fill_rounded(sx as i32 + (4.0 * cam.zoom) as i32, sy as i32 + (7.0 * cam.zoom) as i32, w as i32, h as i32, 8, rgba(0, 0, 0, 110));
            fb.fill_rounded(sx as i32, sy as i32, w as i32, h as i32, 8, 0xFF2C_3A5E);
            let inset = (5.0 * cam.zoom) as i32;
            fb.fill_rounded(sx as i32 + inset, sy as i32 + inset, (w as i32 - inset * 2).max(1), (h as i32 - inset * 2).max(1), 6, 0xFF3A_4E78);
            fb.fill_rect(sx as i32 + inset, sy as i32 + inset, (w as i32 - inset * 2).max(1), (3.0 * cam.zoom).max(1.0) as i32, rgba(255, 255, 255, 70));
        }

        // pickups
        for p in self.pickups.iter() {
            if !p.active {
                continue;
            }
            let (sx, sy) = cam.to_screen(p.x, p.y + (self.time * 2.2 + p.seed).sin() * 5.0, ctx);
            if sx < -60.0 || sy < -60.0 || sx > ctx.w + 60.0 || sy > ctx.h + 60.0 {
                continue;
            }
            let sz = 34.0 * cam.zoom * ctx.scale().max(0.8);
            let col = match p.kind {
                0 => 0xFF3D_C97E,
                1 => 0xFFF2_D13D,
                _ => 0xFF6B_D5FF,
            };
            let pulse = 1.0 + 0.10 * (self.time * 3.0 + p.seed).sin();
            fb.fill_circle(sx, sy, sz * 0.75 * pulse, rgba(red(col), green(col), blue(col), 70));
            fb.panel(RectF::new(sx - sz * 0.5, sy - sz * 0.5, sz, sz), 8, rgba(18, 22, 38, 235), col);
            let sc = ((sz / 13.0) as i32).clamp(2, 4);
            let label = match p.kind {
                0 => "+",
                1 => "R",
                _ => "S",
            };
            fb.text_centered_shadow(label, sx as i32, (sy - 7.0 * sc as f32 * 0.5) as i32, sc, col);
        }

        // bullets
        for b in self.bullets.iter() {
            let (sx, sy) = cam.to_screen(b.x, b.y, ctx);
            if sx < -30.0 || sy < -30.0 || sx > ctx.w + 30.0 || sy > ctx.h + 30.0 {
                continue;
            }
            let col = if b.owner == 0 { 0xFFFF_D166 } else { 0xFFFF_9A6B };
            let sp = (b.vx * b.vx + b.vy * b.vy).sqrt().max(1.0);
            fb.line_f(sx - b.vx / sp * 12.0, sy - b.vy / sp * 12.0, sx, sy, rgba(red(col), green(col), blue(col), 160), (3.0 * cam.zoom).max(1.5) as i32);
            fb.fill_circle(sx, sy, 6.5 * cam.zoom, rgba(red(col), green(col), blue(col), 90));
            fb.fill_circle(sx, sy, 3.4 * cam.zoom, mix(col, WHITE, 0.55));
        }

        // fighters (bots first)
        let mut order: Vec<usize> = (0..self.fighters.len()).collect();
        order.sort_by_key(|&i| if i == 0 { 1 } else { 0 });
        let name_scale = ((ctx.scale() * 1.8) as i32).max(1);
        for &i in order.iter() {
            let f = &self.fighters[i];
            if !f.alive {
                continue;
            }
            let (sx, sy) = cam.to_screen(f.x, f.y, ctx);
            if sx < -80.0 || sy < -80.0 || sx > ctx.w + 80.0 || sy > ctx.h + 80.0 {
                continue;
            }
            let z = cam.zoom;
            let size = 54.0 * z;
            // ground ring in fighter color
            fb.fill_circle(sx, sy + size * 0.30, size * 0.34, rgba(0, 0, 0, 110));
            fb.circle_outline(sx, sy + size * 0.30, size * 0.34, (2.5 * z).max(1.5), f.color);
            // shield bubble
            if self.time < f.shield_until {
                fb.circle_outline(sx, sy, size * 0.62, (3.0 * z).max(1.5), rgba(107, 213, 255, 200));
                let a = self.time * 3.0 + f.seed;
                fb.fill_circle(sx + a.cos() * size * 0.62, sy + a.sin() * size * 0.62, 3.5 * z, 0xFF6B_D5FF);
            }
            // gun (under sprite hands, over body center)
            let aim = f.aim;
            let gx0 = sx + aim.cos() * size * 0.18;
            let gy0 = sy + aim.sin() * size * 0.18;
            let gx1 = sx + aim.cos() * size * 0.62;
            let gy1 = sy + aim.sin() * size * 0.62;
            fb.line_f(gx0, gy0, gx1, gy1, 0xFF22262F, (7.0 * z).max(2.5) as i32);
            fb.line_f(gx0, gy0, gx1, gy1, 0xFF4A5468, (3.0 * z).max(1.5) as i32);
            if f.flash_t > 0.0 {
                for k in 0..3 {
                    let a = aim + (k as f32 - 1.0) * 0.5;
                    fb.line_f(gx1, gy1, gx1 + a.cos() * size * 0.35, gy1 + a.sin() * size * 0.35, 0xFFFF_D166, (3.0 * z).max(1.5) as i32);
                }
                fb.fill_circle(gx1, gy1, size * 0.16, rgba(255, 220, 120, 220));
            }
            // sprite
            let frame = (f.walk as usize) % 4;
            let tint = if f.hurt_t > 0.0 { 0xFFFF_9A9A } else { 0xFFFF_FFFF };
            if f.is_player {
                let (frames, flip) = hero_frames(f.angle);
                fb.draw_sprite(frames[frame % frames.len()], sx, sy, size, tint, flip);
            } else {
                let (frames, flip) = bot_frames(f.angle);
                fb.draw_sprite(frames[frame % frames.len()], sx, sy, size, tint, flip);
            }
            // rapid indicator
            if self.time < f.rapid_until {
                fb.text_centered("R", (sx + size * 0.42) as i32, (sy - size * 0.55) as i32, ((ctx.scale() * 2.0) as i32).max(1), 0xFFF2_D13D);
            }
            // name + hp
            let bw = (48.0 * z).max(26.0) as i32;
            draw_hp_bar(fb, (sx - bw as f32 * 0.5) as i32, (sy - size * 0.62) as i32, bw, f.hp / 100.0, f.color);
            fb.text_centered_shadow(
                &f.name,
                sx as i32,
                (sy - size * 0.62 - (7 * name_scale) as f32 - 5.0) as i32,
                name_scale,
                if f.is_player { mix(f.color, WHITE, 0.45) } else { rgba(255, 255, 255, 215) },
            );
        }

        self.particles.draw(fb, &cam, ctx);
        self.floats.draw(fb, &cam, ctx);

        // leaderboard (kills)
        let mut rows: Vec<(String, u32, bool)> = self
            .fighters
            .iter()
            .map(|f| (f.name.clone(), f.kills, f.is_player))
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        rows.truncate(5);
        let ls = ((ctx.scale() * 1.8) as i32).max(1);
        draw_leaderboard(fb, &rows, 10, 10, ls, 0xFFF2_8C28);

        // timer top-center
        let secs = self.time as u32;
        let timer = format!("{}:{:02}", secs / 60, secs % 60);
        let tsc = ((ctx.scale() * 2.2) as i32).max(1);
        fb.panel(RectF::new(ctx.w * 0.5 - 44.0 * ctx.scale(), 10.0, 88.0 * ctx.scale(), 30.0 * ctx.scale()), 8, rgba(12, 14, 26, 190), rgba(255, 255, 255, 50));
        fb.text_centered_shadow(&timer, (ctx.w * 0.5) as i32, (10.0 + (30.0 * ctx.scale() - 7.0 * tsc as f32) * 0.5) as i32, tsc, WHITE);

        // player HP + score bottom-left
        let big = ((ctx.scale() * 3.0) as i32).max(2);
        let small = ((ctx.scale() * 2.0) as i32).max(1);
        let hpw = (180.0 * ctx.scale()).max(120.0) as i32;
        let base_y = ctx.h as i32 - 14;
        fb.text_shadow("HP", 14, base_y - 7 * small - 5 - 12, small, rgba(255, 255, 255, 210));
        draw_hp_bar(fb, 14, base_y - 12, hpw, self.fighters[0].hp / 100.0, self.fighters[0].color);
        let score = self.fighters[0].kills * 150 + (self.time * 5.0) as u32;
        fb.text_shadow(&fmt_num(score), 14, base_y - 12 - 7 * small - 6 - 7 * big, big, mix(0xFFF2_8C28, WHITE, 0.35));

        draw_touch_controls(fb, ctx, "FIRE", 0xFFF2_8C28);
        fb.vignette(85);
    }
}
