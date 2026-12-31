//! Core logic for additional *One Bad App* recreations (`iScale`, `Is It My Birthday?`).

pub mod birthday;
pub mod scale;

#[cfg(test)]
mod tests {
    use super::birthday::{check_birthday, days_in_month, synthesize_picker_tick_pcm};
    use super::scale::{synthesize_crunch_pcm, ScaleEngine, ScaleMode, ScaleState, ScaleUnit};

    #[test]
    fn scale_adult_overload_cracks_and_increments_counter() {
        let mut engine = ScaleEngine::new();
        engine.set_mode(ScaleMode::AdultOverload);
        engine.set_target_lb(175.0);

        let mut cracked = false;
        for _ in 0..80 {
            let snap = engine.step(0.016);
            if snap.just_cracked {
                cracked = true;
                assert_eq!(snap.state, ScaleState::CrackedBlack);
                assert_eq!(snap.iphones_destroyed, 1);
                break;
            }
        }
        assert!(cracked, "adult load should shatter screen past 140 lb");

        let reset = engine.replace_iphone();
        assert_eq!(reset.state, ScaleState::Intact);
        assert_eq!(reset.iphones_destroyed, 1);
        assert_eq!(reset.displayed_lb, 0.0);
    }

    #[test]
    fn scale_baby_mode_never_cracks() {
        let mut engine = ScaleEngine::new();
        engine.set_mode(ScaleMode::BabyMode);
        engine.set_target_lb(16.0);
        let mut last = engine.snapshot(false);
        for _ in 0..120 {
            last = engine.step(0.016);
            assert_eq!(last.state, ScaleState::Intact);
        }
        assert!((last.displayed_lb - 16.0).abs() < 0.25);
        engine.set_unit(ScaleUnit::Kilograms);
        assert!((engine.displayed_value() - 7.257).abs() < 0.2);
    }

    #[test]
    fn scale_crunch_and_picker_tick_audio_are_valid() {
        for (name, pcm) in
            [("crunch", synthesize_crunch_pcm()), ("tick", synthesize_picker_tick_pcm())]
        {
            assert!(!pcm.is_empty(), "{name} PCM must not be empty");
            let mut max_abs = 0.0_f32;
            for &s in &pcm {
                assert!(s.is_finite(), "{name} PCM contains NaN/Inf");
                max_abs = max_abs.max(s.abs());
            }
            assert!(max_abs > 0.1 && max_abs <= 0.95, "{name} bad peak={max_abs}");
        }
    }

    #[test]
    fn birthday_logic_edge_cases() {
        assert_eq!(days_in_month(2), 29);
        assert_eq!(days_in_month(4), 30);
        assert_eq!(days_in_month(12), 31);

        let exact = check_birthday(7, 4, 7, 4, 2026, None);
        assert!(exact.is_birthday);
        assert_eq!(exact.days_until, 0);
        assert_eq!(exact.headline, "Today is your birthday!");

        let miss = check_birthday(7, 4, 7, 5, 2026, None);
        assert!(!miss.is_birthday);
        assert_eq!(miss.days_until, 364);
        assert_eq!(miss.headline, "Today is not your birthday.");

        let named = check_birthday(1, 1, 12, 31, 2026, Some("Julian"));
        assert!(!named.is_birthday);
        assert_eq!(named.days_until, 1);
        assert_eq!(named.headline, "Julian, today is not your birthday.");
        assert_eq!(named.detail, "1 day remaining.");

        let leap_exact = check_birthday(2, 29, 2, 29, 2024, None);
        assert!(leap_exact.is_birthday);

        let non_leap = check_birthday(2, 29, 3, 1, 2025, None);
        assert!(!non_leap.is_birthday);
        assert_eq!(non_leap.days_until, 364);
    }
}
