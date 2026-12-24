from __future__ import annotations

import json
import math
from pathlib import Path

import cctag
import numpy as np
import pytest


def test_result_container_and_exports(tmp_path: Path) -> None:
    img = cctag.generate(marker_id=9, crowns=3, size=256)
    res = cctag.detect(img, crowns=3)
    rel = res.reliable

    assert bool(rel)
    assert len(rel) == 1
    assert isinstance(rel[0], cctag.Marker)
    assert isinstance(rel[:1], cctag.DetectionResult)
    assert rel.ids() == [9]

    by_id = rel.by_id(9)
    assert by_id is not None and by_id.id == 9
    assert rel.by_id(999) is None
    assert 9 in rel.to_dict_by_id()

    centers = rel.centers()
    assert centers.shape == (1, 2)
    assert centers.dtype == np.float32

    empty_centers = cctag.DetectionResult().centers()
    assert empty_centers.shape == (0, 2)

    csv_path = tmp_path / "markers.csv"
    csv_text = rel.to_csv(csv_path)
    expected_header = "id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level,scale"
    assert csv_text.splitlines()[0] == expected_header
    assert csv_path.read_text(encoding="utf-8") == csv_text

    rows = rel._flat_rows()
    assert len(rows) == 1
    assert tuple(rows[0].keys()) == (
        "id",
        "status",
        "is_reliable",
        "x",
        "y",
        "a_outer",
        "b_outer",
        "angle_rad",
        "quality",
        "pyramid_level",
        "scale",
    )

    parsed = json.loads(rel.to_json())
    assert len(parsed) == 1
    assert parsed[0]["id"] == 9
    assert len(parsed[0]["homography"]) == 9

    html_repr = rel._repr_html_()
    assert "<table>" in html_repr and ">9<" in html_repr
    assert "Center (x, y)" in html_repr
    assert "Quality" in html_repr
    assert "Level" in html_repr
    assert "Status" in html_repr
    assert "0 markers" in cctag.DetectionResult()._repr_html_()


def test_marker_and_ellipse_geometry() -> None:
    img = cctag.generate(marker_id=4, crowns=3, size=256)
    res = cctag.detect(img, crowns=3, reliable_only=True)
    m = res[0]

    assert m.status == cctag.Status.Reliable
    assert m.homography.shape == (3, 3)
    assert m.homography.dtype == np.float32

    corners = m.quad_corners()
    assert corners is not None
    assert corners.shape == (4, 2)
    assert corners.dtype == np.float32

    pt_plane = m.image_to_plane(m.x, m.y)
    assert pt_plane is not None
    assert math.hypot(pt_plane[0], pt_plane[1]) < 0.05

    pt_back = m.plane_to_image(pt_plane[0], pt_plane[1])
    assert pt_back is not None
    assert pt_back[0] == pytest.approx(m.x, abs=1e-2)
    assert pt_back[1] == pytest.approx(m.y, abs=1e-2)

    pts = np.array([[m.x, m.y], [corners[0, 0], corners[0, 1]]], dtype=np.float32)
    mapped = m.image_to_plane_many(pts)
    assert mapped.shape == (2, 2)
    unmapped = m.plane_to_image_many(mapped)
    assert np.allclose(unmapped, pts, atol=1e-2)

    outer = m.outer_ellipse
    inner = m.inner_ellipse
    assert outer is not None and inner is not None
    assert len(m.ellipses) == 6
    assert outer.a >= outer.b > inner.a
    assert outer.area == pytest.approx(math.pi * outer.a * outer.b, rel=1e-5)
    assert 0.0 <= outer.eccentricity < 0.2
    assert outer.contains(m.x, m.y)
    assert outer.conic().shape == (3, 3)
    assert outer.sample_points(32).shape == (32, 2)
    assert m.bbox is not None and outer.bbox == m.bbox

    # Value equality across independent detect() calls
    res2 = cctag.detect(img, crowns=3, reliable_only=True)
    assert res == res2
    assert res[0] == res2[0]
    assert res[0].outer_ellipse == res2[0].outer_ellipse


def test_result_to_dicts_csv_none_and_unidentified() -> None:
    img = cctag.generate(marker_id=3, crowns=3, size=256)
    rel = cctag.detect(img, crowns=3, reliable_only=True)

    dicts = rel.to_dicts()
    assert len(dicts) == 1
    assert dicts[0]["id"] == 3
    assert dicts[0]["homography"].shape == (3, 3)

    csv_text = rel.to_csv()
    lines = csv_text.splitlines()
    assert len(lines) == 2
    assert lines[1].startswith("3,Reliable,")

    # Localize-only returns unidentified candidates (id=None).
    loc = cctag.Detector(cctag.Params.localize_only(3)).detect(img)
    assert len(loc) >= 1
    assert all(m.id is None for m in loc)
    assert loc.to_dict_by_id() == {}
    loc_csv_lines = loc.to_csv().splitlines()
    assert len(loc_csv_lines) == 1 + len(loc)
    assert loc_csv_lines[1].startswith(",")


def test_result_to_pandas() -> None:
    pd = pytest.importorskip("pandas")
    expected_cols = [
        "id",
        "status",
        "is_reliable",
        "x",
        "y",
        "a_outer",
        "b_outer",
        "angle_rad",
        "quality",
        "pyramid_level",
        "scale",
    ]

    empty_df = cctag.DetectionResult().to_pandas()
    assert isinstance(empty_df, pd.DataFrame)
    assert list(empty_df.columns) == expected_cols
    assert len(empty_df) == 0

    img = cctag.generate(marker_id=6, crowns=3, size=256)
    rel = cctag.detect(img, crowns=3, reliable_only=True)
    df = rel.to_pandas()
    assert list(df.columns) == expected_cols
    assert len(df) == 1
    assert int(df.loc[0, "id"]) == 6
    assert bool(df.loc[0, "is_reliable"]) is True
    assert df.loc[0, "status"] == "Reliable"
    assert float(df.loc[0, "a_outer"]) > float(df.loc[0, "b_outer"]) > 0.0


def test_result_to_polars() -> None:
    pl = pytest.importorskip("polars")
    expected_cols = [
        "id",
        "status",
        "is_reliable",
        "x",
        "y",
        "a_outer",
        "b_outer",
        "angle_rad",
        "quality",
        "pyramid_level",
        "scale",
    ]

    empty_df = cctag.DetectionResult().to_polars()
    assert isinstance(empty_df, pl.DataFrame)
    assert empty_df.columns == expected_cols
    assert empty_df.height == 0

    img = cctag.generate(marker_id=6, crowns=3, size=256)
    rel = cctag.detect(img, crowns=3, reliable_only=True)
    df = rel.to_polars()
    assert df.columns == expected_cols
    assert df.height == 1
    assert df["id"][0] == 6
    assert df["is_reliable"][0] is True
    assert df["status"][0] == "Reliable"
    assert df["a_outer"][0] > df["b_outer"][0] > 0.0
