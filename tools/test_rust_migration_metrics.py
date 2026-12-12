#!/usr/bin/env python3
"""Regression tests for the production Rust SLOC scanner."""

from __future__ import annotations

import unittest

from rust_migration_metrics import count_rust_sloc, rust_test_module_ranges


class RustMigrationMetricsTests(unittest.TestCase):
    def test_production_after_inline_test_module_is_counted(self) -> None:
        source = """pub fn before() {}
#[cfg(test)]
mod tests {
    #[test]
    fn handles_json() {
        let json = r#"{\"closing_brace\": \"}\"}"#;
        assert!(json.contains(\"closing_brace\"));
    }
}
pub fn after() {}
"""
        self.assertEqual(count_rust_sloc(source), 2)

    def test_multiple_test_modules_and_nested_comments_are_skipped(self) -> None:
        source = """pub fn before() {}
#[cfg(test)]
mod first_tests {
    const BRACE: &str = \"}\";
}
/* production comment */
pub fn between() {}
#[cfg(test)]
#[allow(dead_code)]
mod second_tests {
    /* outer comment { /* nested comment } */ still comment */
    #[test]
    fn char_brace() {
        let brace = '}';
        let lifetime: &'static str = \"safe\";
        assert_eq!(brace, '}');
    }
}
pub fn after() {}
"""
        self.assertEqual(count_rust_sloc(source), 3)

    def test_only_cfg_test_modules_are_excluded(self) -> None:
        source = """mod production {
    pub fn run() {}
}
pub fn after() {}
"""
        self.assertEqual(count_rust_sloc(source), 4)
        self.assertEqual(rust_test_module_ranges(source), [])

    def test_test_module_range_includes_attribute_and_balanced_body(self) -> None:
        source = """pub fn before() {}
#[cfg(test)]
mod tests {
    fn braces() {
        let raw = r###\"{ nested { braces } }\"###;
    }
}
pub fn after() {}
"""
        ranges = rust_test_module_ranges(source)
        self.assertEqual(len(ranges), 1)
        start, end = ranges[0]
        self.assertTrue(source[start:end].startswith("#[cfg(test)]"))
        self.assertTrue(source[start:end].rstrip().endswith("}"))
        self.assertEqual(count_rust_sloc(source), 2)


if __name__ == "__main__":
    unittest.main()
