use hole_core::{HoleAppEngine, MeasurementEvent, MeasurementMode, Rounding, Unit};
use js_sys::{Object, Reflect};
use suite_core::birthday::{check_birthday, days_in_month, synthesize_picker_tick_pcm};
use suite_core::scale::{synthesize_crunch_pcm, ScaleEngine, ScaleMode, ScaleSnapshot, ScaleUnit};
use wasm_bindgen::prelude::*;

fn event_to_js(ev: MeasurementEvent) -> JsValue {
    let obj = Object::new();
    let _ = Reflect::set(&obj, &"depth_m".into(), &JsValue::from_f64(ev.depth_m));
    let _ = Reflect::set(&obj, &"primary".into(), &JsValue::from_str(&ev.primary));
    let _ = Reflect::set(&obj, &"suffix".into(), &JsValue::from_str(&ev.suffix));
    let _ = Reflect::set(&obj, &"spoken_phrase".into(), &JsValue::from_str(&ev.spoken_phrase));
    let _ = Reflect::set(&obj, &"source".into(), &JsValue::from_str(&ev.source));
    obj.into()
}

fn scale_snap_to_js(s: ScaleSnapshot) -> JsValue {
    let obj = Object::new();
    let _ = Reflect::set(&obj, &"displayed_lb".into(), &JsValue::from_f64(s.displayed_lb));
    let _ = Reflect::set(&obj, &"displayed_value".into(), &JsValue::from_f64(s.displayed_value));
    let _ = Reflect::set(&obj, &"target_lb".into(), &JsValue::from_f64(s.target_lb));
    let _ = Reflect::set(&obj, &"angle_deg".into(), &JsValue::from_f64(s.angle_deg));
    let _ = Reflect::set(&obj, &"state".into(), &JsValue::from_str(s.state.as_str()));
    let _ = Reflect::set(&obj, &"just_cracked".into(), &JsValue::from_bool(s.just_cracked));
    let _ = Reflect::set(
        &obj,
        &"iphones_destroyed".into(),
        &JsValue::from_f64(f64::from(s.iphones_destroyed)),
    );
    obj.into()
}

#[wasm_bindgen]
pub struct WasmHoleEngine {
    inner: HoleAppEngine,
}

impl Default for WasmHoleEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl WasmHoleEngine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self { inner: HoleAppEngine::new() }
    }

    pub fn set_mode(&mut self, mode: &str) {
        self.inner.set_mode(MeasurementMode::from_str_loose(mode));
    }

    pub fn set_unit(&mut self, unit: &str) {
        self.inner.set_unit(Unit::from_str_loose(unit));
    }

    pub fn set_whole_rounding(&mut self, whole: bool) {
        self.inner.set_rounding(if whole { Rounding::Whole } else { Rounding::Tenths });
    }

    pub fn push_accel(&mut self, t_ms: f64, ax: f64, ay: f64, az: f64) -> JsValue {
        match self.inner.push_accel(t_ms, ax, ay, az) {
            Some(ev) => event_to_js(ev),
            None => JsValue::NULL,
        }
    }

    pub fn measure_pebble_elapsed(&mut self, elapsed_ms: f64) -> JsValue {
        event_to_js(self.inner.measure_pebble_elapsed(elapsed_ms))
    }

    pub fn trigger_gag_four_inches(&self) -> JsValue {
        event_to_js(self.inner.trigger_gag_four_inches())
    }

    pub fn simulate_drop_inches(&self, inches: f64) -> JsValue {
        event_to_js(self.inner.simulate_drop_inches(inches))
    }

    pub fn start_acoustic(&mut self, sample_rate: u32) {
        self.inner.start_acoustic(sample_rate);
    }

    pub fn push_acoustic_frame(&mut self, samples: &[f32]) -> JsValue {
        match self.inner.push_acoustic_frame(samples) {
            Some(ev) => event_to_js(ev),
            None => JsValue::NULL,
        }
    }

    pub fn stop_acoustic(&mut self) {
        self.inner.stop_acoustic();
    }

    pub fn state_label(&self) -> String {
        self.inner.state_label().to_string()
    }

    pub fn reset(&mut self) {
        self.inner.reset();
    }
}

#[wasm_bindgen]
pub struct WasmScaleEngine {
    inner: ScaleEngine,
}

impl Default for WasmScaleEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl WasmScaleEngine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self { inner: ScaleEngine::new() }
    }

    pub fn set_mode(&mut self, mode: &str) {
        self.inner.set_mode(ScaleMode::from_str_loose(mode));
    }

    pub fn set_unit(&mut self, unit: &str) {
        self.inner.set_unit(ScaleUnit::from_str_loose(unit));
    }

    pub fn set_target_lb(&mut self, lb: f64) {
        self.inner.set_target_lb(lb);
    }

    pub fn apply_touch_pressure(&mut self, norm_0_to_1: f64, touch_count: u32) {
        self.inner.apply_touch_pressure(norm_0_to_1, touch_count);
    }

    pub fn step(&mut self, dt_s: f64) -> JsValue {
        scale_snap_to_js(self.inner.step(dt_s))
    }

    pub fn replace_iphone(&mut self) -> JsValue {
        scale_snap_to_js(self.inner.replace_iphone())
    }

    pub fn snapshot(&self) -> JsValue {
        scale_snap_to_js(self.inner.snapshot(false))
    }
}

#[wasm_bindgen]
pub fn synthesize_phrase_pcm(phrase: &str) -> Vec<f32> {
    hole_core::synth::synthesize_phrase_pcm(phrase)
}

#[wasm_bindgen]
pub fn synth_sample_rate() -> u32 {
    hole_core::synth::SYNTH_SAMPLE_RATE
}

#[wasm_bindgen]
pub fn synthesize_crunch_pcm_js() -> Vec<f32> {
    synthesize_crunch_pcm()
}

#[wasm_bindgen]
pub fn synthesize_picker_tick_pcm_js() -> Vec<f32> {
    synthesize_picker_tick_pcm()
}

#[wasm_bindgen]
pub fn days_in_month_js(month: u8) -> u8 {
    days_in_month(month)
}

#[wasm_bindgen]
pub fn check_birthday_js(
    birth_month: u8,
    birth_day: u8,
    today_month: u8,
    today_day: u8,
    today_year: i32,
    name: Option<String>,
) -> JsValue {
    let res =
        check_birthday(birth_month, birth_day, today_month, today_day, today_year, name.as_deref());
    let obj = Object::new();
    let _ = Reflect::set(&obj, &"is_birthday".into(), &JsValue::from_bool(res.is_birthday));
    let _ = Reflect::set(&obj, &"days_until".into(), &JsValue::from_f64(f64::from(res.days_until)));
    let _ = Reflect::set(&obj, &"headline".into(), &JsValue::from_str(&res.headline));
    let _ = Reflect::set(&obj, &"detail".into(), &JsValue::from_str(&res.detail));
    obj.into()
}
