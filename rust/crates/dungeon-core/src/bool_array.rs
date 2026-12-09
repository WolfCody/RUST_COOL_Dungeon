//! Safe slice-based equivalents of the legacy BArray helper operations.
//!
//! Unlike the Java implementation, these functions reject mismatched input
//! lengths instead of risking an out-of-bounds access.

/// Error returned when input/output slices do not have compatible lengths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrayError {
    LengthMismatch,
    InvalidRange,
}

impl core::fmt::Display for ArrayError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::LengthMismatch => f.write_str("boolean array lengths do not match"),
            Self::InvalidRange => f.write_str("requested range is outside the array"),
        }
    }
}

impl std::error::Error for ArrayError {}

/// Fills a boolean slice with false.
#[inline]
pub fn set_false(values: &mut [bool]) {
    values.fill(false);
}

/// Writes the element-wise AND of a and b into out.
pub fn and(a: &[bool], b: &[bool], out: &mut [bool]) -> Result<(), ArrayError> {
    check_lengths(a.len(), b.len(), out.len())?;
    for ((dst, left), right) in out.iter_mut().zip(a).zip(b) {
        *dst = *left && *right;
    }
    Ok(())
}

/// Writes the element-wise OR of a and b into out.
pub fn or(a: &[bool], b: &[bool], out: &mut [bool]) -> Result<(), ArrayError> {
    or_range(a, b, 0, a.len(), out)
}

/// Writes an OR operation for length elements starting at offset.
pub fn or_range(
    a: &[bool],
    b: &[bool],
    offset: usize,
    length: usize,
    out: &mut [bool],
) -> Result<(), ArrayError> {
    let end = offset.checked_add(length).ok_or(ArrayError::InvalidRange)?;
    if end > a.len() || end > b.len() || end > out.len() {
        return Err(ArrayError::InvalidRange);
    }
    for index in offset..end {
        out[index] = a[index] || b[index];
    }
    Ok(())
}

/// Writes the element-wise NOT of values into out.
pub fn not(values: &[bool], out: &mut [bool]) -> Result<(), ArrayError> {
    if values.len() != out.len() {
        return Err(ArrayError::LengthMismatch);
    }
    for (dst, value) in out.iter_mut().zip(values) {
        *dst = !*value;
    }
    Ok(())
}

/// Marks entries equal to needle.
pub fn is(values: &[i32], out: &mut [bool], needle: i32) -> Result<(), ArrayError> {
    compare(values, out, |value| value == needle)
}

/// Marks entries unequal to needle.
pub fn is_not(values: &[i32], out: &mut [bool], needle: i32) -> Result<(), ArrayError> {
    compare(values, out, |value| value != needle)
}

/// Marks entries contained in needles.
pub fn is_one_of(values: &[i32], out: &mut [bool], needles: &[i32]) -> Result<(), ArrayError> {
    compare(values, out, |value| needles.contains(&value))
}

/// Marks entries not contained in needles.
pub fn is_not_one_of(values: &[i32], out: &mut [bool], needles: &[i32]) -> Result<(), ArrayError> {
    compare(values, out, |value| !needles.contains(&value))
}

fn compare(
    values: &[i32],
    out: &mut [bool],
    predicate: impl Fn(i32) -> bool,
) -> Result<(), ArrayError> {
    if values.len() != out.len() {
        return Err(ArrayError::LengthMismatch);
    }
    for (dst, value) in out.iter_mut().zip(values.iter().copied()) {
        *dst = predicate(value);
    }
    Ok(())
}

fn check_lengths(a: usize, b: usize, out: usize) -> Result<(), ArrayError> {
    if a == b && a == out {
        Ok(())
    } else {
        Err(ArrayError::LengthMismatch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boolean_operations_write_into_reused_buffers() {
        let a = [true, false, true];
        let b = [true, true, false];
        let mut out = [false; 3];

        and(&a, &b, &mut out).unwrap();
        assert_eq!(out, [true, false, false]);

        or(&a, &b, &mut out).unwrap();
        assert_eq!(out, [true, true, true]);

        not(&a, &mut out).unwrap();
        assert_eq!(out, [false, true, false]);
    }

    #[test]
    fn ranged_or_only_updates_the_requested_window() {
        let a = [true, false, false, true];
        let b = [false, true, false, false];
        let mut out = [true; 4];

        or_range(&a, &b, 1, 2, &mut out).unwrap();
        assert_eq!(out, [true, true, false, true]);
    }

    #[test]
    fn integer_predicates_cover_membership_and_non_membership() {
        let values = [1, 2, 3, 2];
        let mut out = [false; 4];

        is(&values, &mut out, 2).unwrap();
        assert_eq!(out, [false, true, false, true]);

        is_one_of(&values, &mut out, &[1, 3]).unwrap();
        assert_eq!(out, [true, false, true, false]);

        is_not_one_of(&values, &mut out, &[1, 3]).unwrap();
        assert_eq!(out, [false, true, false, true]);
    }

    #[test]
    fn mismatched_lengths_are_reported() {
        let mut out = [false; 1];
        assert_eq!(
            and(&[true, false], &[true, false], &mut out),
            Err(ArrayError::LengthMismatch)
        );
    }

    #[test]
    fn set_false_clears_a_reused_buffer() {
        let mut values = [true, false, true];
        set_false(&mut values);
        assert_eq!(values, [false, false, false]);
    }
}
