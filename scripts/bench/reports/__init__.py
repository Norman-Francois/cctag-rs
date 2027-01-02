"""Report output package (JSON, CSV, Markdown, offline HTML, SVG curves, PNG diffs)."""

from __future__ import annotations

__all__ = [
    "build_markdown_summary",
    "render_diff_overlays",
    "write_all_reports",
    "write_csv_report",
    "write_html_report",
]

from .diffs import render_diff_overlays
from .html import write_all_reports, write_html_report
from .text import build_markdown_summary, write_csv_report
