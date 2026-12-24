#!/usr/bin/env python3
"""Validate documentation parity, stubs, mkdocstrings targets, links, and ADR sync.

Uses only the Python standard library so it can run anywhere before `mkdocs build --strict`.
"""

from __future__ import annotations

import ast
import pathlib
import re
import sys
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parents[1]


def slugify(heading: str) -> str:
    """Convert a Markdown heading to a Python-Markdown/MkDocs anchor slug."""
    h = re.sub(r"`([^`]+)`", r"\1", heading)
    h = re.sub(r"<[^>]+>", "", h)
    h = h.strip().lower()
    h = re.sub(r"[^a-z0-9\s-]", "", h)
    h = re.sub(r"\s+", "-", h)
    h = re.sub(r"-+", "-", h)
    return h.strip("-")


def check_svgs() -> None:
    svgs = sorted((ROOT / "docs/assets").glob("*.svg"))
    for svg in svgs:
        ET.parse(svg)
    print(f"[ok] SVG XML valid ({len(svgs)} files)")


def check_params_and_pyo3_parity() -> None:
    params_rs = (ROOT / "crates/cctag-core/src/params.rs").read_text(encoding="utf-8")
    m_def = re.search(r"impl Default for Params \{.*?Self \{(.*?)\n\s*\}", params_rs, re.S)
    assert m_def, "Could not locate impl Default for Params"
    rs_defaults = dict(re.findall(r"^\s*([a-z_0-9]+):\s*([^,]+),", m_def.group(1), re.M))

    py_params_rs = (ROOT / "crates/cctag-py/src/params.rs").read_text(encoding="utf-8")
    m_macro = re.search(r"impl_py_params!\((.*)\);", py_params_rs, re.S)
    assert m_macro, "Could not locate impl_py_params! macro"
    py_rs_fields = set(re.findall(r"\(\s*([a-z_0-9]+)\s*,", m_macro.group(1)))

    pyi_text = (ROOT / "crates/cctag-py/python/cctag/_cctag.pyi").read_text(encoding="utf-8")
    pyi_tree = ast.parse(pyi_text)
    params_cls = next(
        n for n in pyi_tree.body if isinstance(n, ast.ClassDef) and n.name == "Params"
    )
    pyi_fields = {
        n.target.id
        for n in params_cls.body
        if isinstance(n, ast.AnnAssign) and isinstance(n.target, ast.Name)
    }
    init_fn = next(
        n for n in params_cls.body if isinstance(n, ast.FunctionDef) and n.name == "__init__"
    )
    pyi_init_kwargs = {a.arg for a in init_fn.args.kwonlyargs}

    params_md = (ROOT / "docs/en/reference/parameters.md").read_text(encoding="utf-8")
    md_fields = set(re.findall(r"^\|\s*`([a-z_0-9]+)`\s*\|", params_md, re.M))

    expected = set(rs_defaults)
    for label, got in [
        ("crates/cctag-py/src/params.rs", py_rs_fields),
        ("_cctag.pyi Params fields", pyi_fields),
        ("_cctag.pyi Params.__init__", pyi_init_kwargs),
        ("docs/en/reference/parameters.md", md_fields),
    ]:
        if got != expected:
            raise AssertionError(f"Params mismatch in {label}: diff={got ^ expected}")

    for line in params_md.splitlines():
        m = re.match(r"^\|\s*`([a-z_0-9]+)`\s*\|\s*`[^`]+`\s*\|\s*`([^`]+)`\s*\|", line)
        if m:
            k, md_def = m.group(1), m.group(2)
            rs_def = rs_defaults[k].strip()
            if md_def != rs_def:
                raise AssertionError(f"Params default mismatch for {k}: rs={rs_def} md={md_def}")

    py_lib = (ROOT / "crates/cctag-py/src/lib.rs").read_text(encoding="utf-8")
    reg_classes = set(re.findall(r"add_class::<[^>]+::Py([A-Za-z0-9_]+)>", py_lib))
    reg_funcs = set(re.findall(r"wrap_pyfunction!\([^:]+::([a-z0-9_]+)", py_lib))
    exc_names = set(re.findall(r"create_exception!\(\s*_cctag,\s*([A-Za-z0-9_]+),", py_lib))
    pyi_classes = {n.name for n in pyi_tree.body if isinstance(n, ast.ClassDef)}
    pyi_funcs = {n.name for n in pyi_tree.body if isinstance(n, ast.FunctionDef)}
    if (reg_classes | exc_names) != pyi_classes:
        raise AssertionError(f"PyO3 vs .pyi class mismatch: {(reg_classes | exc_names) ^ pyi_classes}")
    if reg_funcs != pyi_funcs:
        raise AssertionError(f"PyO3 vs .pyi function mismatch: {reg_funcs ^ pyi_funcs}")

    print(
        f"[ok] Params ({len(expected)} fields + defaults) & PyO3/{len(pyi_classes)} classes/"
        f"{len(pyi_funcs)} funcs match _cctag.pyi"
    )


def check_python_docstrings_and_mkdocstrings() -> None:
    py_files = sorted((ROOT / "crates/cctag-py/python/cctag").glob("*.py"))
    pyi_path = ROOT / "crates/cctag-py/python/cctag/_cctag.pyi"
    all_files = py_files + [pyi_path, ROOT / "crates/cctag-py/tests/test_docs.py"]

    for p in all_files:
        text = p.read_text(encoding="utf-8")
        tree = ast.parse(text, filename=str(p))
        if not ast.get_docstring(tree):
            raise AssertionError(f"Missing module docstring: {p}")
        long_lines = [(i + 1, len(ln)) for i, ln in enumerate(text.splitlines()) if len(ln) > 100]
        if long_lines:
            raise AssertionError(f"Lines > 100 chars in {p}: {long_lines}")
        if p == pyi_path:
            missing: list[str] = []
            for node in tree.body:
                if isinstance(node, (ast.ClassDef, ast.FunctionDef)):
                    if not ast.get_docstring(node):
                        missing.append(node.name)
                    if isinstance(node, ast.ClassDef):
                        for member in node.body:
                            if isinstance(
                                member, (ast.FunctionDef, ast.AsyncFunctionDef)
                            ) and not ast.get_docstring(member):
                                missing.append(f"{node.name}.{member.name}")
            if missing:
                raise AssertionError(f"Missing stub docstrings in _cctag.pyi: {missing}")

    mod_map = {
        "cctag": ROOT / "crates/cctag-py/python/cctag/__init__.py",
        "cctag._overlay": ROOT / "crates/cctag-py/python/cctag/_overlay.py",
        "cctag._result": ROOT / "crates/cctag-py/python/cctag/_result.py",
        "cctag._input": ROOT / "crates/cctag-py/python/cctag/_input.py",
        "cctag._cctag": pyi_path,
    }
    defined: dict[str, set[str]] = {}
    for mod, path in mod_map.items():
        tree = ast.parse(path.read_text(encoding="utf-8"))
        names: set[str] = set()
        for node in tree.body:
            if isinstance(node, (ast.ClassDef, ast.FunctionDef)):
                names.add(node.name)
            elif isinstance(node, ast.Assign):
                for target in node.targets:
                    if isinstance(target, ast.Name):
                        names.add(target.id)
            elif isinstance(node, ast.AnnAssign) and isinstance(node.target, ast.Name):
                names.add(node.target.id)
        defined[mod] = names

    api_md = (ROOT / "docs/en/reference/python-api.md").read_text(encoding="utf-8")
    refs = re.findall(r"^:::\s+([A-Za-z0-9_.]+)", api_md, flags=re.M)
    for ref in refs:
        mod, sym = ref.rsplit(".", 1)
        if mod not in defined or sym not in defined[mod]:
            raise AssertionError(f"Unresolved mkdocstrings ref: {ref}")

    print(f"[ok] Python docstrings ({len(all_files)} files) & {len(refs)} mkdocstrings refs valid")


def check_mkdocs_nav_and_links() -> None:
    mkdocs_text = (ROOT / "mkdocs.yml").read_text(encoding="utf-8")
    nav_files = re.findall(r":\s+([a-z0-9_/-]+\.md)\s*$", mkdocs_text, flags=re.M)
    for nf in nav_files:
        fp = ROOT / "docs/en" / nf
        if not fp.is_file():
            raise AssertionError(f"Missing mkdocs nav file: {fp}")

    md_files = list((ROOT / "docs/en").rglob("*.md")) + [
        ROOT / "docs/README.md",
        ROOT / "README.md",
        ROOT / "CONTRIBUTING.md",
        ROOT / "crates/cctag-py/README.md",
        ROOT / "crates/cctag-c/README.md",
        ROOT / "crates/cctag-wasm/README.md",
    ]
    broken: list[tuple[str, str, str]] = []
    for md in md_files:
        text = re.sub(r"```.*?```", "", md.read_text(encoding="utf-8"), flags=re.S)
        for m in re.finditer(r"\[[^\]]+\]\(([^)]+)\)", text):
            url = m.group(1).strip()
            if url.startswith(("http://", "https://", "mailto:", "file://")):
                continue
            path_part, _, anchor = url.partition("#")
            target = (md.parent / path_part).resolve() if path_part else md.resolve()
            if not target.exists():
                broken.append((str(md.relative_to(ROOT)), url, "missing file"))
                continue
            if anchor and target.is_file() and target.suffix == ".md":
                heads = [
                    slugify(ln.lstrip("#").strip())
                    for ln in target.read_text(encoding="utf-8").splitlines()
                    if re.match(r"^#{1,6}\s+", ln)
                ]
                if anchor not in heads:
                    broken.append((str(md.relative_to(ROOT)), url, "missing anchor"))
    if broken:
        raise AssertionError(f"Broken relative links/anchors: {broken}")

    print(f"[ok] MkDocs nav ({len(nav_files)} pages) & relative links ({len(md_files)} files) valid")


def check_adr_sync_and_stale_refs() -> None:
    adr_readme = (ROOT / "docs/adr/README.md").read_text(encoding="utf-8")
    design_doc = (ROOT / "docs/en/explanation/design-decisions.md").read_text(encoding="utf-8")
    adr_nums = set(re.findall(r"\[(\d{4})\]", adr_readme))
    design_nums = set(re.findall(r"\[(\d{4})\]", design_doc))
    if adr_nums != design_nums:
        raise AssertionError(
            f"ADR index mismatch: missing={adr_nums - design_nums}, extra={design_nums - adr_nums}"
        )

    stale_patterns = [
        r"python-guide(?:\.md|/)",
        r"rust-guide(?:\.md|/)",
        r"cli-guide(?:\.md|/)",
        r"c-guide(?:\.md|/)",
        r"wasm-guide(?:\.md|/)",
        r"docs/en/(?:getting-started|cookbook|troubleshooting|parameters|architecture|"
        r"algorithm-internals|oracle-validation|design-decisions|limitations|"
        r"photogrammetry-workflows)\.md",
        r"github\.io/cctag-rs/troubleshooting/",
        r"blob/master/web/pkg/",
    ]
    skip_dirs = {".git", "target", "fuzz", ".venv", "__pycache__", ".mypy_cache", ".ruff_cache"}
    stale: list[tuple[str, str]] = []
    for p in ROOT.rglob("*"):
        if any(part in skip_dirs for part in p.parts) or not p.is_file():
            continue
        if p.name in {"CHANGELOG.md", "check_docs.py"}:
            continue
        if p.suffix not in {".md", ".rs", ".py", ".pyi", ".toml", ".yml", ".yaml", ".cff", ".txt", ""}:
            continue
        try:
            content = p.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        for pat in stale_patterns:
            for hit in re.findall(pat, content):
                stale.append((str(p.relative_to(ROOT)), hit))
    if stale:
        raise AssertionError(f"Stale doc path references found: {stale}")

    print(f"[ok] All {len(adr_nums)} ADRs synced & zero stale doc references")


def check_docs_requirements() -> None:
    reqs = (ROOT / "docs/requirements.txt").read_text(encoding="utf-8")
    m = re.search(r"^mkdocstrings(?:\[[^\]]+\])?>=(\d+)\.(\d+)\.(\d+)", reqs, re.M)
    if not m:
        raise AssertionError("docs/requirements.txt must pin mkdocstrings minimum version >=1.0.7")
    ver = tuple(int(x) for x in m.groups())
    if ver < (1, 0, 7):
        raise AssertionError(
            f"mkdocstrings>={'.'.join(m.groups())} breaks with pymdown-extensions>=12.2 "
            "(requires >=1.0.7)"
        )
    print(f"[ok] docs/requirements.txt pins mkdocstrings>={'.'.join(m.groups())}")


def main() -> int:
    check_svgs()
    check_docs_requirements()
    check_params_and_pyo3_parity()
    check_python_docstrings_and_mkdocstrings()
    check_mkdocs_nav_and_links()
    check_adr_sync_and_stale_refs()
    return 0


if __name__ == "__main__":
    sys.exit(main())
