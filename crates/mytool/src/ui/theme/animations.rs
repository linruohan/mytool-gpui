//! # Animations Module
//!
//! Unified animation durations and easing helpers.
//! Keeping these tokens in one module avoids ad-hoc timing values across views.

/// Animation and transition utilities.
pub struct Animations;

impl Animations {
    /// Fast transition duration in milliseconds (hover/press feedback).
    pub const DURATION_FAST: u64 = 150;
    /// Normal transition duration in milliseconds (selection/expand).
    pub const DURATION_NORMAL: u64 = 200;
    /// Slow transition duration in milliseconds (larger layout changes).
    pub const DURATION_SLOW: u64 = 300;

    /// Standard ease-in-out curve for symmetric transitions.
    pub fn ease_in_out() -> &'static str {
        "cubic-bezier(0.4, 0.0, 0.2, 1.0)"
    }

    /// Ease-out curve for elements entering or responding to input.
    pub fn ease_out() -> &'static str {
        "cubic-bezier(0.0, 0.0, 0.2, 1.0)"
    }

    /// Ease-in curve for elements leaving the screen.
    pub fn ease_in() -> &'static str {
        "cubic-bezier(0.4, 0.0, 1.0, 1.0)"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_are_ordered_fast_normal_slow() {
        assert!(Animations::DURATION_FAST < Animations::DURATION_NORMAL);
        assert!(Animations::DURATION_NORMAL < Animations::DURATION_SLOW);
        assert_eq!(Animations::DURATION_FAST, 150);
        assert_eq!(Animations::DURATION_NORMAL, 200);
        assert_eq!(Animations::DURATION_SLOW, 300);
    }

    #[test]
    fn easing_curves_are_valid_cubic_beziers() {
        for curve in [Animations::ease_in_out(), Animations::ease_out(), Animations::ease_in()] {
            assert!(curve.starts_with("cubic-bezier("));
            assert!(curve.ends_with(')'));
            assert_eq!(curve.matches(',').count(), 3);
        }
    }
}
