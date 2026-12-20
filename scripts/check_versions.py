#!/usr/bin/env python3
"""Verify that all standalone crate versions match the workspace version."""

from __future__ import annotations

import argparse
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
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--tag",
        help="Optional git tag (e.g. v0.1.0) to verify against workspace.package.version.",
    )
    args = parser.parse_args()

    expected = extract_version(ROOT / "Cargo.toml", "workspace.package")
    targets = [
        (ROOT / "crates/cctag-c/Cargo.toml", "package"),
        (ROOT / "crates/cctag-py/Cargo.toml", "package"),
        (ROOT / "crates/cctag-wasm/Cargo.toml", "package"),
        (ROOT / "crates/cctag-py/pyproject.toml", "project"),
    ]

    mismatches = 0
    if args.tag is not None:
        tag_version = args.tag.removeprefix("v")
        if tag_version != expected:
            print(f"ERROR: tag {args.tag!r} does not match workspace version {expected!r}")
            mismatches += 1
        else:
            print(f"OK: tag {args.tag} == {expected}")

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
