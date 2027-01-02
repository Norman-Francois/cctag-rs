"""Compatibility facade re-exporting `bench.reports` writers."""

from __future__ import annotations

__all__ = [
    "build_markdown_summary",
    "render_diff_overlays",
    "write_all_reports",
    "write_csv_report",
    "write_html_report",
]

from .reports import (
    build_markdown_summary,
    render_diff_overlays,
    write_all_reports,
    write_csv_report,
    write_html_report,
)
