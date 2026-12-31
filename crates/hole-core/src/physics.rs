//! Free-fall and pebble-drop kinematics plus accelerometer drop detection.

pub const GRAVITY_MPS2: f64 = 9.80665;
pub const SPEED_OF_SOUND_MPS: f64 = 343.0;
pub const METERS_PER_INCH: f64 = 0.0254;
pub const METERS_PER_FOOT: f64 = 0.3048;

const RING_CAPACITY: usize = 128;

// Acceleration magnitude thresholds (in units of g)
const CALM_MIN_G: f64 = 0.75;
const CALM_MAX_G: f64 = 1.30;
const CALM_ARM_MS: f64 = 150.0;

const FREE_FALL_ENTER_G: f64 = 0.35;
const FREE_FALL_MIN_CONFIRM_G: f64 = 0.30;
const CROSSING_G: f64 = 0.55;

const HARD_IMPACT_G: f64 = 1.65;
const SOFT_IMPACT_G: f64 = 0.85;
const SOFT_MIN_FREE_FALL_G: f64 = 0.28;
const SOFT_MIN_ELAPSED_MS: f64 = 60.0;

const MIN_VALID_FALL_S: f64 = 0.065; // ~0.8 inches
const MAX_FALL_MS: f64 = 6000.0;
const COOLDOWN_MS: f64 = 900.0;

/// Compute drop depth in meters from pure free-fall time in seconds.
pub fn depth_from_fall_seconds(t_s: f64) -> f64 {
    if !t_s.is_finite() || t_s <= 0.0 {
        return 0.0;
    }
    0.5 * GRAVITY_MPS2 * t_s * t_s
}

/// Solve `T = sqrt(2d/g) + d/c` exactly for depth `d` in meters.
///
/// Letting `u = sqrt(d)`:
/// `(1/c) * u^2 + sqrt(2/g) * u - T = 0`
/// `u = (-sqrt(2/g) + sqrt(2/g + 4T/c)) / (2/c)`
pub fn depth_from_pebble_seconds(total_t_s: f64) -> f64 {
    if !total_t_s.is_finite() || total_t_s <= 0.0 {
        return 0.0;
    }
    let inv_c = 1.0 / SPEED_OF_SOUND_MPS;
    let b = (2.0 / GRAVITY_MPS2).sqrt();
    let disc = (b * b + 4.0 * inv_c * total_t_s).max(0.0);
    let u = (-b + disc.sqrt()) / (2.0 * inv_c);
    if u <= 0.0 {
        0.0
    } else {
        u * u
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DropResult {
    pub depth_m: f64,
    pub fall_duration_s: f64,
    pub min_mag_g: f64,
    pub peak_impact_g: f64,
    pub t_impact_ms: f64,
    pub soft_landing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Idle,
    Calming { since_ms: f64 },
    Armed,
    FreeFall { t_release_ms: f64, min_mag_g: f64 },
    Cooldown { until_ms: f64 },
}

#[derive(Debug, Clone)]
pub struct DropDetector {
    state: State,
    ring: [(f64, f64); RING_CAPACITY],
    ring_head: usize,
    ring_len: usize,
}

impl Default for DropDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl DropDetector {
    pub fn new() -> Self {
        Self { state: State::Idle, ring: [(0.0, 1.0); RING_CAPACITY], ring_head: 0, ring_len: 0 }
    }

    pub fn reset(&mut self) {
        self.state = State::Idle;
        self.ring_head = 0;
        self.ring_len = 0;
    }

    pub fn state_label(&self) -> &'static str {
        match self.state {
            State::Idle | State::Calming { .. } => "idle",
            State::Armed => "armed",
            State::FreeFall { .. } => "falling",
            State::Cooldown { .. } => "cooldown",
        }
    }

    fn push_ring(&mut self, t_ms: f64, mag_g: f64) {
        self.ring[self.ring_head] = (t_ms, mag_g);
        self.ring_head = (self.ring_head + 1) % RING_CAPACITY;
        if self.ring_len < RING_CAPACITY {
            self.ring_len += 1;
        }
    }

    /// Return the `i`-th sample from oldest (0) to newest (`ring_len - 1`).
    fn get_ring(&self, idx: usize) -> (f64, f64) {
        let start = (self.ring_head + RING_CAPACITY - self.ring_len) % RING_CAPACITY;
        self.ring[(start + idx) % RING_CAPACITY]
    }

    /// Walk backwards in ring buffer to interpolate the most recent downward crossing of `level_g`.
    fn back_interpolate_down_crossing(&self, level_g: f64, fallback_t_ms: f64) -> f64 {
        if self.ring_len < 2 {
            return fallback_t_ms;
        }
        for i in (1..self.ring_len).rev() {
            let (t0, g0) = self.get_ring(i - 1);
            let (t1, g1) = self.get_ring(i);
            if g0 >= level_g && g1 <= level_g && (g0 - g1).abs() > 1e-9 && t1 >= t0 {
                let frac = (g0 - level_g) / (g0 - g1);
                return t0 + frac * (t1 - t0);
            }
        }
        fallback_t_ms
    }

    /// Walk backwards in ring buffer to interpolate the most recent upward crossing of `level_g`.
    fn back_interpolate_up_crossing(&self, level_g: f64, fallback_t_ms: f64) -> f64 {
        if self.ring_len < 2 {
            return fallback_t_ms;
        }
        for i in (1..self.ring_len).rev() {
            let (t0, g0) = self.get_ring(i - 1);
            let (t1, g1) = self.get_ring(i);
            if g0 <= level_g && g1 >= level_g && (g1 - g0).abs() > 1e-9 && t1 >= t0 {
                let frac = (level_g - g0) / (g1 - g0);
                return t0 + frac * (t1 - t0);
            }
        }
        fallback_t_ms
    }

    /// Push an accelerometer sample (m/s^2, including gravity) with monotonic timestamp `t_ms`.
    pub fn push_sample(&mut self, t_ms: f64, ax: f64, ay: f64, az: f64) -> Option<DropResult> {
        if !t_ms.is_finite() || !ax.is_finite() || !ay.is_finite() || !az.is_finite() {
            return None;
        }

        // Handle clock resets gracefully
        if self.ring_len > 0 {
            let (last_t, _) = self.get_ring(self.ring_len - 1);
            if t_ms < last_t {
                self.reset();
            }
        }

        let mag_g = (ax * ax + ay * ay + az * az).sqrt() / GRAVITY_MPS2;
        self.push_ring(t_ms, mag_g);

        let is_calm = (CALM_MIN_G..=CALM_MAX_G).contains(&mag_g);

        match self.state {
            State::Idle => {
                if is_calm {
                    self.state = State::Calming { since_ms: t_ms };
                }
                None
            }
            State::Calming { since_ms } => {
                if !is_calm {
                    self.state = State::Idle;
                } else if t_ms - since_ms >= CALM_ARM_MS {
                    self.state = State::Armed;
                }
                None
            }
            State::Armed => {
                if mag_g < FREE_FALL_ENTER_G {
                    let t_release_ms = self.back_interpolate_down_crossing(CROSSING_G, t_ms);
                    self.state = State::FreeFall { t_release_ms, min_mag_g: mag_g };
                } else if !is_calm {
                    // Sudden shake/walk jitter disarms until calm again
                    self.state = State::Idle;
                }
                None
            }
            State::FreeFall { t_release_ms, min_mag_g } => {
                let elapsed_ms = t_ms - t_release_ms;
                if elapsed_ms > MAX_FALL_MS {
                    self.state = State::Idle;
                    return None;
                }

                let new_min = min_mag_g.min(mag_g);
                let hard_impact = mag_g >= HARD_IMPACT_G;
                let soft_impact = elapsed_ms >= SOFT_MIN_ELAPSED_MS
                    && new_min < SOFT_MIN_FREE_FALL_G
                    && mag_g >= SOFT_IMPACT_G;

                if hard_impact || soft_impact {
                    let t_impact_ms = self.back_interpolate_up_crossing(CROSSING_G, t_ms);
                    let fall_duration_s = (t_impact_ms - t_release_ms).max(0.0) / 1000.0;

                    if fall_duration_s >= MIN_VALID_FALL_S && new_min < FREE_FALL_MIN_CONFIRM_G {
                        self.state = State::Cooldown { until_ms: t_ms + COOLDOWN_MS };
                        return Some(DropResult {
                            depth_m: depth_from_fall_seconds(fall_duration_s),
                            fall_duration_s,
                            min_mag_g: new_min,
                            peak_impact_g: mag_g,
                            t_impact_ms,
                            soft_landing: !hard_impact,
                        });
                    } else {
                        // Too brief or not real free-fall — enter brief cooldown to reject bounce
                        self.state = State::Cooldown { until_ms: t_ms + 250.0 };
                        return None;
                    }
                }

                self.state = State::FreeFall { t_release_ms, min_mag_g: new_min };
                None
            }
            State::Cooldown { until_ms } => {
                if t_ms >= until_ms {
                    self.state =
                        if is_calm { State::Calming { since_ms: t_ms } } else { State::Idle };
                }
                None
            }
        }
    }
}
