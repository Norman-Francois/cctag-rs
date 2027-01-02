"""User-facing benchmark dataset generator and A/B oracle comparator for cctag-rs."""

from __future__ import annotations

__all__ = ["load_bank_signatures"]

from .bank import load_bank_signatures
