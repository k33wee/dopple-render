//! Gesture tuning presets baked into the viewer URL as query parameters.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InteractionTuningProfile {
    Precision,
    #[default]
    Balanced,
    Fast,
}

impl InteractionTuningProfile {
    pub const ALL: [InteractionTuningProfile; 3] = [
        InteractionTuningProfile::Precision,
        InteractionTuningProfile::Balanced,
        InteractionTuningProfile::Fast,
    ];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            InteractionTuningProfile::Precision => "Precision",
            InteractionTuningProfile::Balanced => "Balanced",
            InteractionTuningProfile::Fast => "Fast",
        }
    }

    #[must_use]
    pub fn description(self) -> &'static str {
        match self {
            // Slower + tighter gesture thresholds for deliberate control.
            InteractionTuningProfile::Precision => {
                "Slower, tighter gestures for deliberate control"
            }
            // Default mixed profile for iPad Pencil + touch.
            InteractionTuningProfile::Balanced => {
                "A mix of responsiveness and stability for Pencil and touch"
            }
            // Quicker interactions + higher pan sensitivity.
            InteractionTuningProfile::Fast => "Quicker interactions and more pan sensitivity",
        }
    }

    #[must_use]
    pub fn query_string(self) -> &'static str {
        match self {
            InteractionTuningProfile::Precision => {
                "tap_ms=220&tap_move=9&double_tap_ms=260&double_tap_move=18&long_press_ms=420&drag_px=11&drag_px_touch=5&drag_px_pen=3&pan_scale=1.25&pinch_scale=0.85&pinch_activation_px=10&touch_pan_mode=two_finger"
            }
            InteractionTuningProfile::Balanced => {
                "tap_ms=250&tap_move=12&double_tap_ms=300&double_tap_move=24&long_press_ms=450&drag_px=14&drag_px_touch=6&drag_px_pen=4&pan_scale=1.7&pinch_scale=1.0&pinch_activation_px=12&touch_pan_mode=two_finger"
            }
            InteractionTuningProfile::Fast => {
                "tap_ms=300&tap_move=16&double_tap_ms=360&double_tap_move=32&long_press_ms=520&drag_px=18&drag_px_touch=8&drag_px_pen=5&pan_scale=2.15&pinch_scale=1.2&pinch_activation_px=14&touch_pan_mode=two_finger"
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::InteractionTuningProfile;

    #[test]
    fn profile_labels_are_stable() {
        assert_eq!(InteractionTuningProfile::Precision.label(), "Precision");
        assert_eq!(InteractionTuningProfile::Balanced.label(), "Balanced");
        assert_eq!(InteractionTuningProfile::Fast.label(), "Fast");
    }

    #[test]
    fn profile_all_contains_expected_order() {
        assert_eq!(
            InteractionTuningProfile::ALL,
            [
                InteractionTuningProfile::Precision,
                InteractionTuningProfile::Balanced,
                InteractionTuningProfile::Fast,
            ]
        );
    }

    #[test]
    fn profile_query_strings_contain_required_parameters() {
        for profile in InteractionTuningProfile::ALL {
            let qs = profile.query_string();
            for parameter in [
                "tap_ms=",
                "tap_move=",
                "double_tap_ms=",
                "double_tap_move=",
                "long_press_ms=",
                "drag_px=",
                "drag_px_touch=",
                "drag_px_pen=",
                "pan_scale=",
                "pinch_scale=",
                "pinch_activation_px=",
                "touch_pan_mode=two_finger",
            ] {
                assert!(qs.contains(parameter), "{profile:?} lacks {parameter}");
            }
        }
    }

    #[test]
    fn profile_query_strings_are_distinct() {
        let p = InteractionTuningProfile::Precision.query_string();
        let b = InteractionTuningProfile::Balanced.query_string();
        let f = InteractionTuningProfile::Fast.query_string();
        assert_ne!(p, b);
        assert_ne!(b, f);
        assert_ne!(p, f);
    }
}
