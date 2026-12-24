# Python API Reference (`import cctag`)

Complete API reference for the **`cctag-rs`** Python package (import name: **`cctag`**), generated automatically from the NumPy-style docstrings in `crates/cctag-py/python/cctag/` and the PEP 561 stub file `_cctag.pyi`.

For workflow examples, OpenCV `BGR` tips, streaming batches with `tqdm`, and Jupyter usage, see the **[Python Guide](../guides/python.md)** and the **[Parameters Reference](parameters.md)**.

!!! info "Runtime inspection & IDE hover"
    The same docstrings are embedded in the PyO3 native extension (`help(cctag.Marker)`) and in `_cctag.pyi` (VS Code / Pylance / PyCharm hover and `mypy --strict`).

---

## High-Level Functions

::: cctag.detect

::: cctag.detect_batch

::: cctag.iter_detect_batch

::: cctag._overlay.draw_overlay

---

## Reusable Detector

::: cctag.Detector

---

## Results, Geometry & Status

::: cctag._result.DetectionResult

::: cctag._cctag.Marker

::: cctag._cctag.Ellipse

::: cctag._cctag.Status

---

## Configuration & Marker Banks

::: cctag._cctag.Params

::: cctag._cctag.MarkerBank

---

## Overlays & Target Generation

::: cctag._cctag.OverlayStyle

::: cctag._cctag.generate

::: cctag._cctag.generate_svg

::: cctag._cctag.generate_pdf_sheet

---

## Exceptions

Missing or unreadable file paths raise standard Python **`OSError` / `FileNotFoundError`**. Invalid `on_error` policy strings raise **`ValueError`**. All domain errors inherit from `CctagError`:

::: cctag._cctag.CctagError

::: cctag._cctag.InvalidParamsError

::: cctag._cctag.InvalidImageError

::: cctag._cctag.BankError

---

## Typing Protocols & Aliases

::: cctag._input.PILImageLike

::: cctag._input.ColorOrder

::: cctag._input.ErrorPolicy

::: cctag._input.ImageSource

---

## Low-Level Native Functions (`cctag._cctag`)

Most users should call `cctag.detect`, `cctag.Detector`, and `cctag.draw_overlay`. The underlying Rust extension exposes typed entry points if you need them directly:

::: cctag._cctag.draw_overlay_array

::: cctag._cctag.draw_overlay_file

::: cctag._cctag.draw_overlay_bytes
