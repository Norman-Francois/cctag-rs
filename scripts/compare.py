#!/usr/bin/env python3
"""Compare la sortie de l'outil CCTag C++ avec cctag-cli (phase 0)."""

import argparse
import json
import math
import re
import sys
from dataclasses import dataclass


@dataclass(frozen=True)
class Marker:
    x: float
    y: float
    marker_id: int | None
    reliable: bool


def parse_oracle(text: str) -> list[Marker]:
    markers = []
    for line in text.splitlines():
        parts = line.split()
        if len(parts) != 4:
            continue
        try:
            x, y, marker_id, status = (float(v) for v in parts)
        except ValueError:
            continue
        markers.append(Marker(x, y, int(marker_id), status == 1))
    return markers


def parse_rust(text: str) -> list[Marker]:
    data = json.loads(text)
    if isinstance(data, dict):
        data = [data]
    markers = []
    for item in data:
        center = item.get("center", {})
        markers.append(
            Marker(
                float(center.get("x", 0.0)),
                float(center.get("y", 0.0)),
                item.get("id"),
                item.get("status") == "Reliable",
            )
        )
    return markers


def match(oracle: list[Marker], rust: list[Marker], tolerance: float):
    considered_o = [m for m in oracle if m.reliable]
    considered_r = [m for m in rust if m.reliable]
    used = set()
    correct = 0
    center_errors = []
    for expected in considered_o:
        for index, actual in enumerate(considered_r):
            if index in used:
                continue
            distance = math.hypot(expected.x - actual.x, expected.y - actual.y)
            if distance <= tolerance and expected.marker_id == actual.marker_id:
                correct += 1
                center_errors.append(distance)
                used.add(index)
                break
    return considered_o, considered_r, correct, center_errors


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("oracle", help="sortie texte de ./detection")
    parser.add_argument("rust", help="sortie JSON de cctag-cli --json")
    parser.add_argument("--tolerance", type=float, default=5.0)
    args = parser.parse_args()

    oracle = parse_oracle(open(args.oracle, encoding="utf-8").read())
    rust = parse_rust(open(args.rust, encoding="utf-8").read())
    expected, actual, correct, errors = match(oracle, rust, args.tolerance)

    precision = correct / len(actual) if actual else 1.0
    recall = correct / len(expected) if expected else 1.0
    max_error = max(errors, default=float("nan"))
    print(f"oracle fiables : {len(expected)}")
    print(f"rust fiables   : {len(actual)}")
    print(f"correspondances: {correct}")
    print(f"precision      : {precision:.4f}")
    print(f"rappel         : {recall:.4f}")
    print(f"erreur centre max: {max_error:.2f} px (tol={args.tolerance})")
    return 0 if precision > 0.999 and recall > 0.999 and max_error <= args.tolerance else 1


if __name__ == "__main__":
    sys.exit(main())
