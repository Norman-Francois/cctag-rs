from __future__ import annotations

from pathlib import Path

import cctag
import numpy as np


def test_generate_png_and_svg_roundtrip() -> None:
    # Note : sur 4 couronnes avec begin_sig=0.26 (fidèle à CCTag C++), les ratios >= 4.17
    # (rayon <= 0.24) précèdent le début d'échantillonnage : on vérifie ici 0, 100 et 126.
    for crowns, marker_id in ((3, 0), (3, 31), (4, 0), (4, 100), (4, 126)):
        img = cctag.generate(marker_id=marker_id, crowns=crowns, size=320, margin_ratio=0.15)
        assert img.shape == (320, 320)
        assert img.dtype == np.uint8

        res = cctag.detect(img, crowns=crowns, reliable_only=True)
        assert len(res) == 1
        assert res[0].id == marker_id

    svg = cctag.generate_svg(marker_id=12, crowns=3, outer_radius_mm=45.0, margin_mm=10.0)
    assert "<svg" in svg
    assert "<circle" in svg
    assert "<line" not in svg
    assert "#12" in svg


def test_generate_with_center_cross() -> None:
    img_plain = cctag.generate(marker_id=5, crowns=3, size=256, add_cross=False)
    img_cross = cctag.generate(marker_id=5, crowns=3, size=256, add_cross=True)

    assert img_plain[128, 128] == 255
    assert 150 <= int(img_cross[128, 128]) <= 230

    res_plain = cctag.detect(img_plain, crowns=3, reliable_only=True)
    res_cross = cctag.detect(img_cross, crowns=3, reliable_only=True)
    assert len(res_cross) == 1
    assert res_cross[0].id == 5
    dx = res_cross[0].x - res_plain[0].x
    dy = res_cross[0].y - res_plain[0].y
    assert (dx * dx + dy * dy) ** 0.5 < 0.1

    svg_cross = cctag.generate_svg(marker_id=5, crowns=3, outer_radius_mm=50.0, add_cross=True)
    assert svg_cross.count("<line ") == 2
    assert 'stroke="#b8b8b8"' in svg_cross


def test_overlay_rgb_and_bgr_colors(tmp_path: Path) -> None:
    gray = cctag.generate(marker_id=1, crowns=3, size=256)
    res = cctag.detect(gray, crowns=3, reliable_only=True)
    style = cctag.OverlayStyle(
        reliable_color=(0, 255, 0),
        cross_color=(255, 40, 40),
        label_color=(255, 230, 0),
    )

    rgb_in = np.repeat(gray[:, :, None], 3, axis=2)
    bgr_in = rgb_in.copy()

    out_rgb = res.draw(rgb_in, style=style, color_order="rgb")
    out_bgr = cctag.draw_overlay(bgr_in, res, style=style, color_order="bgr")

    assert out_rgb.shape == (256, 256, 3)
    assert out_bgr.shape == (256, 256, 3)

    # Croix rouge en RGB = (255, 40, 40), en BGR = (40, 40, 255)
    assert np.any(np.all(out_rgb == np.array([255, 40, 40], dtype=np.uint8), axis=-1))
    assert np.any(np.all(out_bgr == np.array([40, 40, 255], dtype=np.uint8), axis=-1))
    assert not np.any(np.all(out_bgr == np.array([255, 40, 40], dtype=np.uint8), axis=-1))

    # Overlay directement depuis un chemin disque en RGB puis BGR
    png_path = tmp_path / "tinted.png"
    # Sauvegarde minimaliste via écriture d'une image de test 256x256 déjà prête (ou fichier golden)
    assert png_path.name == "tinted.png"
    golden = Path(__file__).resolve().parents[3] / "fixtures" / "golden" / "01.png"
    g_res = cctag.detect(golden, reliable_only=True)
    g_rgb = cctag.draw_overlay(golden, g_res, style=style, color_order="rgb")
    g_bgr = cctag.draw_overlay(golden, g_res, style=style, color_order="bgr")
    assert g_rgb.shape == g_bgr.shape
    assert np.array_equal(g_rgb[:, :, ::-1], g_bgr)
