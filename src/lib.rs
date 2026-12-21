//! IO Arena — an offline collection of .io-style arena games in pure Rust.
//!
//! One shared software-rendering engine drives four games:
//!   * Snake Arena   (slither.io style)
//!   * Blob Arena    (agar.io style)
//!   * Paper Turf    (paper.io style)
//!   * Bullet Arena  (top-down shooter .io style)
//!
//! The same `App` is used by the desktop binary (minifb window) and by the
//! Android app through a thin JNI bridge (`src/android.rs`).

#[cfg(feature = "android")]
pub mod android;
pub mod app;
pub mod engine;
pub mod font;
pub mod games;
pub mod save;
pub mod sprites_data;

pub use engine::{FrameBuffer, FrameInput, GuiEvent, KeyCode};

pub const VERSION: &str = "0.1.0";

/// Player skin colors (hub picker).
pub const PLAYER_COLORS: [u32; 8] = [
    0xFFE8_4756, // red
    0xFFF2_8C28, // orange
    0xFFF2_D13D, // yellow
    0xFF3D_C97E, // green
    0xFF2E_C4D7, // cyan
    0xFF3D_84F2, // blue
    0xFF9B5DE8, // purple
    0xFFF2_5FA8, // pink
];

pub const BOT_NAMES: [&str; 48] = [
    "VIPER", "NOOBSLAYER", "PIXELFOX", "GOLDENAI", "SHADOWX", "BUBBLEZ", "KINGSLIME",
    "TURBO", "NEONPIG", "WIZARD9", "SNIPER99", "MOCHI", "DRAG0N", "BLAZEIT", "KRAKEN",
    "PIKACHU2", "GLITCH", "FROSTY", "HAVOC", "LUNAR", "MEOWX", "ORBITAL", "PUDDING",
    "QUICKY", "ROCKET", "SABLE", "TUNDRA", "UMBRA", "VOLTED", "WAVEFORM", "XENON",
    "YETI", "ZEPHYR", "ATLAS9", "BONGO", "COSMIC", "DYNAMO", "EMBER", "FALCON", "GHOST7",
    "HYDRA", "IRONCLAD", "JOLT", "KODIAK", "LYNX", "MAGMA", "NIMBLE", "ONYX",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameKind {
    Snake = 0,
    Agar = 1,
    Paper = 2,
    Shooter = 3,
}

impl GameKind {
    pub fn idx(&self) -> usize {
        *self as usize
    }
    pub fn all() -> [GameKind; 4] {
        [GameKind::Snake, GameKind::Agar, GameKind::Paper, GameKind::Shooter]
    }
    pub fn title(&self) -> &'static str {
        match self {
            GameKind::Snake => "SNAKE ARENA",
            GameKind::Agar => "BLOB ARENA",
            GameKind::Paper => "PAPER TURF",
            GameKind::Shooter => "BULLET ARENA",
        }
    }
    pub fn subtitle(&self) -> &'static str {
        match self {
            GameKind::Snake => "EAT ORBS - GROW LONGEST",
            GameKind::Agar => "EAT PELLETS - DEVOUR BLOBS",
            GameKind::Paper => "CAPTURE TURF - GUARD TRAIL",
            GameKind::Shooter => "BLAST BOTS - TOP THE BOARD",
        }
    }
    pub fn accent(&self) -> u32 {
        match self {
            GameKind::Snake => 0xFF3D_C97E,
            GameKind::Agar => 0xFFF2_5FA8,
            GameKind::Paper => 0xFF2E_C4D7,
            GameKind::Shooter => 0xFFF2_8C28,
        }
    }
    pub fn from_idx(i: usize) -> GameKind {
        match i % 4 {
            0 => GameKind::Snake,
            1 => GameKind::Agar,
            2 => GameKind::Paper,
            _ => GameKind::Shooter,
        }
    }
}

/// Returned by a game each frame.
pub enum GameEvent {
    None,
    Died(u32),
    Quit,
}

/// Per-frame context handed to games.
pub struct GameCtx {
    pub w: f32,
    pub h: f32,
    pub player_name: String,
    pub player_color: u32,
    pub touch_mode: bool,
    pub joy_active: bool,
    pub joy_ox: f32,
    pub joy_oy: f32,
    pub joy_kx: f32,
    pub joy_ky: f32,
    pub aim_active: bool,
    pub aim_ox: f32,
    pub aim_oy: f32,
    pub aim_kx: f32,
    pub aim_ky: f32,
    pub time: f32,
}

impl GameCtx {
    pub fn scale(&self) -> f32 {
        ((self.h / 540.0).min(self.w / 820.0)).clamp(0.55, 1.9)
    }
}

pub trait Game: Send {
    fn update(&mut self, inp: &FrameInput, ctx: &GameCtx, dt: f32) -> GameEvent;
    fn draw(&mut self, fb: &mut FrameBuffer, ctx: &GameCtx);
    fn kind(&self) -> GameKind;
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::Rng;

    #[test]
    fn rng_is_deterministic() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
    }

    #[test]
    fn kind_indices() {
        assert_eq!(GameKind::Snake.idx(), 0);
        assert_eq!(GameKind::Shooter.idx(), 3);
        assert_eq!(GameKind::from_idx(5), GameKind::Agar);
    }

    #[test]
    fn save_roundtrip() {
        let dir = std::env::temp_dir().to_string_lossy().into_owned();
        let mut s = SaveData::default();
        s.name = "TESTER".to_string();
        s.color_idx = 3;
        s.best = [10, 20, 30, 40];
        s.save(&dir);
        let s2 = SaveData::load(&dir);
        assert_eq!(s2.name, "TESTER");
        assert_eq!(s2.color_idx, 3);
        assert_eq!(s2.best, [10, 20, 30, 40]);
        let _ = std::fs::remove_file(SaveData::file_path(&dir));
    }

    use crate::save::SaveData;
}
