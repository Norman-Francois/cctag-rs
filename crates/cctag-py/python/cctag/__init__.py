"""Détecteur de marqueurs fiduciaires CCTag 100 % Rust avec bindings NumPy/OpenCV."""

from __future__ import annotations

import os
from collections.abc import Sequence

from ._cctag import (
    BankError,
    CctagError,
    Ellipse,
    InvalidImageError,
    InvalidParamsError,
    Marker,
    MarkerBank,
    OverlayStyle,
    Params,
    Status,
    __version__,
    generate,
    generate_svg,
)
from ._cctag import Detector as _NativeDetector
from ._input import (
    ColorOrder,
    ImageSource,
    PILImageLike,
    draw_overlay,
    to_uint8_array,
    validate_color_order,
)
from .result import DetectionResult


class Detector:
    """Détecteur réutilisable encapsulant une configuration `Params` et une `MarkerBank`."""

    __slots__ = ("_native",)

    def __init__(
        self,
        params: Params | None = None,
        bank: MarkerBank | None = None,
    ) -> None:
        self._native = _NativeDetector(params=params, bank=bank)

    @property
    def params(self) -> Params:
        return self._native.params

    @property
    def bank(self) -> MarkerBank:
        return self._native.bank

    def detect(
        self,
        source: ImageSource,
        *,
        reliable_only: bool = False,
        color_order: ColorOrder = "rgb",
    ) -> DetectionResult:
        """Détecte les marqueurs sur un fichier, un `np.ndarray` ou une image PIL."""
        order = validate_color_order(color_order)
        if isinstance(source, (str, os.PathLike)):
            markers = self._native.detect_file(os.fspath(source))
        else:
            arr = to_uint8_array(source)
            if arr.ndim == 2:
                markers = self._native.detect_array2(arr)
            else:
                markers = self._native.detect_array3(arr, color_order=order)
        res = DetectionResult(markers)
        return res.reliable if reliable_only else res

    def detect_batch(
        self,
        sources: Sequence[ImageSource],
        *,
        reliable_only: bool = False,
        color_order: ColorOrder = "rgb",
    ) -> list[DetectionResult]:
        """Détecte un lot d'images en parallèle (ordre d'entrée préservé, GIL libéré)."""
        order = validate_color_order(color_order)
        items = list(sources)
        if not items:
            return []

        if all(isinstance(item, (str, os.PathLike)) for item in items):
            paths: list[str] = [os.fspath(item) for item in items]  # type: ignore[arg-type]
            raw_batch = self._native.detect_batch_files(paths)
        elif all(not isinstance(item, (str, os.PathLike)) for item in items):
            arrays = [to_uint8_array(item) for item in items]  # type: ignore[arg-type]
            raw_batch = self._native.detect_batch_arrays(arrays, color_order=order)
        else:
            # Lot mixte (chemins + tableaux en mémoire) : résolu image par image proprement.
            return [
                self.detect(item, reliable_only=reliable_only, color_order=order)
                for item in items
            ]

        out: list[DetectionResult] = []
        for markers in raw_batch:
            res = DetectionResult(markers)
            out.append(res.reliable if reliable_only else res)
        return out

    def __repr__(self) -> str:
        return repr(self._native)


def _build_params(
    params: Params | None,
    crowns: int,
    threads: int | None,
    max_concurrent: int | None = None,
) -> Params:
    cfg = params.copy() if params is not None else Params(n_crowns=crowns)
    if threads is not None:
        cfg.num_threads = threads
    if max_concurrent is not None:
        cfg.max_concurrent_images = max_concurrent
    cfg.validate()
    return cfg


def detect(
    source: ImageSource,
    *,
    params: Params | None = None,
    crowns: int = 3,
    threads: int | None = None,
    reliable_only: bool = False,
    color_order: ColorOrder = "rgb",
) -> DetectionResult:
    """Détecte les marqueurs CCTag depuis un chemin image, un `np.ndarray` ou une image PIL.

    Pour des images chargées avec OpenCV (`cv2.imread`), passer ``color_order='bgr'``.
    """
    cfg = _build_params(params, crowns=crowns, threads=threads)
    return Detector(params=cfg).detect(
        source,
        reliable_only=reliable_only,
        color_order=color_order,
    )


def detect_batch(
    sources: Sequence[ImageSource],
    *,
    params: Params | None = None,
    crowns: int = 3,
    threads: int | None = None,
    max_concurrent: int | None = None,
    reliable_only: bool = False,
    color_order: ColorOrder = "rgb",
) -> list[DetectionResult]:
    """Détecte un lot d'images en parallèle via Rayon (GIL libéré)."""
    cfg = _build_params(
        params,
        crowns=crowns,
        threads=threads,
        max_concurrent=max_concurrent,
    )
    return Detector(params=cfg).detect_batch(
        sources,
        reliable_only=reliable_only,
        color_order=color_order,
    )


__all__ = [
    "__version__",
    "BankError",
    "CctagError",
    "ColorOrder",
    "DetectionResult",
    "Detector",
    "Ellipse",
    "ImageSource",
    "InvalidImageError",
    "InvalidParamsError",
    "Marker",
    "MarkerBank",
    "OverlayStyle",
    "PILImageLike",
    "Params",
    "Status",
    "detect",
    "detect_batch",
    "draw_overlay",
    "generate",
    "generate_svg",
]
