//! Small deterministic math helpers ported from the legacy GameMath utility.

/// Applies acceleration over an elapsed-time interval.
///
/// The function intentionally does not clamp the result: callers own the
/// simulation limits, matching the original utility's behavior.
#[inline]
pub fn speed(mut speed: f32, acceleration: f32, elapsed: f32) -> f32 {
    if acceleration != 0.0 {
        speed += acceleration * elapsed;
    }
    speed
}

/// Constrains value to the inclusive [min, max] interval.
///
/// As in the legacy implementation, the lower bound is checked first.
#[inline]
pub fn gate(min: f32, value: f32, max: f32) -> f32 {
    if value < min {
        min
    } else if value > max {
        max
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_applies_acceleration_using_elapsed_time() {
        assert_eq!(speed(3.0, 2.0, 0.5), 4.0);
    }

    #[test]
    fn speed_with_zero_acceleration_is_unchanged() {
        assert_eq!(speed(3.0, 0.0, 99.0), 3.0);
    }

    #[test]
    fn gate_clamps_both_bounds_and_keeps_middle_values() {
        assert_eq!(gate(1.0, -2.0, 5.0), 1.0);
        assert_eq!(gate(1.0, 3.0, 5.0), 3.0);
        assert_eq!(gate(1.0, 8.0, 5.0), 5.0);
    }
}
