//! Acoustic pebble-drop impact detector.

use crate::physics::depth_from_pebble_seconds;

const CALIBRATION_WINDOW_S: f64 = 0.060;
const BLANKING_WINDOW_S: f64 = 0.090;
const THRESHOLD_MULTIPLIER: f64 = 4.5;
const MIN_RMS_THRESHOLD: f64 = 0.04;
const MAX_LISTEN_S: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticDropResult {
    pub depth_m: f64,
    pub elapsed_s: f64,
    pub peak_rms: f64,
    pub threshold_rms: f64,
}

#[derive(Debug, Clone)]
pub struct AcousticDropDetector {
    active: bool,
    sample_rate: u32,
    total_samples: u64,
    calibration_sum_sq: f64,
    calibration_samples: u64,
    ambient_rms: f64,
}

impl Default for AcousticDropDetector {
    fn default() -> Self {
        Self::new()
    }
}

impl AcousticDropDetector {
    pub fn new() -> Self {
        Self {
            active: false,
            sample_rate: 48_000,
            total_samples: 0,
            calibration_sum_sq: 0.0,
            calibration_samples: 0,
            ambient_rms: 0.0,
        }
    }

    pub fn start(&mut self, sample_rate: u32) {
        self.active = true;
        self.sample_rate = sample_rate.max(8_000);
        self.total_samples = 0;
        self.calibration_sum_sq = 0.0;
        self.calibration_samples = 0;
        self.ambient_rms = 0.0;
    }

    pub fn stop(&mut self) {
        self.active = false;
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn elapsed_s(&self) -> f64 {
        self.total_samples as f64 / self.sample_rate as f64
    }

    pub fn ambient_rms(&self) -> f64 {
        self.ambient_rms
    }

    /// Process a chunk of normalized mono PCM samples in `[-1.0, 1.0]`.
    pub fn push_frame(&mut self, samples: &[f32]) -> Option<AcousticDropResult> {
        if !self.active || samples.is_empty() {
            return None;
        }

        let start_s = self.total_samples as f64 / self.sample_rate as f64;
        let frame_sum_sq: f64 = samples
            .iter()
            .map(|&s| {
                let v = if s.is_finite() { s as f64 } else { 0.0 };
                v * v
            })
            .sum();
        let frame_rms = (frame_sum_sq / samples.len() as f64).sqrt();

        // Update ambient noise floor over the first 60 ms
        if start_s < CALIBRATION_WINDOW_S {
            self.calibration_sum_sq += frame_sum_sq;
            self.calibration_samples += samples.len() as u64;
            if self.calibration_samples > 0 {
                self.ambient_rms =
                    (self.calibration_sum_sq / self.calibration_samples as f64).sqrt();
            }
        }

        let mid_samples = self.total_samples + (samples.len() as u64) / 2;
        self.total_samples += samples.len() as u64;
        let elapsed_s = mid_samples as f64 / self.sample_rate as f64;

        if elapsed_s > MAX_LISTEN_S {
            self.active = false;
            return None;
        }

        // Ignore release-finger noise during initial blanking window
        if elapsed_s < BLANKING_WINDOW_S {
            return None;
        }

        let threshold_rms = (self.ambient_rms * THRESHOLD_MULTIPLIER).max(MIN_RMS_THRESHOLD);
        if frame_rms >= threshold_rms {
            self.active = false;
            return Some(AcousticDropResult {
                depth_m: depth_from_pebble_seconds(elapsed_s),
                elapsed_s,
                peak_rms: frame_rms,
                threshold_rms,
            });
        }

        None
    }
}
