#!/usr/bin/env python3
"""Report production source-line share for the incremental Rust migration.

The scanner counts non-empty, non-comment-only source lines. It deliberately
uses a fixed set of production roots and excludes generated/build/test trees,
so repeated reports on the same commit use the same denominator.
"""

from __future__ import annotations

from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
INTERIM_TARGET_SHARE = 75.0
FINAL_TARGET_SHARE = 100.0
SOURCE_ROOTS = (
    "rust",
    "core/src",
    "SPD-classes/src",
    "android/src",
    "services",
)
EXTENSIONS = {
    ".rs": "Rust",
    ".java": "Java",
    ".kt": "Kotlin",
    ".kts": "Kotlin",
    ".c": "C",
    ".h": "C/C++",
    ".cc": "C++",
    ".cpp": "C++",
    ".hpp": "C++",
    ".m": "Objective-C",
    ".mm": "Objective-C++",
    ".swift": "Swift",
}
EXCLUDED_PARTS = {
    ".git",
    ".gradle",
    "build",
    "target",
    "generated",
    "gen",
    "test",
    "tests",
    "androidTest",
    "testFixtures",
}


def is_comment_only(line: str, in_block_comment: bool) -> tuple[bool, bool]:
    """Recognize common // and /* */ comment-only lines."""
    stripped = line.strip()
    if not stripped:
        return True, in_block_comment

    if in_block_comment:
        end = stripped.find("*/")
        if end == -1:
            return True, True
        stripped = stripped[end + 2 :].strip()
        in_block_comment = False
        if not stripped:
            return True, False

    while stripped.startswith("/*"):
        end = stripped.find("*/", 2)
        if end == -1:
            return True, True
        stripped = stripped[end + 2 :].strip()
        if not stripped:
            return True, False

    if stripped.startswith("//"):
        return True, in_block_comment
    return False, in_block_comment


def count_sloc(path: Path) -> int:
    total = 0
    in_block_comment = False
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        # Rust unit tests commonly live in an inline #[cfg(test)] module.
        # Stop at that module so test-only lines do not inflate Rust's share.
        if path.suffix.lower() == ".rs" and line.strip() == "#[cfg(test)]":
            break
        is_comment, in_block_comment = is_comment_only(line, in_block_comment)
        if not is_comment:
            total += 1
    return total


def main() -> None:
    counts: dict[str, int] = defaultdict(int)
    seen: set[Path] = set()

    for root_name in SOURCE_ROOTS:
        source_root = ROOT / root_name
        if not source_root.exists():
            continue
        for path in source_root.rglob("*"):
            if not path.is_file() or path.suffix.lower() not in EXTENSIONS:
                continue
            relative = path.relative_to(ROOT)
            if any(part in EXCLUDED_PARTS for part in relative.parts):
                continue
            if path in seen:
                continue
            seen.add(path)
            counts[EXTENSIONS[path.suffix.lower()]] += count_sloc(path)

    rust_sloc = counts.get("Rust", 0)
    non_rust_sloc = sum(value for language, value in counts.items() if language != "Rust")
    total_sloc = rust_sloc + non_rust_sloc
    rust_share = (100.0 * rust_sloc / total_sloc) if total_sloc else 0.0

    print("Production source-line inventory (non-empty, non-comment-only lines)")
    for language in sorted(counts):
        print(f"  {language:14} {counts[language]:>10,}")
    print(f"  {'Non-Rust':14} {non_rust_sloc:>10,}")
    print(f"  {'Total':14} {total_sloc:>10,}")
    print(
        f"Rust share: {rust_share:.2f}% "
        f"(interim target: {INTERIM_TARGET_SHARE:.2f}%; "
        f"final target: {FINAL_TARGET_SHARE:.2f}%)"
    )
    if rust_share < INTERIM_TARGET_SHARE:
        print(
            "Gap to interim milestone: "
            f"{INTERIM_TARGET_SHARE - rust_share:.2f} percentage points"
        )
    elif rust_share < FINAL_TARGET_SHARE:
        print("Interim milestone reached; final migration remains outstanding.")


if __name__ == "__main__":
    main()
