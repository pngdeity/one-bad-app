//! Core logic for "How Deep Is This Hole?" (from Julian Smith's *One Bad App*).

pub mod acoustic;
pub mod physics;
pub mod synth;

use acoustic::AcousticDropDetector;
use physics::{
    depth_from_fall_seconds, depth_from_pebble_seconds, DropDetector, METERS_PER_FOOT,
    METERS_PER_INCH,
};
use synth::{number_to_words, tenths_to_words};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Inches,
    FeetInches,
    Centimeters,
    Meters,
}

impl Unit {
    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "ft" | "feet" | "ft_in" | "feet_inches" | "feet-inches" => Unit::FeetInches,
            "cm" | "centimeters" | "centimeter" => Unit::Centimeters,
            "m" | "meters" | "meter" => Unit::Meters,
            _ => Unit::Inches,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Unit::Inches => "in",
            Unit::FeetInches => "ft_in",
            Unit::Centimeters => "cm",
            Unit::Meters => "m",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    Whole,
    Tenths,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasurementMode {
    Auto,
    AcousticPebble,
    GagOnly,
}

impl MeasurementMode {
    pub fn from_str_loose(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "acoustic" | "pebble" | "acoustic_pebble" => MeasurementMode::AcousticPebble,
            "gag" | "gag_only" | "four" => MeasurementMode::GagOnly,
            _ => MeasurementMode::Auto,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            MeasurementMode::Auto => "auto",
            MeasurementMode::AcousticPebble => "acoustic",
            MeasurementMode::GagOnly => "gag",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormattedDepth {
    pub primary: String,
    pub suffix: String,
    pub spoken_phrase: String,
}

fn format_scalar(value: f64, rounding: Rounding, singular: &str, plural: &str) -> (String, String) {
    match rounding {
        Rounding::Whole => {
            let n = value.round().max(0.0) as u32;
            let unit = if n == 1 { singular } else { plural };
            (n.to_string(), format!("{} {}", number_to_words(n), unit))
        }
        Rounding::Tenths => {
            let scaled = (value.max(0.0) * 10.0).round() as u32;
            let whole = scaled / 10;
            let tenths = scaled % 10;
            let text = if tenths == 0 { whole.to_string() } else { format!("{whole}.{tenths}") };
            let unit = if whole == 1 && tenths == 0 { singular } else { plural };
            (text, format!("{} {}", tenths_to_words(whole, tenths), unit))
        }
    }
}

pub fn format_depth(depth_m: f64, unit: Unit, rounding: Rounding) -> FormattedDepth {
    let clamped_m = if depth_m.is_finite() && depth_m > 0.0 { depth_m } else { 0.0 };

    match unit {
        Unit::Inches => {
            let inches = clamped_m / METERS_PER_INCH;
            let (primary, spoken_phrase) = format_scalar(inches, rounding, "inch", "inches");
            FormattedDepth { primary, suffix: "\"".to_string(), spoken_phrase }
        }
        Unit::FeetInches => {
            let total_inches = (clamped_m / METERS_PER_INCH).round().max(0.0) as u32;
            let feet = total_inches / 12;
            let rem_in = total_inches % 12;
            if feet == 0 {
                let unit_word = if rem_in == 1 { "inch" } else { "inches" };
                FormattedDepth {
                    primary: rem_in.to_string(),
                    suffix: "\"".to_string(),
                    spoken_phrase: format!("{} {}", number_to_words(rem_in), unit_word),
                }
            } else if rem_in == 0 {
                let ft_word = if feet == 1 { "foot" } else { "feet" };
                FormattedDepth {
                    primary: feet.to_string(),
                    suffix: "'".to_string(),
                    spoken_phrase: format!("{} {}", number_to_words(feet), ft_word),
                }
            } else {
                let ft_word = if feet == 1 { "foot" } else { "feet" };
                let in_word = if rem_in == 1 { "inch" } else { "inches" };
                FormattedDepth {
                    primary: format!("{feet}'{rem_in}"),
                    suffix: "\"".to_string(),
                    spoken_phrase: format!(
                        "{} {} {} {}",
                        number_to_words(feet),
                        ft_word,
                        number_to_words(rem_in),
                        in_word
                    ),
                }
            }
        }
        Unit::Centimeters => {
            let cm = clamped_m * 100.0;
            let (primary, spoken_phrase) = format_scalar(cm, rounding, "centimeter", "centimeters");
            FormattedDepth { primary, suffix: "cm".to_string(), spoken_phrase }
        }
        Unit::Meters => {
            let (primary, spoken_phrase) = format_scalar(clamped_m, rounding, "meter", "meters");
            FormattedDepth { primary, suffix: "m".to_string(), spoken_phrase }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasurementEvent {
    pub depth_m: f64,
    pub primary: String,
    pub suffix: String,
    pub spoken_phrase: String,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct HoleAppEngine {
    pub drop_detector: DropDetector,
    pub acoustic_detector: AcousticDropDetector,
    pub mode: MeasurementMode,
    pub unit: Unit,
    pub rounding: Rounding,
}

impl Default for HoleAppEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl HoleAppEngine {
    pub fn new() -> Self {
        Self {
            drop_detector: DropDetector::new(),
            acoustic_detector: AcousticDropDetector::new(),
            mode: MeasurementMode::Auto,
            unit: Unit::Inches,
            rounding: Rounding::Whole,
        }
    }

    pub fn set_mode(&mut self, mode: MeasurementMode) {
        self.mode = mode;
        if mode != MeasurementMode::AcousticPebble {
            self.acoustic_detector.stop();
        }
    }

    pub fn set_unit(&mut self, unit: Unit) {
        self.unit = unit;
    }

    pub fn set_rounding(&mut self, rounding: Rounding) {
        self.rounding = rounding;
    }

    pub fn reset(&mut self) {
        self.drop_detector.reset();
        self.acoustic_detector.stop();
    }

    pub fn state_label(&self) -> &'static str {
        if self.acoustic_detector.is_active() {
            "listening"
        } else {
            self.drop_detector.state_label()
        }
    }

    fn build_event(&self, depth_m: f64, source: &str) -> MeasurementEvent {
        let fmt = format_depth(depth_m, self.unit, self.rounding);
        MeasurementEvent {
            depth_m,
            primary: fmt.primary,
            suffix: fmt.suffix,
            spoken_phrase: fmt.spoken_phrase,
            source: source.to_string(),
        }
    }

    pub fn push_accel(&mut self, t_ms: f64, ax: f64, ay: f64, az: f64) -> Option<MeasurementEvent> {
        if self.mode == MeasurementMode::AcousticPebble {
            return None;
        }
        let res = self.drop_detector.push_sample(t_ms, ax, ay, az)?;
        let depth_m =
            if self.mode == MeasurementMode::GagOnly { 4.0 * METERS_PER_INCH } else { res.depth_m };
        let source = if self.mode == MeasurementMode::GagOnly {
            "gag"
        } else if res.soft_landing {
            "drop_soft"
        } else {
            "drop"
        };
        Some(self.build_event(depth_m, source))
    }

    pub fn measure_pebble_elapsed(&mut self, elapsed_ms: f64) -> MeasurementEvent {
        let depth_m = if self.mode == MeasurementMode::GagOnly {
            4.0 * METERS_PER_INCH
        } else {
            depth_from_pebble_seconds(elapsed_ms / 1000.0)
        };
        self.build_event(depth_m, "pebble")
    }

    pub fn trigger_gag_four_inches(&self) -> MeasurementEvent {
        self.build_event(4.0 * METERS_PER_INCH, "gag")
    }

    pub fn simulate_drop_inches(&self, inches: f64) -> MeasurementEvent {
        let target_m = inches.max(0.0) * METERS_PER_INCH;
        // Round-trip through free-fall kinematics for realistic consistency
        let t_s = (2.0 * target_m / physics::GRAVITY_MPS2).sqrt();
        let depth_m = depth_from_fall_seconds(t_s);
        self.build_event(depth_m, "simulated")
    }

    pub fn start_acoustic(&mut self, sample_rate: u32) {
        self.acoustic_detector.start(sample_rate);
    }

    pub fn stop_acoustic(&mut self) {
        self.acoustic_detector.stop();
    }

    pub fn push_acoustic_frame(&mut self, samples: &[f32]) -> Option<MeasurementEvent> {
        let res = self.acoustic_detector.push_frame(samples)?;
        let depth_m =
            if self.mode == MeasurementMode::GagOnly { 4.0 * METERS_PER_INCH } else { res.depth_m };
        Some(self.build_event(depth_m, "acoustic"))
    }

    pub fn feet_to_meters(feet: f64) -> f64 {
        feet * METERS_PER_FOOT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use physics::GRAVITY_MPS2;
    use synth::{synthesize_phrase_pcm, SYNTH_SAMPLE_RATE};

    fn simulate_drop(
        detector: &mut DropDetector,
        target_inches: f64,
        dt_ms: f64,
        impact_g: f64,
        with_bounce: bool,
    ) -> Vec<physics::DropResult> {
        let mut results = Vec::new();
        let mut t = 0.0;

        // 250 ms calm hold before release
        while t < 250.0 {
            if let Some(r) = detector.push_sample(t, 0.0, 0.0, GRAVITY_MPS2) {
                results.push(r);
            }
            t += dt_ms;
        }

        // True free-fall duration
        let target_m = target_inches * METERS_PER_INCH;
        let fall_ms = (2.0 * target_m / GRAVITY_MPS2).sqrt() * 1000.0;
        let release_end = t + fall_ms;
        while t < release_end {
            if let Some(r) = detector.push_sample(t, 0.05, -0.04, 0.08) {
                results.push(r);
            }
            t += dt_ms;
        }

        // Impact pulse (20 ms)
        let impact_end = t + 20.0;
        while t < impact_end {
            if let Some(r) = detector.push_sample(t, 0.0, 0.0, impact_g * GRAVITY_MPS2) {
                results.push(r);
            }
            t += dt_ms;
        }

        if with_bounce {
            // Brief bounce free-fall + secondary impact within cooldown
            let bounce_fall_end = t + 90.0;
            while t < bounce_fall_end {
                if let Some(r) = detector.push_sample(t, 0.0, 0.0, 0.1) {
                    results.push(r);
                }
                t += dt_ms;
            }
            let bounce_imp_end = t + 25.0;
            while t < bounce_imp_end {
                if let Some(r) = detector.push_sample(t, 0.0, 0.0, 3.0 * GRAVITY_MPS2) {
                    results.push(r);
                }
                t += dt_ms;
            }
        }

        // Settle at 1g
        let end = t + 300.0;
        while t < end {
            if let Some(r) = detector.push_sample(t, 0.0, 0.0, GRAVITY_MPS2) {
                results.push(r);
            }
            t += dt_ms;
        }

        results
    }

    #[test]
    fn hard_drops_4_12_36_inches() {
        for target_in in [4.0, 12.0, 36.0] {
            let mut det = DropDetector::new();
            let hits = simulate_drop(&mut det, target_in, 2.5, 4.0, false);
            assert_eq!(hits.len(), 1, "expected 1 hit for {target_in}\" drop");
            let measured_in = hits[0].depth_m / METERS_PER_INCH;
            let err = (measured_in - target_in).abs();
            assert!(err <= 0.4, "target={target_in}\" measured={measured_in:.3}\" err={err:.3}\"");
            assert!(!hits[0].soft_landing);
        }
    }

    #[test]
    fn soft_pillow_drop_12_inches() {
        let mut det = DropDetector::new();
        let hits = simulate_drop(&mut det, 12.0, 2.5, 1.05, false);
        assert_eq!(hits.len(), 1);
        let measured_in = hits[0].depth_m / METERS_PER_INCH;
        assert!((measured_in - 12.0).abs() <= 0.4, "soft 12\" measured={measured_in:.3}\"");
        assert!(hits[0].soft_landing);
    }

    #[test]
    fn bounce_is_rejected_during_cooldown() {
        let mut det = DropDetector::new();
        let hits = simulate_drop(&mut det, 4.0, 2.5, 4.0, true);
        assert_eq!(hits.len(), 1, "secondary bounce must not double-trigger");
    }

    #[test]
    fn walking_jitter_does_not_trigger() {
        let mut det = DropDetector::new();
        let mut t = 0.0;
        let mut hits = 0;
        while t < 5000.0 {
            let phase = (t / 1000.0) * 2.0 * std::f64::consts::PI * 2.0; // 2 Hz stride
            let az = GRAVITY_MPS2 * (1.0 + 0.35 * phase.sin());
            let ax = GRAVITY_MPS2 * 0.15 * (phase * 0.5).cos();
            if det.push_sample(t, ax, 0.0, az).is_some() {
                hits += 1;
            }
            t += 5.0;
        }
        assert_eq!(hits, 0);
    }

    #[test]
    fn pebble_kinematics_4_in_and_100_ft() {
        // 4 inches: acoustic delay is negligible
        let d4 = 4.0 * METERS_PER_INCH;
        let t4 = (2.0 * d4 / GRAVITY_MPS2).sqrt() + d4 / physics::SPEED_OF_SOUND_MPS;
        let recovered4 = depth_from_pebble_seconds(t4);
        assert!((recovered4 - d4).abs() < 1e-6);

        // 100 feet: speed of sound matters significantly (~89 ms return time)
        let d100 = 100.0 * METERS_PER_FOOT;
        let t100 = (2.0 * d100 / GRAVITY_MPS2).sqrt() + d100 / physics::SPEED_OF_SOUND_MPS;
        let recovered100 = depth_from_pebble_seconds(t100);
        assert!((recovered100 - d100).abs() < 1e-6);
    }

    #[test]
    fn acoustic_detector_finds_transient() {
        let mut det = AcousticDropDetector::new();
        det.start(48_000);
        let frame_len = 480; // 10 ms
        let quiet = vec![0.002f32; frame_len];
        // First 500 ms quiet
        for _ in 0..50 {
            assert!(det.push_frame(&quiet).is_none());
        }
        // Impact transient at ~505 ms
        let mut spike = vec![0.002f32; frame_len];
        for (i, s) in spike.iter_mut().enumerate() {
            *s = if i < 120 { 0.45 } else { 0.1 };
        }
        let res = det.push_frame(&spike).expect("should detect impact");
        assert!((res.elapsed_s - 0.505).abs() < 0.015);
        assert!(res.depth_m > 1.1 && res.depth_m < 1.3);
    }

    #[test]
    fn formatting_units_and_rounding() {
        let f4 = format_depth(4.0 * METERS_PER_INCH, Unit::Inches, Rounding::Whole);
        assert_eq!(f4.primary, "4");
        assert_eq!(f4.suffix, "\"");
        assert_eq!(f4.spoken_phrase, "four inches");

        let f1 = format_depth(1.0 * METERS_PER_INCH, Unit::Inches, Rounding::Whole);
        assert_eq!(f1.spoken_phrase, "one inch");

        let fcm = format_depth(0.10, Unit::Centimeters, Rounding::Whole);
        assert_eq!(fcm.primary, "10");
        assert_eq!(fcm.suffix, "cm");
        assert_eq!(fcm.spoken_phrase, "ten centimeters");

        let fft = format_depth(14.0 * METERS_PER_INCH, Unit::FeetInches, Rounding::Whole);
        assert_eq!(fft.primary, "1'2");
        assert_eq!(fft.suffix, "\"");
        assert_eq!(fft.spoken_phrase, "one foot two inches");
    }

    #[test]
    fn synth_four_inches_has_valid_envelope_and_pause() {
        let pcm = synthesize_phrase_pcm("four inches");
        let dur_s = pcm.len() as f32 / SYNTH_SAMPLE_RATE as f32;
        assert!((0.90..=1.45).contains(&dur_s), "unexpected duration: {dur_s:.3}s");
        let mut max_abs = 0.0f32;
        for &s in &pcm {
            assert!(s.is_finite(), "PCM contains NaN/Inf");
            max_abs = max_abs.max(s.abs());
        }
        assert!(max_abs > 0.3 && max_abs <= 0.95, "bad peak={max_abs}");

        // Verify there is a clear deadpan pause valley between "four" (~0.05..0.40s) and "inches" (~0.62..1.0s)
        let win_rms = |t0: f32, t1: f32| {
            let i0 = (t0 * SYNTH_SAMPLE_RATE as f32) as usize;
            let i1 = ((t1 * SYNTH_SAMPLE_RATE as f32) as usize).min(pcm.len());
            let sum: f32 = pcm[i0..i1].iter().map(|s| s * s).sum();
            (sum / (i1 - i0).max(1) as f32).sqrt()
        };
        let rms_four = win_rms(0.12, 0.36);
        let rms_pause = win_rms(0.41, 0.53);
        let rms_inches = win_rms(0.58, 1.00);
        assert!(
            rms_four > 0.05 && rms_inches > 0.05 && rms_pause < rms_four * 0.10,
            "expected clear pause valley: four={rms_four:.4} pause={rms_pause:.4} inches={rms_inches:.4}"
        );
    }
}
