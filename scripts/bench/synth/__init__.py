"""Synthetic CCTag optical rendering and calibrated scenario suites."""

from __future__ import annotations

__all__ = ["build_suite_specs", "render_image_spec"]

from .optics import render_image_spec
from .suites import build_suite_specs
