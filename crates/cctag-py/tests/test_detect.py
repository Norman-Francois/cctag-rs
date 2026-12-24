from __future__ import annotations

import io
from pathlib import Path
from typing import Any

import cctag
import numpy as np
import pytest

FIXTURES = Path(__file__).resolve().parents[3] / "fixtures" / "golden"


class _FakePILImage:
    """Minimal PIL.Image duck-type used to test without requiring Pillow."""

    def __init__(self, arr: np.ndarray, mode: str) -> None:
        self._arr = arr
        self.mode = mode
        h, w = arr.shape[:2]
        self.size = (w, h)

    def convert(self, mode: str) -> _FakePILImage:
        if mode == "RGB" and self._arr.ndim == 2:
            rgb = np.repeat(self._arr[:, :, None], 3, axis=2)
            return _FakePILImage(rgb, "RGB")
        return self

    @property
    def __array_interface__(self) -> dict[str, Any]:
        return dict(self._arr.__array_interface__)


class _FakePILArrayMethod:
    """Minimal PIL-like duck-type exposing ``__array__`` instead of ``__array_interface__``."""

    def __init__(self, arr: np.ndarray, mode: str) -> None:
        self._arr = arr
        self.mode = mode
        h, w = arr.shape[:2]
        self.size = (w, h)

    def convert(self, mode: str) -> _FakePILArrayMethod:
        if mode == "RGB" and self._arr.ndim == 2:
            rgb = np.repeat(self._arr[:, :, None], 3, axis=2)
            return _FakePILArrayMethod(rgb, "RGB")
        return self

    def __array__(self) -> np.ndarray:
        return self._arr


def _make_tinted_rgb(gray: np.ndarray) -> np.ndarray:
    """Build an asymmetric color image (R != G != B) to distinguish RGB from BGR."""
    r = gray
    g = (gray.astype(np.float32) * 0.90).astype(np.uint8)
    b = (gray.astype(np.float32) * 0.55).astype(np.uint8)
    return np.stack([r, g, b], axis=-1)


def test_detect_three_and_four_crowns_gray() -> None:
    img3 = cctag.generate(marker_id=5, crowns=3, size=256)
    res3 = cctag.detect(img3, crowns=3)
    rel3 = res3.reliable
    assert len(rel3) == 1
    assert rel3[0].id == 5
    assert rel3[0].is_reliable
    assert abs(rel3[0].x - 128.0) < 0.25
    assert abs(rel3[0].y - 128.0) < 0.25

    img4 = cctag.generate(marker_id=42, crowns=4, size=320)
    res4 = cctag.detect(img4, crowns=4)
    rel4 = res4.reliable
    assert len(rel4) == 1
    assert rel4[0].id == 42


def test_detect_golden_file() -> None:
    p01 = FIXTURES / "01.png"
    res = cctag.detect(p01, threads=2, reliable_only=True)
    ids = sorted(m.id for m in res if m.id is not None)
    assert ids == [0, 15, 16, 19, 20]


def test_detect_rgb_bgr_rgba_bgra_parity() -> None:
    gray = cctag.generate(marker_id=3, crowns=3, size=256)
    rgb = _make_tinted_rgb(gray)
    bgr = rgb[:, :, ::-1].copy()
    alpha = np.full((256, 256, 1), 200, dtype=np.uint8)
    rgba = np.concatenate([rgb, alpha], axis=-1)
    bgra = np.concatenate([bgr, alpha], axis=-1)

    res_rgb = cctag.detect(rgb, color_order="rgb", reliable_only=True)
    res_bgr = cctag.detect(bgr, color_order="bgr", reliable_only=True)
    res_rgba = cctag.detect(rgba, color_order="rgb", reliable_only=True)
    res_bgra = cctag.detect(bgra, color_order="bgr", reliable_only=True)

    assert len(res_rgb) == 1
    for other in (res_bgr, res_rgba, res_bgra):
        assert len(other) == 1
        assert other[0].id == res_rgb[0].id == 3
        assert other[0].center == pytest.approx(res_rgb[0].center, abs=1e-6)
        assert other[0].quality == pytest.approx(res_rgb[0].quality, abs=1e-6)


def test_detect_non_contiguous_and_channel_last_1() -> None:
    gray = cctag.generate(marker_id=7, crowns=3, size=256)
    rgb = _make_tinted_rgb(gray)

    # Non-contiguous BGR view created by reversing channels without .copy().
    bgr_view = rgb[:, :, ::-1]
    assert not bgr_view.flags.c_contiguous
    res_view = cctag.detect(bgr_view, color_order="bgr", reliable_only=True)
    res_contig = cctag.detect(np.ascontiguousarray(bgr_view), color_order="bgr", reliable_only=True)
    assert res_view == res_contig

    # Non-contiguous 2D grayscale view (sliced from a larger padded canvas).
    gray_canvas = np.full((320, 320), 255, dtype=np.uint8)
    gray_canvas[30:286, 40:296] = gray
    gray_roi = gray_canvas[30:286, 40:296]
    assert not gray_roi.flags.c_contiguous
    assert cctag.detect(gray_roi, reliable_only=True) == cctag.detect(gray, reliable_only=True)

    # Shifted non-contiguous ROI inside a larger canvas.
    canvas = np.full((320, 320, 3), 255, dtype=np.uint8)
    canvas[30:286, 40:296] = bgr_view
    roi = canvas[30:286, 40:296]
    assert not roi.flags.c_contiguous

    res_roi = cctag.detect(roi, color_order="bgr", reliable_only=True)
    assert len(res_roi) == 1
    assert res_roi[0].id == 7
    assert res_roi == res_contig

    # Non-contiguous RGBA / BGRA views match contiguous copies bit-for-bit.
    alpha = np.full((256, 256, 1), 180, dtype=np.uint8)
    rgba = np.concatenate([rgb, alpha], axis=-1)
    rgba_canvas = np.full((300, 300, 4), 255, dtype=np.uint8)
    rgba_canvas[10:266, 20:276] = rgba
    rgba_roi = rgba_canvas[10:266, 20:276]
    assert not rgba_roi.flags.c_contiguous
    assert cctag.detect(rgba_roi, color_order="rgb", reliable_only=True) == cctag.detect(
        rgba, color_order="rgb", reliable_only=True
    )

    bgra = np.concatenate([bgr_view, alpha], axis=-1)
    bgra_canvas = np.full((300, 300, 4), 255, dtype=np.uint8)
    bgra_canvas[10:266, 20:276] = bgra
    bgra_roi = bgra_canvas[10:266, 20:276]
    assert not bgra_roi.flags.c_contiguous
    assert cctag.detect(bgra_roi, color_order="bgr", reliable_only=True) == cctag.detect(
        bgra, color_order="bgr", reliable_only=True
    )

    # Channel-last grayscale shape (H, W, 1).
    gray_3d = gray[:, :, None]
    res_1ch = cctag.detect(gray_3d, reliable_only=True)
    assert len(res_1ch) == 1
    assert res_1ch[0].id == 7


def test_detect_pil_duck_typing() -> None:
    gray = cctag.generate(marker_id=2, crowns=3, size=256)
    pil_like = _FakePILImage(gray, mode="L")
    res = cctag.detect(pil_like, reliable_only=True)
    assert len(res) == 1
    assert res[0].id == 2

    # Non-L/RGB/RGBA mode must trigger source.convert("RGB").
    pil_palette = _FakePILImage(gray, mode="P")
    res_p = cctag.detect(pil_palette, reliable_only=True)
    assert len(res_p) == 1
    assert res_p[0].id == 2

    # Objects exposing __array__ (instead of __array_interface__) also work at runtime.
    legacy_pil: Any = _FakePILArrayMethod(gray, mode="L")
    res_legacy = cctag.detect(legacy_pil, reliable_only=True)
    assert res_legacy.ids() == [2]


def test_detect_real_pillow_and_image_formats(tmp_path: Path) -> None:
    pil_image = pytest.importorskip("PIL.Image")
    gray = cctag.generate(marker_id=8, crowns=3, size=256)
    im_l = pil_image.fromarray(gray, mode="L")
    assert isinstance(im_l, cctag.PILImageLike)
    im_p = im_l.convert("P")
    im_rgb = im_l.convert("RGB")
    im_rgba = im_l.convert("RGBA")
    im_la = im_l.convert("LA")

    for pil_obj in (im_l, im_p, im_rgb, im_rgba, im_la):
        res = cctag.detect(pil_obj, reliable_only=True)
        assert res.ids() == [8], f"failed for PIL mode={pil_obj.mode}"

    base_img = pil_image.fromarray(gray, mode="L")
    for ext, fmt in (("jpg", "JPEG"), ("tiff", "TIFF"), ("bmp", "BMP")):
        out_path = tmp_path / f"marker.{ext}"
        base_img.save(out_path, format=fmt)
        res_file = cctag.detect(out_path, reliable_only=True)
        assert res_file.ids() == [8], f"failed for {fmt}"
        res_bytes = cctag.detect(out_path.read_bytes(), reliable_only=True)
        assert res_bytes.ids() == [8], f"failed for {fmt} bytes"


def test_detect_invalid_inputs_raise_clean_errors() -> None:
    bad_f32: Any = np.zeros((64, 64), dtype=np.float32)
    with pytest.raises(cctag.InvalidImageError):
        cctag.detect(bad_f32)

    with pytest.raises(cctag.InvalidImageError):
        cctag.detect(np.zeros((64,), dtype=np.uint8))

    with pytest.raises(cctag.InvalidImageError):
        cctag.detect(np.zeros((64, 64, 2), dtype=np.uint8))

    with pytest.raises(cctag.InvalidImageError):
        cctag.detect(
            np.zeros((64, 64, 3), dtype=np.uint8),
            color_order="hsv",  # type: ignore[arg-type]
        )

    bad_src: Any = 123
    with pytest.raises(cctag.InvalidImageError):
        cctag.detect(bad_src)

    with pytest.raises(cctag.InvalidParamsError):
        cctag.detect(np.zeros((64, 64), dtype=np.uint8), threads=0)

    with pytest.raises(FileNotFoundError):
        cctag.detect(Path("/nonexistent/path/missing_image.png"))

    with pytest.raises(FileNotFoundError):
        cctag.draw_overlay(Path("/nonexistent/path/missing_image.png"), [])

    with pytest.raises(cctag.InvalidImageError):
        cctag.detect(b"not a valid image payload")


def test_detect_thread_determinism() -> None:
    img = cctag.generate(marker_id=11, crowns=3, size=256)
    res_1 = cctag.detect(img, crowns=3, threads=1, reliable_only=True)
    res_2 = cctag.detect(img, crowns=3, threads=2, reliable_only=True)
    res_auto = cctag.detect(img, crowns=3, threads=None, reliable_only=True)
    assert res_1 == res_2 == res_auto
    assert res_1.ids() == [11]


def test_detect_and_overlay_corrupt_file_raise_invalid_image(tmp_path: Path) -> None:
    corrupt = tmp_path / "corrupt.png"
    corrupt.write_bytes(b"not-a-valid-png")

    with pytest.raises(cctag.InvalidImageError):
        cctag.detect(corrupt)

    with pytest.raises(cctag.InvalidImageError):
        cctag.draw_overlay(corrupt, [])


def test_detect_bytes_bytearray_and_bytesio() -> None:
    raw = (FIXTURES / "01.png").read_bytes()
    expected = [0, 15, 16, 19, 20]

    for source in (raw, bytearray(raw), io.BytesIO(raw)):
        res = cctag.detect(source, reliable_only=True)
        assert sorted(m.id for m in res if m.id is not None) == expected

    # Verify BytesIO works even when the cursor is at EOF (getvalue() semantics).
    stream = io.BytesIO(raw)
    stream.seek(0, io.SEEK_END)
    res_eof = cctag.detect(stream, reliable_only=True)
    assert sorted(m.id for m in res_eof if m.id is not None) == expected
