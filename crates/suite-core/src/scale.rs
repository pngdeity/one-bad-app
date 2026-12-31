//! Physics and audio synthesis for **iScale** (from Julian Smith's *One Bad App*).
//!
//! - Default `AdultOverload` mode simulates the sketch punchline: standing on the phone
//!   ramps the mechanical dial counter-clockwise and shatters the screen past 140 lb.
//! - `BabyMode` safely weighs 12–18 week old babies (9–18 lb) with realistic spring bounce.
//! - `ManualScale` allows interactive weighing across the full 0–300 lb / 0–136 kg range.

use std::f32::consts::PI;

pub const SYNTH_SAMPLE_RATE: u32 = 22_050;
pub const LB_TO_KG: f64 = 0.453_592_37;
pub const ADULT_OVERLOAD_LB: f64 = 140.0;
pub const MAX_SCALE_LB: f64 = 300.0;
/// Dial wheel rotates counter-clockwise: 1.5 degrees per pound (20 lb = 30°).
pub const DEG_PER_LB: f64 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleMode {
    AdultOverload,
    BabyMode,
    ManualScale,
}

impl ScaleMode {
    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "baby" | "baby_mode" => Self::BabyMode,
            "manual" | "scale" | "manual_scale" => Self::ManualScale,
            _ => Self::AdultOverload,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::AdultOverload => "adult",
            Self::BabyMode => "baby",
            Self::ManualScale => "manual",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleUnit {
    Pounds,
    Kilograms,
}

impl ScaleUnit {
    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "kg" | "kilograms" | "metric" => Self::Kilograms,
            _ => Self::Pounds,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pounds => "lb",
            Self::Kilograms => "kg",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScaleState {
    Intact,
    CrackedBlack,
}

impl ScaleState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Intact => "intact",
            Self::CrackedBlack => "cracked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleSnapshot {
    pub displayed_lb: f64,
    pub displayed_value: f64,
    pub target_lb: f64,
    pub angle_deg: f64,
    pub state: ScaleState,
    pub just_cracked: bool,
    pub iphones_destroyed: u32,
}

#[derive(Debug, Clone)]
pub struct ScaleEngine {
    pub mode: ScaleMode,
    pub unit: ScaleUnit,
    pub state: ScaleState,
    pub displayed_lb: f64,
    pub velocity_lb_s: f64,
    pub target_lb: f64,
    pub iphones_destroyed: u32,
}

impl Default for ScaleEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ScaleEngine {
    pub fn new() -> Self {
        Self {
            mode: ScaleMode::AdultOverload,
            unit: ScaleUnit::Pounds,
            state: ScaleState::Intact,
            displayed_lb: 0.0,
            velocity_lb_s: 0.0,
            target_lb: 0.0,
            iphones_destroyed: 0,
        }
    }

    pub fn set_mode(&mut self, mode: ScaleMode) {
        self.mode = mode;
    }

    pub fn set_unit(&mut self, unit: ScaleUnit) {
        self.unit = unit;
    }

    pub fn set_target_lb(&mut self, lb: f64) {
        if !lb.is_finite() {
            return;
        }
        let max_for_mode = match self.mode {
            ScaleMode::BabyMode => 28.0,
            ScaleMode::AdultOverload | ScaleMode::ManualScale => MAX_SCALE_LB,
        };
        self.target_lb = lb.clamp(0.0, max_for_mode);
    }

    /// Map touch contact area / count (`norm` in `0.0..=1.0`) to a realistic load in pounds.
    pub fn apply_touch_pressure(&mut self, norm_0_to_1: f64, touch_count: u32) {
        let p = norm_0_to_1.clamp(0.0, 1.0);
        let touches = touch_count.max(1) as f64;
        let lb = match self.mode {
            ScaleMode::BabyMode => 9.0 + p * 9.0, // 12-18 week old baby (~9..18 lb)
            ScaleMode::AdultOverload => (p * 110.0) + (touches - 1.0).min(4.0) * 45.0,
            ScaleMode::ManualScale => p * MAX_SCALE_LB,
        };
        self.set_target_lb(lb);
    }

    /// Advance the damped harmonic oscillator by `dt_s` seconds.
    pub fn step(&mut self, dt_s: f64) -> ScaleSnapshot {
        let dt = if dt_s.is_finite() { dt_s.clamp(0.0, 0.05) } else { 0.0 };
        let mut just_cracked = false;

        if self.state == ScaleState::Intact && dt > 0.0 {
            // Tuned like a classic mechanical bathroom scale with a satisfying tiny overshoot.
            const STIFFNESS: f64 = 120.0;
            const DAMPING: f64 = 13.5;

            let substeps = 4;
            let h = dt / substeps as f64;
            for _ in 0..substeps {
                let err = self.target_lb - self.displayed_lb;
                let accel = STIFFNESS * err - DAMPING * self.velocity_lb_s;
                self.velocity_lb_s += accel * h;
                self.displayed_lb = (self.displayed_lb + self.velocity_lb_s * h).max(0.0);
            }

            if self.mode == ScaleMode::AdultOverload && self.displayed_lb >= ADULT_OVERLOAD_LB {
                self.state = ScaleState::CrackedBlack;
                self.iphones_destroyed = self.iphones_destroyed.saturating_add(1);
                self.velocity_lb_s = 0.0;
                just_cracked = true;
            }
        }

        self.snapshot(just_cracked)
    }

    pub fn replace_iphone(&mut self) -> ScaleSnapshot {
        self.state = ScaleState::Intact;
        self.displayed_lb = 0.0;
        self.velocity_lb_s = 0.0;
        self.target_lb = 0.0;
        self.snapshot(false)
    }

    pub fn displayed_value(&self) -> f64 {
        match self.unit {
            ScaleUnit::Pounds => self.displayed_lb,
            ScaleUnit::Kilograms => self.displayed_lb * LB_TO_KG,
        }
    }

    pub fn angle_deg(&self) -> f64 {
        // Negative = counter-clockwise wheel rotation under weight (matches sketch dial)
        -self.displayed_lb * DEG_PER_LB
    }

    pub fn snapshot(&self, just_cracked: bool) -> ScaleSnapshot {
        ScaleSnapshot {
            displayed_lb: self.displayed_lb,
            displayed_value: self.displayed_value(),
            target_lb: self.target_lb,
            angle_deg: self.angle_deg(),
            state: self.state,
            just_cracked,
            iphones_destroyed: self.iphones_destroyed,
        }
    }
}

struct Lfsr(u32);
impl Lfsr {
    fn next_f32(&mut self) -> f32 {
        let bit = (self.0 ^ (self.0 >> 1) ^ (self.0 >> 21) ^ (self.0 >> 31)) & 1;
        self.0 = (self.0 >> 1) | (bit << 31);
        ((self.0 & 0xFFFF) as f32 / 32_768.0) - 1.0
    }
}

/// Synthesize a realistic ~0.55 s iPhone-glass-crunch & casing-snap sound effect.
pub fn synthesize_crunch_pcm() -> Vec<f32> {
    let sr = SYNTH_SAMPLE_RATE as f32;
    let total_len = (0.56 * sr) as usize;
    let mut out = vec![0.0_f32; total_len];
    let mut rng = Lfsr(0xC0DE_5AFE);

    // Distinct micro-crack burst times (seconds) for authentic glass crunch layering
    let bursts = [0.005_f32, 0.022, 0.048, 0.075, 0.115, 0.155, 0.210, 0.275, 0.360];
    let mut lp_state = 0.0_f32;
    let mut hp_prev = 0.0_f32;

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f32 / sr;
        let white = rng.next_f32();

        // Low body thud (foot weight hitting aluminum/glass chassis)
        let thud_freq = 92.0 * (-t * 11.0).exp() + 34.0;
        let thud = (2.0 * PI * thud_freq * t).sin() * (-t * 16.0).exp() * 0.72;

        // Sharp glass crackle bursts
        let mut crack_env = 0.0_f32;
        for (bi, &bt) in bursts.iter().enumerate() {
            let dt = t - bt;
            if (0.0..0.06).contains(&dt) {
                let weight = 1.0 - (bi as f32 * 0.085);
                let decay = 180.0 + (bi as f32 * 25.0);
                crack_env += weight * (-dt * decay).exp();
            }
        }
        // High-pass differentiated noise for crisp glass shard shimmer
        let hp = white - hp_prev;
        hp_prev = white;
        let glass = hp * crack_env * 0.85;

        // Mid-band plastic/internal snap noise
        lp_state += 0.22 * (white - lp_state);
        let snap_env = (-t * 8.5).exp() * if t < 0.26 { 1.0 } else { 0.45 };
        let snap = lp_state * snap_env * 0.42;

        *sample = thud + glass + snap;
    }

    // Soft-limit & peak normalize to 0.90
    let peak = out.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
    if peak > 1e-5 {
        let gain = 0.90 / peak;
        for s in &mut out {
            *s = (*s * gain * 1.15).tanh().clamp(-0.95, 0.95) * 0.92;
        }
    }

    out
}
