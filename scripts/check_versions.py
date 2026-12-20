#!/usr/bin/env python3
"""Verify that all standalone crate versions match the workspace version."""

from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def extract_version(path: pathlib.Path, section: str) -> str:
    text = path.read_text(encoding="utf-8")
    in_section = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            in_section = stripped == f"[{section}]"
            continue
        if in_section:
            match = re.match(r'^version\s*=\s*"([^"]+)"\s*$', stripped)
            if match:
                return match.group(1)
    raise ValueError(f"Could not find version in [{section}] of {path}")


def main() -> int:
    expected = extract_version(ROOT / "Cargo.toml", "workspace.package")
    targets = [
        (ROOT / "crates/cctag-c/Cargo.toml", "package"),
        (ROOT / "crates/cctag-py/Cargo.toml", "package"),
        (ROOT / "crates/cctag-wasm/Cargo.toml", "package"),
        (ROOT / "crates/cctag-py/pyproject.toml", "project"),
    ]

    mismatches = 0
    for path, section in targets:
        actual = extract_version(path, section)
        rel = path.relative_to(ROOT)
        if actual != expected:
            print(f"ERROR: {rel} [{section}] version is {actual!r}, expected {expected!r}")
            mismatches += 1
        else:
            print(f"OK: {rel} == {actual}")

    if mismatches:
        print(f"\nFound {mismatches} version mismatch(es).")
        return 1
    print(f"\nAll versions synchronized at {expected}.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
