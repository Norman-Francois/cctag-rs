"""Immutable detection result container with NumPy, CSV, JSON, and DataFrame exports."""

from __future__ import annotations

import csv
import html
import importlib
import io
import json
import os
from collections.abc import Iterator, Sequence
from typing import TYPE_CHECKING, Any, cast, overload

import numpy as np
from numpy.typing import NDArray

from ._cctag import Marker, OverlayStyle
from ._input import ColorOrder, ImageSource
from ._overlay import draw_overlay

if TYPE_CHECKING:
    import pandas as pd
    import polars as pl

_CSV_COLUMNS: tuple[str, ...] = (
    "id",
    "status",
    "x",
    "y",
    "a_outer",
    "b_outer",
    "angle_rad",
    "quality",
    "pyramid_level",
    "scale",
)

_DATAFRAME_COLUMNS: tuple[str, ...] = (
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


class DetectionResult(Sequence[Marker]):
    """Immutable sequence of detected markers with NumPy, CSV, JSON, and DataFrame helpers.

    Supports indexing (``res[0]``), slicing (``res[:2]`` returning a
    ``DetectionResult``), ``len(res)``, iteration, truthiness (``bool(res)`` is
    ``True`` when non-empty), equality, and rich HTML table rendering in Jupyter.

    Parameters
    ----------
    markers : Sequence[Marker], optional
        Detected markers to wrap in an immutable tuple.
    """

    __slots__ = ("_markers",)

    def __init__(self, markers: Sequence[Marker] = ()) -> None:
        self._markers: tuple[Marker, ...] = tuple(markers)

    def __len__(self) -> int:
        return len(self._markers)

    def __iter__(self) -> Iterator[Marker]:
        return iter(self._markers)

    @overload
    def __getitem__(self, index: int) -> Marker: ...

    @overload
    def __getitem__(self, index: slice) -> DetectionResult: ...

    def __getitem__(self, index: int | slice) -> Marker | DetectionResult:
        if isinstance(index, slice):
            return DetectionResult(self._markers[index])
        return self._markers[index]

    def __bool__(self) -> bool:
        return bool(self._markers)

    def __eq__(self, other: object) -> bool:
        if isinstance(other, DetectionResult):
            return self._markers == other._markers
        return NotImplemented

    def __repr__(self) -> str:
        rel = sum(1 for m in self._markers if m.is_reliable)
        return f"DetectionResult(total={len(self._markers)}, reliable={rel})"

    @property
    def reliable(self) -> DetectionResult:
        """Subset containing only reliably identified markers (``Status.Reliable``).

        Returns
        -------
        DetectionResult
            New result containing only markers with ``m.is_reliable == True``.
        """
        return DetectionResult([m for m in self._markers if m.is_reliable])

    def by_id(self, marker_id: int) -> Marker | None:
        """Return the first marker matching ``marker_id``, preferring reliable detections.

        Parameters
        ----------
        marker_id : int
            0-based marker identifier (``0..=31`` for 3 crowns, ``0..=127`` for 4 crowns).

        Returns
        -------
        Marker | None
            First matching reliable marker if one exists, otherwise the first
            matching non-reliable marker, or ``None`` if no marker has that ID.
        """
        for m in self._markers:
            if m.is_reliable and m.id == marker_id:
                return m
        for m in self._markers:
            if m.id == marker_id:
                return m
        return None

    def to_dict_by_id(self) -> dict[int, Marker]:
        """Map ``{id: Marker}`` for all identified markers (first occurrence wins).

        Markers with ``id is None`` are omitted.

        Returns
        -------
        dict[int, Marker]
            Mapping from 0-based marker ID to its first detected ``Marker``.
        """
        out: dict[int, Marker] = {}
        for m in self._markers:
            if m.id is not None and m.id not in out:
                out[m.id] = m
        return out

    def ids(self) -> list[int | None]:
        """Return marker IDs in detection order.

        Returns
        -------
        list[int | None]
            0-based ID for each marker, or ``None`` for unidentified candidates.
        """
        return [m.id for m in self._markers]

    def centers(self) -> NDArray[np.float32]:
        """Return marker ``(x, y)`` centers as a float32 NumPy array.

        Coordinates follow the OpenCV pixel-center convention where ``(0, 0)`` is
        the center of the top-left pixel.

        Returns
        -------
        numpy.ndarray
            Array of shape ``(N, 2)`` and dtype ``float32`` (shape ``(0, 2)`` when empty).
        """
        if not self._markers:
            return np.empty((0, 2), dtype=np.float32)
        return np.array([(m.x, m.y) for m in self._markers], dtype=np.float32)

    def to_dicts(self) -> list[dict[str, Any]]:
        """Serialize each marker to a Python dictionary via :meth:`Marker.to_dict`.

        Returns
        -------
        list[dict[str, Any]]
            One dictionary per marker, including its ``(3, 3)`` ``homography`` ndarray.
        """
        return [m.to_dict() for m in self._markers]

    def to_json(self, *, indent: int | None = 2) -> str:
        """Export detections as a JSON array string using the flat Python schema.

        Each marker is serialized via :meth:`Marker.to_dict` with ``homography``
        flattened to a 9-element row-major list (keys: ``id``, ``x``, ``y``,
        ``quality``, ``status``, ``is_reliable``, ``pyramid_level``, ``scale``,
        ``homography``, plus optional ``outer_a``, ``outer_b``, ``outer_angle``
        when an outer ellipse is present).

        Notes
        -----
        This flat schema differs from ``cctag --json`` and ``cctag-wasm``, which
        serialize Rust's nested ``DetectedMarker`` (``center``, ``ellipses``).
        Only :meth:`Params.to_json` shares the exact JSON schema with the CLI
        (``--config``).

        Parameters
        ----------
        indent : int | None, default 2
            Indentation level passed to ``json.dumps`` (``None`` for compact output).

        Returns
        -------
        str
            JSON-encoded array of flat marker objects.
        """
        payload = []
        for m in self._markers:
            d = m.to_dict()
            d["homography"] = m.homography.reshape(-1).tolist()
            payload.append(d)
        return json.dumps(payload, indent=indent)

    def to_csv(self, path: str | os.PathLike[str] | None = None) -> str:
        """Export detections as CSV using the harmonized Python schema.

        Columns: ``id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level,scale``.
        If a marker has no outer ellipse, ``a_outer``, ``b_outer``, and ``angle_rad``
        are written as ``0.000000``. Unidentified markers have an empty ``id`` cell.

        Parameters
        ----------
        path : str | os.PathLike[str] | None, optional
            If provided, write the UTF-8 CSV content to this file path.

        Returns
        -------
        str
            The generated CSV text (always returned, even when ``path`` is given).
        """
        buf = io.StringIO()
        writer = csv.writer(buf, lineterminator="\n")
        writer.writerow(_CSV_COLUMNS)
        for m in self._markers:
            outer = m.outer_ellipse
            a_outer = f"{outer.a:.6f}" if outer is not None else "0.000000"
            b_outer = f"{outer.b:.6f}" if outer is not None else "0.000000"
            angle_rad = f"{outer.angle:.6f}" if outer is not None else "0.000000"
            writer.writerow(
                [
                    "" if m.id is None else m.id,
                    str(m.status),
                    f"{m.x:.6f}",
                    f"{m.y:.6f}",
                    a_outer,
                    b_outer,
                    angle_rad,
                    f"{m.quality:.6f}",
                    m.pyramid_level,
                    f"{m.scale:.3f}",
                ]
            )
        text = buf.getvalue()
        if path is not None:
            with open(os.fspath(path), "w", encoding="utf-8", newline="") as f:
                f.write(text)
        return text

    def to_pandas(self) -> pd.DataFrame:
        """Convert detections to a ``pandas.DataFrame`` (requires ``cctag-rs[pandas]``).

        Columns:
        ``id,status,is_reliable,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level,scale``.
        Empty results still produce a DataFrame with these exact column names.

        Returns
        -------
        pandas.DataFrame
            One row per detected marker.

        Raises
        ------
        ImportError
            If ``pandas`` is not installed.
        """
        try:
            pandas_mod = importlib.import_module("pandas")
        except ImportError as exc:
            raise ImportError(
                "pandas is not installed (pip install 'cctag-rs[pandas]')"
            ) from exc
        rows = self._flat_rows()
        return cast("pd.DataFrame", pandas_mod.DataFrame(rows, columns=list(_DATAFRAME_COLUMNS)))

    def to_polars(self) -> pl.DataFrame:
        """Convert detections to a ``polars.DataFrame`` (requires ``cctag-rs[polars]``).

        Columns:
        ``id,status,is_reliable,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level,scale``.
        Empty results still produce a DataFrame with these exact column names.

        Returns
        -------
        polars.DataFrame
            One row per detected marker.

        Raises
        ------
        ImportError
            If ``polars`` is not installed.
        """
        try:
            polars_mod = importlib.import_module("polars")
        except ImportError as exc:
            raise ImportError(
                "polars is not installed (pip install 'cctag-rs[polars]')"
            ) from exc
        rows = self._flat_rows()
        if not rows:
            empty_cols: dict[str, list[Any]] = {col: [] for col in _DATAFRAME_COLUMNS}
            return cast("pl.DataFrame", polars_mod.DataFrame(empty_cols))
        return cast("pl.DataFrame", polars_mod.DataFrame(rows))

    def _flat_rows(self) -> list[dict[str, Any]]:
        rows: list[dict[str, Any]] = []
        for m in self._markers:
            outer = m.outer_ellipse
            rows.append(
                {
                    "id": m.id,
                    "status": str(m.status),
                    "is_reliable": m.is_reliable,
                    "x": m.x,
                    "y": m.y,
                    "a_outer": outer.a if outer is not None else None,
                    "b_outer": outer.b if outer is not None else None,
                    "angle_rad": outer.angle if outer is not None else None,
                    "quality": m.quality,
                    "pyramid_level": m.pyramid_level,
                    "scale": m.scale,
                }
            )
        return rows

    def draw(
        self,
        image: ImageSource,
        *,
        style: OverlayStyle | None = None,
        color_order: ColorOrder = "rgb",
    ) -> NDArray[np.uint8]:
        """Render these markers onto ``image`` and return an annotated color array.

        Convenience wrapper around :func:`draw_overlay`.

        Parameters
        ----------
        image : ImageSource
            File path, encoded bytes, ``uint8`` NumPy array, or PIL/Pillow image.
        style : OverlayStyle | None, optional
            Custom colors and drawing toggles. Uses default style when ``None``.
        color_order : {"rgb", "bgr"}, default "rgb"
            Channel order of both the input array (if applicable), style colors,
            and returned annotated image. Use ``"bgr"`` for OpenCV display/saving.

        Returns
        -------
        numpy.ndarray
            Annotated ``uint8`` image of shape ``(H, W, 3)``.
        """
        return draw_overlay(image, self._markers, style=style, color_order=color_order)

    def _repr_html_(self) -> str:
        """Render an HTML summary table for Jupyter notebooks."""
        if not self._markers:
            return "<div><strong>DetectionResult</strong> (0 markers)</div>"
        header = (
            "<table><thead><tr>"
            "<th>ID</th><th>Center (x, y)</th><th>Quality</th>"
            "<th>Level</th><th>Status</th>"
            "</tr></thead><tbody>"
        )
        rows = []
        for m in self._markers:
            id_txt = "-" if m.id is None else str(m.id)
            status_txt = html.escape(str(m.status))
            rows.append(
                f"<tr><td>{id_txt}</td>"
                f"<td>({m.x:.2f}, {m.y:.2f})</td>"
                f"<td>{m.quality:.3f}</td>"
                f"<td>{m.pyramid_level}</td>"
                f"<td>{status_txt}</td></tr>"
            )
        return f"{header}{''.join(rows)}</tbody></table>"
