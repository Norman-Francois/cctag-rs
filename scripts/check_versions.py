#!/usr/bin/env python3
"""Verify that all standalone crate versions match the workspace version."""

from __future__ import annotations

import argparse
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def extract_key(path: pathlib.Path, section: str, key: str) -> str:
    text = path.read_text(encoding="utf-8")
    in_section = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            in_section = stripped == f"[{section}]"
            continue
        if in_section:
            match = re.match(rf'^{re.escape(key)}\s*=\s*"([^"]+)"\s*$', stripped)
            if match:
                return match.group(1)
    raise ValueError(f"Could not find {key} in [{section}] of {path}")


def extract_version(path: pathlib.Path, section: str) -> str:
    return extract_key(path, section, "version")


def extract_citation_version(path: pathlib.Path) -> str:
    text = path.read_text(encoding="utf-8")
    match = re.search(r'^version:\s*"([^"]+)"\s*$', text, re.M)
    if not match:
        raise ValueError(f"Could not find version in {path}")
    return match.group(1)


def has_changelog_release(path: pathlib.Path, version: str) -> bool:
    text = path.read_text(encoding="utf-8")
    return re.search(rf"^## \[{re.escape(version)}\](?:\s|$)", text, re.M) is not None


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--tag",
        help="Optional git tag (e.g. v0.1.0) to verify against workspace.package.version.",
    )
    args = parser.parse_args()

    expected = extract_version(ROOT / "Cargo.toml", "workspace.package")
    expected_msrv = extract_key(ROOT / "Cargo.toml", "workspace.package", "rust-version")
    targets = [
        (ROOT / "crates/cctag-c/Cargo.toml", "package"),
        (ROOT / "crates/cctag-py/Cargo.toml", "package"),
        (ROOT / "crates/cctag-wasm/Cargo.toml", "package"),
        (ROOT / "crates/cctag-py/pyproject.toml", "project"),
    ]
    msrv_targets = [
        ROOT / "crates/cctag-c/Cargo.toml",
        ROOT / "crates/cctag-py/Cargo.toml",
        ROOT / "crates/cctag-wasm/Cargo.toml",
    ]
    crate_dirs = [
        ROOT / "crates/cctag-core",
        ROOT / "crates/cctag-cli",
        ROOT / "crates/cctag-c",
        ROOT / "crates/cctag-py",
        ROOT / "crates/cctag-wasm",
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

    citation_path = ROOT / "CITATION.cff"
    citation_version = extract_citation_version(citation_path)
    if citation_version != expected:
        print(f"ERROR: CITATION.cff version is {citation_version!r}, expected {expected!r}")
        mismatches += 1
    else:
        print(f"OK: CITATION.cff == {citation_version}")

    changelog_path = ROOT / "CHANGELOG.md"
    if not has_changelog_release(changelog_path, expected):
        print(f"ERROR: CHANGELOG.md is missing a '## [{expected}]' section")
        mismatches += 1
    else:
        print(f"OK: CHANGELOG.md has section [{expected}]")

    for path in msrv_targets:
        actual_msrv = extract_key(path, "package", "rust-version")
        rel = path.relative_to(ROOT)
        if actual_msrv != expected_msrv:
            print(f"ERROR: {rel} rust-version is {actual_msrv!r}, expected {expected_msrv!r}")
            mismatches += 1
        else:
            print(f"OK: {rel} rust-version == {actual_msrv}")

    for legal_name in ("LICENSE", "NOTICE"):
        root_bytes = (ROOT / legal_name).read_bytes()
        for crate_dir in crate_dirs:
            copy_path = crate_dir / legal_name
            rel = copy_path.relative_to(ROOT)
            if not copy_path.is_file():
                print(f"ERROR: missing {rel}")
                mismatches += 1
            elif copy_path.read_bytes() != root_bytes:
                print(f"ERROR: {rel} differs from root {legal_name}")
                mismatches += 1
            else:
                print(f"OK: {rel} matches root {legal_name}")

    if mismatches:
        print(f"\nFound {mismatches} version/metadata mismatch(es).")
        return 1
    print(f"\nAll versions ({expected}), MSRV ({expected_msrv}), and legal files synchronized.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
