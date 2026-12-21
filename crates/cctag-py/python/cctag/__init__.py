"""Pure-Rust CCTag fiducial marker detector with NumPy/OpenCV Python bindings."""

from __future__ import annotations

import os
from collections.abc import Iterable, Iterator, Sequence
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    import numpy as np
    from numpy.typing import NDArray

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
    generate_pdf_sheet,
    generate_svg,
)
from ._cctag import Detector as _NativeDetector
from ._input import (
    ColorOrder,
    ErrorPolicy,
    ImageSource,
    PILImageLike,
    extract_bytes,
    is_bytes_source,
    is_path_source,
    to_uint8_array,
    validate_color_order,
    validate_on_error,
)
from ._overlay import draw_overlay
from ._result import DetectionResult


def _chunk_size(params: Params) -> int:
    if params.num_threads == 1:
        return 1
    return max(1, params.max_concurrent_images)


class Detector:
    """Reusable detector encapsulating a validated ``Params`` config and ``MarkerBank``."""

    __slots__ = ("_native",)

    def __init__(
        self,
        params: Params | None = None,
        bank: MarkerBank | None = None,
    ) -> None:
        self._native = _NativeDetector(params=params, bank=bank)

    @property
    def params(self) -> Params:
        """Copy of the active detection parameters."""
        return self._native.params

    @property
    def bank(self) -> MarkerBank:
        """Copy of the marker identification bank."""
        return self._native.bank

    def detect(
        self,
        source: ImageSource,
        *,
        reliable_only: bool = False,
        color_order: ColorOrder = "rgb",
    ) -> DetectionResult:
        """Detect markers from a file path, encoded bytes, ``np.ndarray``, or PIL image.

        Pass ``color_order='bgr'`` for OpenCV frames (``cv2.imread`` / ``cv2.VideoCapture``).
        """
        order = validate_color_order(color_order)
        if is_path_source(source):
            markers = self._native.detect_file(os.fspath(source))  # type: ignore[arg-type]
        elif is_bytes_source(source):
            markers = self._native.detect_bytes(extract_bytes(source))  # type: ignore[arg-type]
        else:
            arr = to_uint8_array(source)  # type: ignore[arg-type]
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
        on_error: ErrorPolicy = "raise",
    ) -> list[DetectionResult]:
        """Detect a batch of images in parallel (input order preserved, GIL released).

        When ``on_error='skip'``, missing, corrupted, or unreadable images yield an empty
        ``DetectionResult()`` instead of aborting the batch. Invalid ``on_error`` values
        raise ``ValueError``.
        """
        order = validate_color_order(color_order)
        policy = validate_on_error(on_error)
        skip_errors = policy == "skip"
        items = list(sources)
        if not items:
            return []

        if all(is_path_source(item) for item in items):
            paths: list[str] = [os.fspath(item) for item in items]  # type: ignore[arg-type]
            raw_batch = self._native.detect_batch_files(paths, skip_errors=skip_errors)
            return self._wrap_batch(raw_batch, reliable_only=reliable_only)

        if all(is_bytes_source(item) for item in items):
            buffers: list[bytes] = [extract_bytes(item) for item in items]  # type: ignore[arg-type]
            raw_batch = self._native.detect_batch_bytes(buffers, skip_errors=skip_errors)
            return self._wrap_batch(raw_batch, reliable_only=reliable_only)

        if all(not is_path_source(item) and not is_bytes_source(item) for item in items):
            if not skip_errors:
                arrays = [to_uint8_array(item) for item in items]  # type: ignore[arg-type]
                raw_batch = self._native.detect_batch_arrays(arrays, color_order=order)
                return self._wrap_batch(raw_batch, reliable_only=reliable_only)

            valid_arrays: list[NDArray[np.uint8]] = []
            valid_indices: list[int] = []
            for idx, item in enumerate(items):
                try:
                    valid_arrays.append(to_uint8_array(item))  # type: ignore[arg-type]
                    valid_indices.append(idx)
                except (InvalidImageError, OSError):
                    continue
            out: list[DetectionResult] = [DetectionResult(()) for _ in items]
            if valid_arrays:
                raw_batch = self._native.detect_batch_arrays(
                    valid_arrays,
                    color_order=order,
                    skip_errors=True,
                )
                for slot, markers in zip(valid_indices, raw_batch):
                    res = DetectionResult(markers)
                    out[slot] = res.reliable if reliable_only else res
            return out

        # Mixed batch (paths, encoded bytes, and/or in-memory arrays): resolve per item.
        out = []
        for item in items:
            try:
                res = self.detect(item, reliable_only=reliable_only, color_order=order)
            except (InvalidImageError, OSError):
                if not skip_errors:
                    raise
                res = DetectionResult(())
            out.append(res)
        return out

    def iter_detect_batch(
        self,
        sources: Iterable[ImageSource],
        *,
        reliable_only: bool = False,
        color_order: ColorOrder = "rgb",
        on_error: ErrorPolicy = "raise",
    ) -> Iterator[DetectionResult]:
        """Lazily detect an iterable of images in bounded-memory parallel chunks.

        Yields one ``DetectionResult`` per input item in order, making it easy to wrap with
        ``tqdm`` on large photogrammetry folders.
        """
        order = validate_color_order(color_order)
        policy = validate_on_error(on_error)
        size = _chunk_size(self.params)

        def _generate() -> Iterator[DetectionResult]:
            chunk: list[ImageSource] = []
            for item in sources:
                chunk.append(item)
                if len(chunk) >= size:
                    yield from self.detect_batch(
                        chunk,
                        reliable_only=reliable_only,
                        color_order=order,
                        on_error=policy,
                    )
                    chunk.clear()
            if chunk:
                yield from self.detect_batch(
                    chunk,
                    reliable_only=reliable_only,
                    color_order=order,
                    on_error=policy,
                )

        return _generate()

    @staticmethod
    def _wrap_batch(
        raw_batch: list[list[Marker]],
        *,
        reliable_only: bool,
    ) -> list[DetectionResult]:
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
    """Detect CCTag markers from a file path, encoded bytes, ``np.ndarray``, or PIL image.

    For images loaded with OpenCV (``cv2.imread``), pass ``color_order='bgr'``.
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
    on_error: ErrorPolicy = "raise",
) -> list[DetectionResult]:
    """Detect a batch of images in parallel via Rayon (GIL released)."""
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
        on_error=on_error,
    )


def iter_detect_batch(
    sources: Iterable[ImageSource],
    *,
    params: Params | None = None,
    crowns: int = 3,
    threads: int | None = None,
    max_concurrent: int | None = None,
    reliable_only: bool = False,
    color_order: ColorOrder = "rgb",
    on_error: ErrorPolicy = "raise",
) -> Iterator[DetectionResult]:
    """Lazily detect an iterable of images in bounded-memory parallel chunks via Rayon."""
    cfg = _build_params(
        params,
        crowns=crowns,
        threads=threads,
        max_concurrent=max_concurrent,
    )
    return Detector(params=cfg).iter_detect_batch(
        sources,
        reliable_only=reliable_only,
        color_order=color_order,
        on_error=on_error,
    )


__all__ = [
    "__version__",
    "BankError",
    "CctagError",
    "ColorOrder",
    "DetectionResult",
    "Detector",
    "Ellipse",
    "ErrorPolicy",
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
    "generate_pdf_sheet",
    "generate_svg",
    "iter_detect_batch",
]
