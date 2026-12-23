use crate::config::Position;

pub const PREV_ALPHA: f32 = 0.42;
pub const HIDE_AFTER_SECS: f64 = 3.0;
pub const UPPER_FRAC: f32 = 0.5;
pub const REWIND_TOLERANCE_SECS: f64 = 0.5;
pub const EXIT_LIFETIME_SECS: f64 = 0.45;
pub const MAX_PARTICLES: usize = 160;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn center_x(self) -> f32 {
        self.x + self.w * 0.5
    }

    pub fn center_y(self) -> f32 {
        self.y + self.h * 0.5
    }

    pub fn adjusted(self, dl: f32, dt: f32, dr: f32, db: f32) -> Self {
        Self {
            x: self.x + dl,
            y: self.y + dt,
            w: (self.w - dl + dr).max(0.0),
            h: (self.h - dt + db).max(0.0),
        }
    }

    pub fn intersects(self, other: Self) -> bool {
        self.x < other.right()
            && self.right() > other.x
            && self.y < other.bottom()
            && self.bottom() > other.y
    }

    pub fn intersection_area(self, other: Self) -> f32 {
        let ix = (self.right().min(other.right()) - self.x.max(other.x)).max(0.0);
        let iy = (self.bottom().min(other.bottom()) - self.y.max(other.y)).max(0.0);
        ix * iy
    }

    pub fn union(self, other: Self) -> Self {
        let x0 = self.x.min(other.x);
        let y0 = self.y.min(other.y);
        let x1 = self.right().max(other.right());
        let y1 = self.bottom().max(other.bottom());
        Self::new(x0, y0, x1 - x0, y1 - y0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnterKind {
    Slide,
    Pop,
    Drop,
    Column,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub rect: RectF,
    pub ax: f32,
    pub cy: f32,
    pub align: Position,
    pub mul: f32,
    pub maxw: f32,
    pub rot_deg: f32,
    pub enter: EnterKind,
    pub dir: (f32, f32),
    pub chorus: bool,
    pub tilt_deg: f32,
}

#[derive(Debug, Clone)]
pub struct StageEntry {
    pub idx: usize,
    pub place: Placement,
    pub since: f64,
    pub prev_since: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct FlashState {
    pub text: String,
    pub font_px: f32,
    pub rect: RectF,
    pub start: f64,
    pub end: f64,
    pub rot_deg: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub color_idx: usize,
    pub size: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntryTransform {
    pub x: f32,
    pub y: f32,
    pub alpha: f32,
    pub scale_k: f32,
    pub rot_deg: f32,
    pub tilt_deg: f32,
    pub mul: f32,
}

#[derive(Debug, Clone)]
pub struct SimpleRng {
    state: u64,
}

impl SimpleRng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9E37_79B9_7F4A_7C15
            } else {
                seed
            },
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) / ((1u64 << 24) as f32)
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f32()
    }

    pub fn choose<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        let idx = (self.next_u64() as usize) % items.len();
        &items[idx]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BandCacheKey {
    pub(crate) screen_w: u32,
    pub(crate) screen_h: u32,
    pub(crate) scale_x100: u32,
    pub(crate) pos_code: u8,
    pub(crate) custom: bool,
    pub(crate) x_milli: u32,
    pub(crate) y_milli: u32,
    pub(crate) w_milli: u32,
}
