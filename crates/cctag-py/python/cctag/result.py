from __future__ import annotations

import csv
import html
import importlib
import io
import json
import os
from collections.abc import Iterator, Sequence
from typing import Any, overload

import numpy as np
from numpy.typing import NDArray

from ._cctag import Marker, OverlayStyle
from ._input import ColorOrder, ImageSource, draw_overlay


class DetectionResult(Sequence[Marker]):
    """Collection de marqueurs détectés compatible `list[Marker]` et orientée NumPy/Data."""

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
        """Sous-ensemble ne contenant que les marqueurs identifiés de façon fiable."""
        return DetectionResult([m for m in self._markers if m.is_reliable])

    def by_id(self, marker_id: int) -> Marker | None:
        """Retourne le premier marqueur fiable portant `marker_id` (ou n'importe lequel)."""
        for m in self._markers:
            if m.is_reliable and m.id == marker_id:
                return m
        for m in self._markers:
            if m.id == marker_id:
                return m
        return None

    def to_dict_by_id(self) -> dict[int, Marker]:
        """Dictionnaire `{id: Marker}` pour tous les marqueurs identifiés."""
        out: dict[int, Marker] = {}
        for m in self._markers:
            if m.id is not None and m.id not in out:
                out[m.id] = m
        return out

    def ids(self) -> list[int | None]:
        """Liste des identifiants dans l'ordre des marqueurs."""
        return [m.id for m in self._markers]

    def centers(self) -> NDArray[np.float32]:
        """Coordonnées `(x, y)` de tous les marqueurs en tableau NumPy `(N, 2)` float32."""
        if not self._markers:
            return np.empty((0, 2), dtype=np.float32)
        return np.array([(m.x, m.y) for m in self._markers], dtype=np.float32)

    def to_dicts(self) -> list[dict[str, Any]]:
        """Sérialise chaque marqueur en dictionnaire Python (avec `homography`)."""
        return [m.to_dict() for m in self._markers]

    def to_json(self, *, indent: int | None = 2) -> str:
        """Exporte la détection en chaîne JSON lisible (compatible avec la CLI)."""
        payload = []
        for m in self._markers:
            d = m.to_dict()
            d["homography"] = m.homography.reshape(-1).tolist()
            payload.append(d)
        return json.dumps(payload, indent=indent)

    def to_csv(self, path: str | os.PathLike[str] | None = None) -> str:
        """Exporte un tableau CSV (et l'écrit sur disque si `path` est fourni)."""
        buf = io.StringIO()
        writer = csv.writer(buf, lineterminator="\n")
        writer.writerow(
            [
                "id",
                "x",
                "y",
                "quality",
                "status",
                "pyramid_level",
                "scale",
                "a_outer",
                "b_outer",
                "angle_rad",
            ]
        )
        for m in self._markers:
            outer = m.outer_ellipse
            a_outer = f"{outer.a:.6f}" if outer is not None else "0.000000"
            b_outer = f"{outer.b:.6f}" if outer is not None else "0.000000"
            angle_rad = f"{outer.angle:.6f}" if outer is not None else "0.000000"
            writer.writerow(
                [
                    "" if m.id is None else m.id,
                    f"{m.x:.6f}",
                    f"{m.y:.6f}",
                    f"{m.quality:.6f}",
                    str(m.status),
                    m.pyramid_level,
                    f"{m.scale:.3f}",
                    a_outer,
                    b_outer,
                    angle_rad,
                ]
            )
        text = buf.getvalue()
        if path is not None:
            with open(os.fspath(path), "w", encoding="utf-8", newline="") as f:
                f.write(text)
        return text

    def to_pandas(self) -> Any:
        """Convertit les marqueurs en `pandas.DataFrame` (dépendance optionnelle)."""
        try:
            pd = importlib.import_module("pandas")
        except ImportError as exc:
            raise ImportError(
                "pandas n'est pas installé (pip install 'cctag-rs[pandas]')"
            ) from exc
        rows = self._flat_rows()
        return pd.DataFrame(rows)

    def to_polars(self) -> Any:
        """Convertit les marqueurs en `polars.DataFrame` (dépendance optionnelle)."""
        try:
            pl = importlib.import_module("polars")
        except ImportError as exc:
            raise ImportError(
                "polars n'est pas installé (pip install 'cctag-rs[polars]')"
            ) from exc
        rows = self._flat_rows()
        return pl.DataFrame(rows)

    def _flat_rows(self) -> list[dict[str, Any]]:
        rows: list[dict[str, Any]] = []
        for m in self._markers:
            outer = m.outer_ellipse
            rows.append(
                {
                    "id": m.id,
                    "x": m.x,
                    "y": m.y,
                    "quality": m.quality,
                    "status": str(m.status),
                    "is_reliable": m.is_reliable,
                    "pyramid_level": m.pyramid_level,
                    "scale": m.scale,
                    "outer_a": outer.a if outer is not None else None,
                    "outer_b": outer.b if outer is not None else None,
                    "outer_angle": outer.angle if outer is not None else None,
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
        """Dessine ces marqueurs sur `image` (NumPy, PIL ou chemin fichier)."""
        return draw_overlay(image, self._markers, style=style, color_order=color_order)

    def _repr_html_(self) -> str:
        """Rendu HTML structuré pour notebooks Jupyter."""
        if not self._markers:
            return "<div><strong>DetectionResult</strong> (0 marqueur)</div>"
        header = (
            "<table><thead><tr>"
            "<th>ID</th><th>Centre (x, y)</th><th>Qualité</th>"
            "<th>Niveau</th><th>Statut</th>"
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
