//! Pure-Rust Klatt-style cascade/parallel formant speech synthesizer.
//!
//! Tuned to evoke the deadpan classic MacinTalk `Fred` voice and cadence from
//! Julian Smith's "One Bad App" ("Four... inches."):
//! - Number word glides downward from ~145 Hz to ~85 Hz
//! - Deadpan 180 ms pause
//! - Unit word starts ~136 Hz and settles around ~104 Hz

use std::f32::consts::PI;

pub const SYNTH_SAMPLE_RATE: u32 = 22_050;
const SR_F: f32 = SYNTH_SAMPLE_RATE as f32;
const COARTIC_S: f32 = 0.022;
const PAUSE_NUMBER_UNIT_S: f32 = 0.180;
const WORD_GAP_S: f32 = 0.032;

#[derive(Debug, Clone, Copy)]
struct Resonator {
    b: f32,
    c: f32,
    a: f32,
    y1: f32,
    y2: f32,
}

impl Resonator {
    fn new() -> Self {
        Self { b: 0.0, c: 0.0, a: 1.0, y1: 0.0, y2: 0.0 }
    }

    fn set_pole(&mut self, freq_hz: f32, bw_hz: f32) {
        let f = freq_hz.clamp(40.0, SR_F * 0.46);
        let bw = bw_hz.clamp(25.0, 2000.0);
        let r = (-PI * bw / SR_F).exp();
        self.c = -r * r;
        self.b = 2.0 * r * (2.0 * PI * f / SR_F).cos();
        self.a = 1.0 - self.b - self.c;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.a * x + self.b * self.y1 + self.c * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

/// Bandpass resonator for fricative and burst noise shaping.
#[derive(Debug, Clone, Copy)]
struct Bandpass {
    b0: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Bandpass {
    fn new() -> Self {
        Self { b0: 0.0, b2: 0.0, a1: 0.0, a2: 0.0, x1: 0.0, x2: 0.0, y1: 0.0, y2: 0.0 }
    }

    fn set_freq_bw(&mut self, freq_hz: f32, bw_hz: f32) {
        let f = freq_hz.clamp(120.0, SR_F * 0.46);
        let bw = bw_hz.clamp(40.0, 4000.0);
        let q = (f / bw).clamp(0.4, 20.0);
        let w0 = 2.0 * PI * f / SR_F;
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b2 = -alpha / a0;
        self.a1 = (-2.0 * w0.cos()) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct PhonemeFrame {
    f1: f32,
    f2: f32,
    f3: f32,
    bw1: f32,
    bw2: f32,
    bw3: f32,
    av: f32,  // Voiced excitation amplitude
    af: f32,  // Fricative/burst noise amplitude
    ah: f32,  // Aspiration noise amplitude
    ff: f32,  // Fricative center frequency
    fbw: f32, // Fricative bandwidth
    dur_s: f32,
}

impl PhonemeFrame {
    fn lerp(self, other: Self, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Self {
            f1: l(self.f1, other.f1),
            f2: l(self.f2, other.f2),
            f3: l(self.f3, other.f3),
            bw1: l(self.bw1, other.bw1),
            bw2: l(self.bw2, other.bw2),
            bw3: l(self.bw3, other.bw3),
            av: l(self.av, other.av),
            af: l(self.af, other.af),
            ah: l(self.ah, other.ah),
            ff: l(self.ff, other.ff),
            fbw: l(self.fbw, other.fbw),
            dur_s: l(self.dur_s, other.dur_s),
        }
    }
}

#[allow(clippy::upper_case_acronyms, dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ph {
    Sil,
    // Vowels
    IY,
    IH,
    EH,
    AE,
    AA,
    AO,
    UH,
    UW,
    ER,
    AX,
    AY,
    AW,
    EY,
    OW,
    OY,
    // Consonants
    F,
    V,
    TH,
    S,
    Z,
    SH,
    CH,
    HH,
    P,
    T,
    D,
    K,
    G,
    M,
    N,
    NG,
    L,
    R,
    W,
    Y,
}

fn frame_for(p: Ph) -> PhonemeFrame {
    match p {
        Ph::Sil => PhonemeFrame {
            f1: 500.0,
            f2: 1500.0,
            f3: 2500.0,
            bw1: 80.0,
            bw2: 120.0,
            bw3: 180.0,
            av: 0.0,
            af: 0.0,
            ah: 0.0,
            ff: 2000.0,
            fbw: 1000.0,
            dur_s: 0.060,
        },
        // Vowels (classic adult male formant frequencies, slightly tight bandwidths for Fred buzz)
        Ph::IY => PhonemeFrame {
            f1: 280.0,
            f2: 2280.0,
            f3: 3000.0,
            bw1: 55.0,
            bw2: 95.0,
            bw3: 150.0,
            av: 1.0,
            af: 0.0,
            ah: 0.0,
            ff: 2500.0,
            fbw: 1000.0,
            dur_s: 0.130,
        },
        Ph::IH => PhonemeFrame {
            f1: 410.0,
            f2: 1960.0,
            f3: 2620.0,
            bw1: 60.0,
            bw2: 100.0,
            bw3: 160.0,
            av: 1.0,
            af: 0.0,
            ah: 0.0,
            ff: 2500.0,
            fbw: 1000.0,
            dur_s: 0.105,
        },
        Ph::EH => PhonemeFrame {
            f1: 550.0,
            f2: 1800.0,
            f3: 2550.0,
            bw1: 65.0,
            bw2: 100.0,
            bw3: 160.0,
            av: 1.0,
            af: 0.0,
            ah: 0.0,
            ff: 2500.0,
            fbw: 1000.0,
            dur_s: 0.120,
        },
        Ph::AE => PhonemeFrame {
            f1: 680.0,
            f2: 1700.0,
            f3: 2450.0,
            bw1: 75.0,
            bw2: 110.0,
            bw3: 160.0,
            av: 1.0,
            af: 0.0,
            ah: 0.0,
            ff: 2500.0,
            fbw: 1000.0,
            dur_s: 0.135,
        },
        Ph::AA => PhonemeFrame {
            f1: 730.0,
            f2: 1120.0,
            f3: 2450.0,
            bw1: 80.0,
            bw2: 95.0,
            bw3: 160.0,
            av: 1.0,
            af: 0.0,
            ah: 0.0,
            ff: 2500.0,
            fbw: 1000.0,
            dur_s: 0.130,
        },
        Ph::AO => PhonemeFrame {
            f1: 500.0,
            f2: 830.0,
            f3: 2450.0,
            bw1: 70.0,
            bw2: 85.0,
            bw3: 160.0,
            av: 1.0,
            af: 0.0,
            ah: 0.0,
            ff: 2500.0,
            fbw: 1000.0,
            dur_s: 0.165,
        },
        Ph::UH => PhonemeFrame {
            f1: 440.0,
            f2: 1060.0,
            f3: 2300.0,
            bw1: 65.0,
            bw2: 95.0,
            bw3: 160.0,
            av: 1.0,
            af: 0.0,
            ah: 0.0,
            ff: 2500.0,
            fbw: 1000.0,
            dur_s: 0.105,
        },
        Ph::UW => PhonemeFrame {
            f1: 310.0,
            f2: 900.0,
            f3: 2280.0,
            bw1: 55.0,
            bw2: 85.0,
            bw3: 150.0,
            av: 1.0,
            af: 0.0,
            ah: 0.0,
            ff: 2500.0,
            fbw: 1000.0,
            dur_s: 0.145,
        },
        Ph::ER => PhonemeFrame {
            f1: 490.0,
            f2: 1350.0,
            f3: 1700.0,
            bw1: 65.0,
            bw2: 95.0,
            bw3: 120.0,
            av: 0.95,
            af: 0.0,
            ah: 0.0,
            ff: 2500.0,
            fbw: 1000.0,
            dur_s: 0.130,
        },
        Ph::AX => PhonemeFrame {
            f1: 480.0,
            f2: 1520.0,
            f3: 2500.0,
            bw1: 70.0,
            bw2: 105.0,
            bw3: 165.0,
            av: 0.85,
            af: 0.0,
            ah: 0.0,
            ff: 2500.0,
            fbw: 1000.0,
            dur_s: 0.085,
        },
        // Diphthongs (expanded into glides inside push_phonemes, fallback values here)
        Ph::AY => frame_for(Ph::AA),
        Ph::AW => frame_for(Ph::AA),
        Ph::EY => frame_for(Ph::EH),
        Ph::OW => frame_for(Ph::AO),
        Ph::OY => frame_for(Ph::AO),
        // Fricatives & Affricates
        Ph::F => PhonemeFrame {
            f1: 380.0,
            f2: 1100.0,
            f3: 2400.0,
            bw1: 120.0,
            bw2: 180.0,
            bw3: 240.0,
            av: 0.0,
            af: 0.72,
            ah: 0.14,
            ff: 4400.0,
            fbw: 2200.0,
            dur_s: 0.110,
        },
        Ph::V => PhonemeFrame {
            f1: 340.0,
            f2: 1150.0,
            f3: 2400.0,
            bw1: 90.0,
            bw2: 150.0,
            bw3: 220.0,
            av: 0.42,
            af: 0.32,
            ah: 0.0,
            ff: 3600.0,
            fbw: 2000.0,
            dur_s: 0.085,
        },
        Ph::TH => PhonemeFrame {
            f1: 380.0,
            f2: 1500.0,
            f3: 2500.0,
            bw1: 120.0,
            bw2: 180.0,
            bw3: 240.0,
            av: 0.0,
            af: 0.45,
            ah: 0.10,
            ff: 5200.0,
            fbw: 2400.0,
            dur_s: 0.105,
        },
        Ph::S => PhonemeFrame {
            f1: 320.0,
            f2: 1650.0,
            f3: 2650.0,
            bw1: 120.0,
            bw2: 180.0,
            bw3: 240.0,
            av: 0.0,
            af: 0.78,
            ah: 0.0,
            ff: 6000.0,
            fbw: 1800.0,
            dur_s: 0.115,
        },
        Ph::Z => PhonemeFrame {
            f1: 310.0,
            f2: 1600.0,
            f3: 2600.0,
            bw1: 90.0,
            bw2: 160.0,
            bw3: 220.0,
            av: 0.45,
            af: 0.50,
            ah: 0.0,
            ff: 5400.0,
            fbw: 1900.0,
            dur_s: 0.110,
        },
        Ph::SH => PhonemeFrame {
            f1: 340.0,
            f2: 1800.0,
            f3: 2400.0,
            bw1: 120.0,
            bw2: 180.0,
            bw3: 240.0,
            av: 0.0,
            af: 0.78,
            ah: 0.0,
            ff: 2900.0,
            fbw: 1100.0,
            dur_s: 0.115,
        },
        Ph::CH => PhonemeFrame {
            f1: 340.0,
            f2: 1900.0,
            f3: 2450.0,
            bw1: 120.0,
            bw2: 180.0,
            bw3: 240.0,
            av: 0.0,
            af: 0.90,
            ah: 0.05,
            ff: 3200.0,
            fbw: 1200.0,
            dur_s: 0.095,
        },
        Ph::HH => PhonemeFrame {
            f1: 500.0,
            f2: 1450.0,
            f3: 2450.0,
            bw1: 140.0,
            bw2: 200.0,
            bw3: 260.0,
            av: 0.0,
            af: 0.18,
            ah: 0.65,
            ff: 1600.0,
            fbw: 1600.0,
            dur_s: 0.075,
        },
        // Stops (release bursts; closures are inserted when expanded)
        Ph::P => PhonemeFrame {
            f1: 320.0,
            f2: 950.0,
            f3: 2300.0,
            bw1: 120.0,
            bw2: 180.0,
            bw3: 240.0,
            av: 0.0,
            af: 0.65,
            ah: 0.25,
            ff: 1600.0,
            fbw: 1200.0,
            dur_s: 0.032,
        },
        Ph::T => PhonemeFrame {
            f1: 320.0,
            f2: 1750.0,
            f3: 2650.0,
            bw1: 120.0,
            bw2: 180.0,
            bw3: 240.0,
            av: 0.0,
            af: 0.85,
            ah: 0.22,
            ff: 4200.0,
            fbw: 1800.0,
            dur_s: 0.030,
        },
        Ph::D => PhonemeFrame {
            f1: 300.0,
            f2: 1700.0,
            f3: 2600.0,
            bw1: 90.0,
            bw2: 150.0,
            bw3: 220.0,
            av: 0.35,
            af: 0.55,
            ah: 0.05,
            ff: 3400.0,
            fbw: 1600.0,
            dur_s: 0.026,
        },
        Ph::K => PhonemeFrame {
            f1: 340.0,
            f2: 1550.0,
            f3: 2250.0,
            bw1: 120.0,
            bw2: 180.0,
            bw3: 240.0,
            av: 0.0,
            af: 0.78,
            ah: 0.22,
            ff: 2200.0,
            fbw: 1300.0,
            dur_s: 0.032,
        },
        Ph::G => PhonemeFrame {
            f1: 320.0,
            f2: 1500.0,
            f3: 2200.0,
            bw1: 90.0,
            bw2: 150.0,
            bw3: 220.0,
            av: 0.38,
            af: 0.48,
            ah: 0.04,
            ff: 2100.0,
            fbw: 1200.0,
            dur_s: 0.026,
        },
        // Nasals & Liquids & Glides
        Ph::M => PhonemeFrame {
            f1: 280.0,
            f2: 1050.0,
            f3: 2250.0,
            bw1: 95.0,
            bw2: 180.0,
            bw3: 260.0,
            av: 0.62,
            af: 0.0,
            ah: 0.0,
            ff: 2000.0,
            fbw: 1000.0,
            dur_s: 0.075,
        },
        Ph::N => PhonemeFrame {
            f1: 290.0,
            f2: 1580.0,
            f3: 2550.0,
            bw1: 95.0,
            bw2: 180.0,
            bw3: 260.0,
            av: 0.66,
            af: 0.0,
            ah: 0.0,
            ff: 2000.0,
            fbw: 1000.0,
            dur_s: 0.072,
        },
        Ph::NG => PhonemeFrame {
            f1: 290.0,
            f2: 1350.0,
            f3: 2300.0,
            bw1: 95.0,
            bw2: 180.0,
            bw3: 260.0,
            av: 0.64,
            af: 0.0,
            ah: 0.0,
            ff: 2000.0,
            fbw: 1000.0,
            dur_s: 0.075,
        },
        Ph::L => PhonemeFrame {
            f1: 360.0,
            f2: 1050.0,
            f3: 2500.0,
            bw1: 65.0,
            bw2: 110.0,
            bw3: 170.0,
            av: 0.85,
            af: 0.0,
            ah: 0.0,
            ff: 2000.0,
            fbw: 1000.0,
            dur_s: 0.072,
        },
        Ph::R => PhonemeFrame {
            f1: 420.0,
            f2: 1150.0,
            f3: 1620.0,
            bw1: 65.0,
            bw2: 100.0,
            bw3: 120.0,
            av: 0.88,
            af: 0.0,
            ah: 0.0,
            ff: 2000.0,
            fbw: 1000.0,
            dur_s: 0.088,
        },
        Ph::W => PhonemeFrame {
            f1: 300.0,
            f2: 720.0,
            f3: 2250.0,
            bw1: 60.0,
            bw2: 90.0,
            bw3: 160.0,
            av: 0.90,
            af: 0.0,
            ah: 0.0,
            ff: 2000.0,
            fbw: 1000.0,
            dur_s: 0.072,
        },
        Ph::Y => PhonemeFrame {
            f1: 280.0,
            f2: 2150.0,
            f3: 2900.0,
            bw1: 60.0,
            bw2: 100.0,
            bw3: 160.0,
            av: 0.90,
            af: 0.0,
            ah: 0.0,
            ff: 2000.0,
            fbw: 1000.0,
            dur_s: 0.068,
        },
    }
}

fn expand_phoneme(p: Ph, out: &mut Vec<PhonemeFrame>) {
    match p {
        Ph::AY => {
            let mut a = frame_for(Ph::AA);
            a.dur_s = 0.095;
            let mut b = frame_for(Ph::IY);
            b.dur_s = 0.075;
            out.push(a);
            out.push(b);
        }
        Ph::AW => {
            let mut a = frame_for(Ph::AA);
            a.dur_s = 0.095;
            let mut b = frame_for(Ph::UW);
            b.dur_s = 0.075;
            out.push(a);
            out.push(b);
        }
        Ph::EY => {
            let mut a = frame_for(Ph::EH);
            a.dur_s = 0.085;
            let mut b = frame_for(Ph::IY);
            b.dur_s = 0.070;
            out.push(a);
            out.push(b);
        }
        Ph::OW => {
            let mut a = frame_for(Ph::AO);
            a.f1 = 460.0;
            a.f2 = 960.0;
            a.dur_s = 0.095;
            let mut b = frame_for(Ph::UW);
            b.dur_s = 0.075;
            out.push(a);
            out.push(b);
        }
        Ph::OY => {
            let mut a = frame_for(Ph::AO);
            a.dur_s = 0.090;
            let mut b = frame_for(Ph::IY);
            b.dur_s = 0.075;
            out.push(a);
            out.push(b);
        }
        Ph::CH => {
            // Brief stop closure then sharp affricate frication
            let mut cl = frame_for(Ph::Sil);
            cl.dur_s = 0.042;
            out.push(cl);
            out.push(frame_for(Ph::CH));
        }
        Ph::P | Ph::T | Ph::K => {
            let mut cl = frame_for(Ph::Sil);
            cl.dur_s = 0.036;
            out.push(cl);
            out.push(frame_for(p));
        }
        Ph::D | Ph::G => {
            let mut cl = frame_for(Ph::Sil);
            cl.dur_s = 0.024;
            out.push(cl);
            out.push(frame_for(p));
        }
        _ => out.push(frame_for(p)),
    }
}

fn word_to_phonemes(word: &str) -> &'static [Ph] {
    match word {
        "zero" | "oh" => &[Ph::Z, Ph::IH, Ph::R, Ph::OW],
        "one" => &[Ph::W, Ph::AX, Ph::N],
        "two" => &[Ph::T, Ph::UW],
        "three" => &[Ph::TH, Ph::R, Ph::IY],
        "four" => &[Ph::F, Ph::AO, Ph::R],
        "five" => &[Ph::F, Ph::AY, Ph::V],
        "six" => &[Ph::S, Ph::IH, Ph::K, Ph::S],
        "seven" => &[Ph::S, Ph::EH, Ph::V, Ph::AX, Ph::N],
        "eight" => &[Ph::EY, Ph::T],
        "nine" => &[Ph::N, Ph::AY, Ph::N],
        "ten" => &[Ph::T, Ph::EH, Ph::N],
        "eleven" => &[Ph::IH, Ph::L, Ph::EH, Ph::V, Ph::AX, Ph::N],
        "twelve" => &[Ph::T, Ph::W, Ph::EH, Ph::L, Ph::V],
        "thirteen" => &[Ph::TH, Ph::ER, Ph::T, Ph::IY, Ph::N],
        "fourteen" => &[Ph::F, Ph::AO, Ph::R, Ph::T, Ph::IY, Ph::N],
        "fifteen" => &[Ph::F, Ph::IH, Ph::F, Ph::T, Ph::IY, Ph::N],
        "sixteen" => &[Ph::S, Ph::IH, Ph::K, Ph::S, Ph::T, Ph::IY, Ph::N],
        "seventeen" => &[Ph::S, Ph::EH, Ph::V, Ph::AX, Ph::N, Ph::T, Ph::IY, Ph::N],
        "eighteen" => &[Ph::EY, Ph::T, Ph::IY, Ph::N],
        "nineteen" => &[Ph::N, Ph::AY, Ph::N, Ph::T, Ph::IY, Ph::N],
        "twenty" => &[Ph::T, Ph::W, Ph::EH, Ph::N, Ph::T, Ph::IY],
        "thirty" => &[Ph::TH, Ph::ER, Ph::T, Ph::IY],
        "forty" => &[Ph::F, Ph::AO, Ph::R, Ph::T, Ph::IY],
        "fifty" => &[Ph::F, Ph::IH, Ph::F, Ph::T, Ph::IY],
        "sixty" => &[Ph::S, Ph::IH, Ph::K, Ph::S, Ph::T, Ph::IY],
        "seventy" => &[Ph::S, Ph::EH, Ph::V, Ph::AX, Ph::N, Ph::T, Ph::IY],
        "eighty" => &[Ph::EY, Ph::T, Ph::IY],
        "ninety" => &[Ph::N, Ph::AY, Ph::N, Ph::T, Ph::IY],
        "hundred" => &[Ph::HH, Ph::AX, Ph::N, Ph::D, Ph::R, Ph::AX, Ph::D],
        "thousand" => &[Ph::TH, Ph::AW, Ph::Z, Ph::AX, Ph::N, Ph::D],
        "point" => &[Ph::P, Ph::OY, Ph::N, Ph::T],
        "and" => &[Ph::AE, Ph::N, Ph::D],
        // Units
        "inch" => &[Ph::IH, Ph::N, Ph::CH],
        "inches" => &[Ph::IH, Ph::N, Ph::CH, Ph::IH, Ph::Z],
        "foot" => &[Ph::F, Ph::UH, Ph::T],
        "feet" => &[Ph::F, Ph::IY, Ph::T],
        "centimeter" => &[Ph::S, Ph::EH, Ph::N, Ph::T, Ph::AX, Ph::M, Ph::IY, Ph::T, Ph::ER],
        "centimeters" => {
            &[Ph::S, Ph::EH, Ph::N, Ph::T, Ph::AX, Ph::M, Ph::IY, Ph::T, Ph::ER, Ph::Z]
        }
        "meter" => &[Ph::M, Ph::IY, Ph::T, Ph::ER],
        "meters" => &[Ph::M, Ph::IY, Ph::T, Ph::ER, Ph::Z],
        _ => &[],
    }
}

fn is_unit_word(w: &str) -> bool {
    matches!(
        w,
        "inch" | "inches" | "foot" | "feet" | "centimeter" | "centimeters" | "meter" | "meters"
    )
}

pub fn number_to_words(n: u32) -> String {
    const ONES: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] =
        ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

    if n < 20 {
        return ONES[n as usize].to_string();
    }
    if n < 100 {
        let t = n / 10;
        let r = n % 10;
        return if r == 0 {
            TENS[t as usize].to_string()
        } else {
            format!("{} {}", TENS[t as usize], ONES[r as usize])
        };
    }
    if n < 1000 {
        let h = n / 100;
        let r = n % 100;
        return if r == 0 {
            format!("{} hundred", ONES[h as usize])
        } else {
            format!("{} hundred {}", ONES[h as usize], number_to_words(r))
        };
    }
    if n <= 9999 {
        let th = n / 1000;
        let r = n % 1000;
        return if r == 0 {
            format!("{} thousand", ONES[th as usize])
        } else {
            format!("{} thousand {}", ONES[th as usize], number_to_words(r))
        };
    }
    number_to_words(9999)
}

/// Convert a decimal value rounded to tenths into spoken words.
pub fn tenths_to_words(whole: u32, tenths: u32) -> String {
    if tenths == 0 {
        number_to_words(whole)
    } else {
        format!("{} point {}", number_to_words(whole), number_to_words(tenths % 10))
    }
}

/// Rosenberg glottal pulse derivative-like excitation for classic buzzy formant clarity.
#[inline]
fn glottal_sample(phase: f32) -> f32 {
    const OPEN_RISE: f32 = 0.40;
    const OPEN_FALL: f32 = 0.16;
    if phase < OPEN_RISE {
        let x = phase / OPEN_RISE;
        // Derivative of 0.5 * (1 - cos(pi * x)) -> proportional to sin(pi * x)
        (PI * x).sin() * 0.72
    } else if phase < OPEN_RISE + OPEN_FALL {
        let x = (phase - OPEN_RISE) / OPEN_FALL;
        // Sharp closing return gives crisp Fred-style harmonics
        -(PI * x * 0.5).sin() * 1.15
    } else {
        0.0
    }
}

struct Lfsr(u32);
impl Lfsr {
    fn next_f32(&mut self) -> f32 {
        let bit = ((self.0) ^ (self.0 >> 1) ^ (self.0 >> 21) ^ (self.0 >> 31)) & 1;
        self.0 = (self.0 >> 1) | (bit << 31);
        ((self.0 & 0xFFFF) as f32 / 32768.0) - 1.0
    }
}

/// Synthesize a spoken phrase (e.g., `"four inches"`) into mono 22050 Hz PCM in `[-1.0, 1.0]`.
pub fn synthesize_phrase_pcm(phrase: &str) -> Vec<f32> {
    let cleaned: String = phrase
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphabetic() || c.is_ascii_digit() || c == '.' || c == ' ' {
                c
            } else {
                ' '
            }
        })
        .collect();

    let raw_tokens: Vec<&str> = cleaned.split_whitespace().collect();
    if raw_tokens.is_empty() {
        return Vec::new();
    }

    // Expand digits into words if caller passed e.g. "4 inches"
    let mut words: Vec<String> = Vec::new();
    for tok in raw_tokens {
        if let Ok(n) = tok.parse::<u32>() {
            for w in number_to_words(n).split_whitespace() {
                words.push(w.to_string());
            }
        } else if let Some((a, b)) = tok.split_once('.') {
            if let (Ok(w_num), Ok(frac_char)) =
                (a.parse::<u32>(), b.chars().next().unwrap_or('0').to_string().parse::<u32>())
            {
                for w in tenths_to_words(w_num, frac_char).split_whitespace() {
                    words.push(w.to_string());
                }
            }
        } else {
            words.push(tok.to_string());
        }
    }

    // Split into prosodic groups: number segment(s) vs unit segment(s)
    // For "four inches": group 0 = ["four"] (145->85 Hz), 180 ms pause, group 1 = ["inches"] (136->104 Hz)
    struct Seg {
        frames: Vec<PhonemeFrame>,
        f0_start: f32,
        f0_end: f32,
    }

    let mut groups: Vec<(Vec<String>, bool)> = Vec::new();
    for w in words {
        let unit = is_unit_word(&w);
        if let Some((last_words, last_is_unit)) = groups.last_mut() {
            if *last_is_unit == unit {
                last_words.push(w);
                continue;
            }
        }
        groups.push((vec![w], unit));
    }

    let mut segments: Vec<Seg> = Vec::new();
    for (idx, (grp_words, unit)) in groups.iter().enumerate() {
        let mut frames = Vec::new();
        for (wi, w) in grp_words.iter().enumerate() {
            if wi > 0 {
                let mut gap = frame_for(Ph::Sil);
                gap.dur_s = WORD_GAP_S;
                frames.push(gap);
            }
            for &ph in word_to_phonemes(w) {
                expand_phoneme(ph, &mut frames);
            }
        }
        if frames.is_empty() {
            continue;
        }
        let (f0_start, f0_end) = if *unit {
            (136.0, 104.0)
        } else if idx == 0 {
            (145.0, 85.0)
        } else {
            (132.0, 96.0)
        };
        segments.push(Seg { frames, f0_start, f0_end });
    }

    if segments.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(SYNTH_SAMPLE_RATE as usize * 2);
    let mut r1 = Resonator::new();
    let mut r2 = Resonator::new();
    let mut r3 = Resonator::new();
    let mut r4 = Resonator::new();
    r4.set_pole(3500.0, 260.0);
    let mut fric_bp = Bandpass::new();
    let mut asp_bp = Bandpass::new();
    asp_bp.set_freq_bw(1650.0, 1600.0);
    let mut lfsr = Lfsr(0xACE1_u32);
    let mut phase: f32 = 0.0;

    // Gentle leading silence
    let lead_samples = (0.020 * SR_F) as usize;
    out.extend(std::iter::repeat_n(0.0, lead_samples));

    let mut cur = frame_for(Ph::Sil);
    let mut prev_out = 0.0f32;
    let coartic_coeff = 1.0 - (-1.0 / (COARTIC_S * 0.45 * SR_F)).exp();

    for (si, seg) in segments.iter().enumerate() {
        if si > 0 {
            // Exact deadpan pause between number and unit (180 ms)
            let pause_samples = (PAUSE_NUMBER_UNIT_S * SR_F) as usize;
            let sil = frame_for(Ph::Sil);
            for i in 0..pause_samples {
                // Fade out smoothly over first 10 ms to prevent clicks
                let fade = if i < 220 { 1.0 - (i as f32 / 220.0) } else { 0.0 };
                let s = prev_out * fade * 0.25;
                out.push(s);
                cur = cur.lerp(sil, coartic_coeff * 2.0);
            }
            r1 = Resonator::new();
            r2 = Resonator::new();
            r3 = Resonator::new();
            r4 = Resonator::new();
            r4.set_pole(3500.0, 260.0);
            prev_out = 0.0;
        }

        let total_seg_samples: usize =
            seg.frames.iter().map(|f| (f.dur_s * SR_F).round().max(1.0) as usize).sum();

        let mut seg_sample_idx: usize = 0;

        // Slightly pre-seed starting formant positions on first frame
        if let Some(first) = seg.frames.first() {
            cur.f1 = first.f1;
            cur.f2 = first.f2;
            cur.f3 = first.f3;
            cur.bw1 = first.bw1;
            cur.bw2 = first.bw2;
            cur.bw3 = first.bw3;
            cur.ff = first.ff;
            cur.fbw = first.fbw;
        }

        for target in &seg.frames {
            let n_samples = (target.dur_s * SR_F).round().max(1.0) as usize;
            for j in 0..n_samples {
                // Coarticulate smoothly between frames
                let alpha = if target.av == 0.0 && target.af == 0.0 && target.ah == 0.0 {
                    coartic_coeff * 2.5
                } else {
                    coartic_coeff
                };
                cur = cur.lerp(*target, alpha);

                let progress = seg_sample_idx as f32 / total_seg_samples.max(1) as f32;
                let f0 = seg.f0_start + (seg.f0_end - seg.f0_start) * progress;
                phase += f0 / SR_F;
                if phase >= 1.0 {
                    phase -= 1.0;
                }

                // Update resonators every 16 samples to keep CPU tiny while staying smooth
                if (seg_sample_idx & 15) == 0 || j == 0 {
                    r1.set_pole(cur.f1, cur.bw1);
                    r2.set_pole(cur.f2, cur.bw2);
                    r3.set_pole(cur.f3, cur.bw3);
                    fric_bp.set_freq_bw(cur.ff, cur.fbw);
                }

                let noise = lfsr.next_f32();
                let glot = glottal_sample(phase);

                // Voiced cascade branch: glottal + aspiration -> F1 -> F2 -> F3 -> F4
                let voiced_in = glot * cur.av + asp_bp.process(noise) * cur.ah * 0.25;
                let mut v_out = r1.process(voiced_in);
                v_out = r2.process(v_out);
                v_out = r3.process(v_out);
                v_out = r4.process(v_out);

                // Unvoiced parallel fricative/burst branch
                let f_out = fric_bp.process(noise) * cur.af * 0.45;

                // Subtle high-pass tilt / brightness so Fred buzz pops cleanly
                let mixed = v_out * 0.42 + f_out;
                let emphasized = mixed - 0.18 * prev_out;
                prev_out = mixed;

                out.push(emphasized);
                seg_sample_idx += 1;
            }
        }
    }

    // Trailing fade-out tail (40 ms)
    let tail_samples = (0.040 * SR_F) as usize;
    for i in 0..tail_samples {
        let fade = 1.0 - (i as f32 / tail_samples as f32);
        out.push(prev_out * fade * 0.2);
    }

    // Normalize peak to 0.85 with soft limiter safety
    let peak = out.iter().fold(0.0f32, |m, &s| if s.is_finite() { m.max(s.abs()) } else { m });
    if peak > 1e-5 {
        let gain = 0.85 / peak;
        for s in &mut out {
            let v = if s.is_finite() { *s * gain } else { 0.0 };
            *s = (v * 1.15).tanh().clamp(-0.95, 0.95) * 0.92;
        }
    }

    out
}
