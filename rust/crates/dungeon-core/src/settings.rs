//! Platform-neutral preference storage and validation matching the legacy GameSettings rules.
//!
//! Android persistence remains the responsibility of the platform adapter. This module
//! models typed values, defaults, range repair, and Java-compatible string length checks.

use std::collections::BTreeMap;

/// A value supported by the legacy preferences API.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreferenceValue {
    Integer(i32),
    Long(i64),
    Boolean(bool),
    String(String),
}

/// In-memory settings store with the same read/default/repair semantics as GameSettings.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsStore {
    values: BTreeMap<String, PreferenceValue>,
}

impl SettingsStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn contains(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    pub fn value(&self, key: &str) -> Option<&PreferenceValue> {
        self.values.get(key)
    }

    pub fn put_int(&mut self, key: impl Into<String>, value: i32) {
        self.values
            .insert(key.into(), PreferenceValue::Integer(value));
    }

    pub fn put_long(&mut self, key: impl Into<String>, value: i64) {
        self.values.insert(key.into(), PreferenceValue::Long(value));
    }

    pub fn put_boolean(&mut self, key: impl Into<String>, value: bool) {
        self.values
            .insert(key.into(), PreferenceValue::Boolean(value));
    }

    pub fn put_string(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.values
            .insert(key.into(), PreferenceValue::String(value.into()));
    }

    pub fn get_int(&mut self, key: &str, default: i32) -> i32 {
        self.get_int_range(key, default, i32::MIN, i32::MAX)
    }

    /// Read an integer, clamping and persisting out-of-range values as Java GameSettings does.
    pub fn get_int_range(&mut self, key: &str, default: i32, min: i32, max: i32) -> i32 {
        if min > max {
            return default;
        }

        match self.values.get(key) {
            Some(PreferenceValue::Integer(value)) => {
                let repaired = (*value).clamp(min, max);
                if repaired != *value {
                    self.put_int(key, repaired);
                }
                repaired
            }
            _ => {
                self.put_int(key, default);
                default
            }
        }
    }

    pub fn get_long(&mut self, key: &str, default: i64) -> i64 {
        self.get_long_range(key, default, i64::MIN, i64::MAX)
    }

    /// Read a long, clamping and persisting out-of-range values.
    pub fn get_long_range(&mut self, key: &str, default: i64, min: i64, max: i64) -> i64 {
        if min > max {
            return default;
        }

        match self.values.get(key) {
            Some(PreferenceValue::Long(value)) => {
                let repaired = (*value).clamp(min, max);
                if repaired != *value {
                    self.put_long(key, repaired);
                }
                repaired
            }
            _ => {
                self.put_long(key, default);
                default
            }
        }
    }

    /// Read a boolean. Missing or wrongly typed values use the default.
    pub fn get_boolean(&self, key: &str, default: bool) -> bool {
        match self.values.get(key) {
            Some(PreferenceValue::Boolean(value)) => *value,
            _ => default,
        }
    }

    pub fn get_string(&mut self, key: &str, default: &str) -> String {
        self.get_string_max(key, default, usize::MAX)
    }

    /// Read a string, replacing values that exceed the maximum Java UTF-16 length.
    pub fn get_string_max(&mut self, key: &str, default: &str, max_utf16_units: usize) -> String {
        match self.values.get(key) {
            Some(PreferenceValue::String(value))
                if value.encode_utf16().count() <= max_utf16_units =>
            {
                value.clone()
            }
            Some(PreferenceValue::String(_)) | None => {
                self.put_string(key, default);
                default.to_owned()
            }
            Some(_) => {
                self.put_string(key, default);
                default.to_owned()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PreferenceValue, SettingsStore};

    #[test]
    fn integer_reads_apply_defaults_and_persist_clamped_values() {
        let mut settings = SettingsStore::new();
        assert_eq!(settings.get_int_range("brightness", 0, -2, 2), 0);

        settings.put_int("brightness", 9);
        assert_eq!(settings.get_int_range("brightness", 0, -2, 2), 2);
        assert_eq!(
            settings.value("brightness"),
            Some(&PreferenceValue::Integer(2))
        );
    }

    #[test]
    fn long_reads_clamp_both_bounds() {
        let mut settings = SettingsStore::new();
        settings.put_long("last_daily", -10);
        assert_eq!(settings.get_long_range("last_daily", 0, 0, 100), 0);
        assert_eq!(
            settings.value("last_daily"),
            Some(&PreferenceValue::Long(0))
        );
    }

    #[test]
    fn boolean_reads_use_default_for_missing_or_wrong_type() {
        let mut settings = SettingsStore::new();
        assert!(settings.get_boolean("vibration", true));
        settings.put_string("vibration", "yes");
        assert!(!settings.get_boolean("vibration", false));
    }

    #[test]
    fn strings_use_java_utf16_length_and_repair_oversized_values() {
        let mut settings = SettingsStore::new();
        settings.put_string("seed", "123456789012345678901");
        assert_eq!(settings.get_string_max("seed", "", 20), "");
        assert_eq!(
            settings.value("seed"),
            Some(&PreferenceValue::String(String::new()))
        );

        settings.put_string("label", "🦊");
        assert_eq!(settings.get_string_max("label", "fallback", 2), "🦊");
        assert_eq!(settings.get_string_max("label", "fallback", 1), "fallback");
    }

    #[test]
    fn wrong_string_type_uses_default_and_repairs_value() {
        let mut settings = SettingsStore::new();
        settings.put_int("language", 3);
        assert_eq!(settings.get_string("language", "en"), "en");
        assert_eq!(
            settings.value("language"),
            Some(&PreferenceValue::String("en".to_owned()))
        );
    }
}
