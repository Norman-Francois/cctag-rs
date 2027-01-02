"""Official CCTag marker ratio tables loader for synthetic benchmark generation."""

from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BANK_TABLES_RS = ROOT / "crates" / "cctag-core" / "src" / "bank_tables.rs"


def _parse_rust_array(section: str) -> list[list[float]]:
    groups = re.findall(r"\[\s*([0-9.,\s]+?)\s*\]", section, flags=re.S)
    rows: list[list[float]] = []
    for group in groups:
        vals = [float(tok.strip()) for tok in group.split(",") if tok.strip()]
        if vals:
            rows.append(vals)
    return rows


def load_bank_signatures(n_crowns: int) -> list[list[float]]:
    """Return official radius ratios (`r_outer / r_i`) for 3 or 4 crowns.

    Uses the installed `cctag` Python extension when available and falls back to
    parsing `crates/cctag-core/src/bank_tables.rs` so scripts also run without
    building PyO3 bindings.
    """
    if n_crowns not in (3, 4):
        raise ValueError(f"n_crowns must be 3 or 4, got {n_crowns}")

    try:
        import cctag

        bank = cctag.MarkerBank(n_crowns)
        sigs: list[list[float]] = []
        for idx in range(len(bank)):
            sig = bank.signature(idx)
            if sig is None:
                raise RuntimeError(f"missing signature {idx} for {n_crowns} crowns")
            sigs.append([float(v) for v in sig])
        return sigs
    except ImportError:
        pass

    text = BANK_TABLES_RS.read_text(encoding="utf-8")
    before_four, four_part = text.split("pub const ID_FOUR_CROWNS", maxsplit=1)
    _, three_part = before_four.split("pub const ID_THREE_CROWNS", maxsplit=1)
    rows = _parse_rust_array(three_part if n_crowns == 3 else four_part)
    expected_len = 32 if n_crowns == 3 else 128
    expected_ratios = 5 if n_crowns == 3 else 7
    if len(rows) != expected_len or any(len(r) != expected_ratios for r in rows):
        raise RuntimeError(
            f"unexpected bank table shape in {BANK_TABLES_RS}: "
            f"got {len(rows)} rows for {n_crowns} crowns"
        )
    return rows


def marker_radii(signature: list[float], outer_radius: float) -> list[float]:
    """Return concentric boundary radii from outermost to innermost."""
    radii = [float(outer_radius)]
    for ratio in reversed(signature):
        radii.append(float(outer_radius) / float(ratio))
    return radii
