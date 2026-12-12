#!/usr/bin/env python3
"""Report production source-line share for the incremental Rust migration.

The scanner counts non-empty, non-comment-only source lines. It deliberately
uses a fixed set of production roots and excludes generated/build/test trees.
Rust inline `#[cfg(test)] mod ... { }` items are excluded as complete modules,
without truncating production code that appears later in the same source file.
"""

from __future__ import annotations

from collections import defaultdict
from pathlib import Path
import re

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

_TEST_MODULE = re.compile(
    r"#\s*\[\s*cfg\s*\(\s*test\s*\)\s*\]"
    r"\s*(?:(?:#\s*\[[^\]]*\])\s*)*"
    r"(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+[A-Za-z_]\w*\s*\{"
)


def _rust_code_mask(source: str) -> str:
    """Replace Rust comments and string/char literal contents with spaces.

    Newlines and source offsets are preserved. This makes brace matching safe
    for test modules that contain JSON, format strings, raw strings, or braces
    inside nested block comments.
    """
    masked = list(source)
    i = 0
    block_depth = 0
    mode = "code"
    raw_terminator = ""

    def blank(start: int, end: int) -> None:
        for position in range(start, end):
            if source[position] != "\n":
                masked[position] = " "

    while i < len(source):
        if mode == "line_comment":
            if source[i] == "\n":
                mode = "code"
            else:
                masked[i] = " "
            i += 1
            continue

        if mode == "block_comment":
            if source.startswith("/*", i):
                blank(i, i + 2)
                block_depth += 1
                i += 2
            elif source.startswith("*/", i):
                blank(i, i + 2)
                block_depth -= 1
                i += 2
                if block_depth == 0:
                    mode = "code"
            else:
                if source[i] != "\n":
                    masked[i] = " "
                i += 1
            continue

        if mode == "string":
            if source[i] == "\\":
                blank(i, min(i + 2, len(source)))
                i += 2
            elif source[i] == '"':
                masked[i] = " "
                i += 1
                mode = "code"
            else:
                if source[i] != "\n":
                    masked[i] = " "
                i += 1
            continue

        if mode == "raw_string":
            if source.startswith(raw_terminator, i):
                blank(i, i + len(raw_terminator))
                i += len(raw_terminator)
                mode = "code"
            else:
                if source[i] != "\n":
                    masked[i] = " "
                i += 1
            continue

        # Code mode.
        if source.startswith("//", i):
            blank(i, i + 2)
            i += 2
            mode = "line_comment"
            continue
        if source.startswith("/*", i):
            blank(i, i + 2)
            i += 2
            block_depth = 1
            mode = "block_comment"
            continue

        raw = re.match(r"(?:br|cr|r)(#{0,})\"", source[i:])
        if raw:
            hashes = raw.group(1)
            prefix_length = len(raw.group(0))
            blank(i, i + prefix_length)
            raw_terminator = '"' + hashes
            i += prefix_length
            mode = "raw_string"
            continue

        if source[i] == '"':
            masked[i] = " "
            i += 1
            mode = "string"
            continue

        if source[i] == "'":
            # A Rust char literal has exactly one scalar/escape followed by
            # a closing quote. Lifetimes such as 'a and 'static are left alone.
            end = i + 1
            if end < len(source) and source[end] == "\\":
                end += 1
                if source.startswith("u{", end):
                    close = source.find("}", end + 2)
                    end = len(source) if close < 0 else close + 1
                elif end < len(source) and source[end] == "x":
                    end += 3
                elif end < len(source):
                    end += 1
            elif end < len(source) and source[end] != "\n":
                end += 1
            if end < len(source) and source[end] == "'":
                blank(i, end + 1)
                i = end + 1
                continue

        i += 1

    return "".join(masked)


def rust_test_module_ranges(source: str) -> list[tuple[int, int]]:
    """Return half-open character ranges for inline cfg(test) module items."""
    mask = _rust_code_mask(source)
    ranges: list[tuple[int, int]] = []
    cursor = 0

    for match in _TEST_MODULE.finditer(mask):
        if match.start() < cursor:
            continue
        opening = mask.find("{", match.start(), match.end())
        if opening < 0:
            continue

        depth = 0
        closing = -1
        for position in range(opening, len(mask)):
            if mask[position] == "{":
                depth += 1
            elif mask[position] == "}":
                depth -= 1
                if depth == 0:
                    closing = position
                    break

        # Do not silently drop the rest of a file if malformed source or a
        # future Rust syntax form prevents a balanced module from being found.
        if closing < 0:
            continue

        ranges.append((match.start(), closing + 1))
        cursor = closing + 1

    return ranges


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


def count_rust_sloc(source: str) -> int:
    """Count Rust production lines, excluding only inline cfg(test) modules."""
    excluded_lines: set[int] = set()
    for start, end in rust_test_module_ranges(source):
        first_line = source.count("\n", 0, start)
        last_line = source.count("\n", 0, end)
        excluded_lines.update(range(first_line, last_line + 1))

    total = 0
    in_block_comment = False
    for line_number, line in enumerate(source.splitlines()):
        if line_number in excluded_lines:
            continue
        is_comment, in_block_comment = is_comment_only(line, in_block_comment)
        if not is_comment:
            total += 1
    return total


def count_sloc(path: Path) -> int:
    source = path.read_text(encoding="utf-8", errors="replace")
    if path.suffix.lower() == ".rs":
        return count_rust_sloc(source)

    total = 0
    in_block_comment = False
    for line in source.splitlines():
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
