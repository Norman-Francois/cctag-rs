"""Smoke tests ensuring public Python API symbols and stubs stay documented."""

from __future__ import annotations

import ast
from pathlib import Path

import cctag

_PYI_PATH = Path(__file__).resolve().parents[1] / "python" / "cctag" / "_cctag.pyi"


def test_public_exports_have_docstrings() -> None:
    """Every non-dunder callable or class exported in ``cctag.__all__`` has a docstring."""
    missing: list[str] = []
    for name in cctag.__all__:
        if name.startswith("__"):
            continue
        obj = getattr(cctag, name)
        # Skip typing constructs (Union/Literal aliases) whose __doc__ is generic.
        if name in ("ColorOrder", "ErrorPolicy", "ImageSource"):
            continue
        if not getattr(obj, "__doc__", None):
            missing.append(name)
    assert not missing, f"Missing runtime docstrings for: {missing}"


def test_stub_file_has_complete_docstrings() -> None:
    """Every public class and function in ``_cctag.pyi`` has a non-empty docstring."""
    tree = ast.parse(_PYI_PATH.read_text(encoding="utf-8"))
    assert ast.get_docstring(tree), "_cctag.pyi is missing a module docstring"

    missing: list[str] = []
    for node in tree.body:
        if isinstance(node, (ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)):
            if not ast.get_docstring(node):
                missing.append(node.name)
            if isinstance(node, ast.ClassDef):
                for member in node.body:
                    if (
                        isinstance(member, (ast.FunctionDef, ast.AsyncFunctionDef))
                        and not ast.get_docstring(member)
                    ):
                        missing.append(f"{node.name}.{member.name}")
    assert not missing, f"Missing stub docstrings in _cctag.pyi for: {missing}"
