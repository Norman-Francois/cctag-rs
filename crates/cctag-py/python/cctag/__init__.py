"""Pure-Rust CCTag fiducial marker detector with NumPy/OpenCV Python bindings.

This package wraps ``cctag-core`` via PyO3 and ``rust-numpy`` (``abi3-py39``).
All compute-heavy detection, batch processing, overlay rendering, and raster target
generation release the Python GIL so Rayon utilizes all configured CPU cores natively.

See Also
--------
Documentation portal : https://norman-francois.github.io/cctag-rs/
Python API reference : https://norman-francois.github.io/cctag-rs/reference/python-api/
"""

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
    """Reusable detector encapsulating a validated :class:`Params` and :class:`MarkerBank`.

    Construct a ``Detector`` once when processing video frames or multi-image folders
    so parameter validation and marker-bank loading happen only once.

    Parameters
    ----------
    params : Params | None, optional
        Detection parameters. When ``None``, uses ``Params.three_crowns()``.
    bank : MarkerBank | None, optional
        Custom signature bank. When ``None``, loads the built-in bank matching
        ``params.n_crowns`` (32 IDs for 3 crowns, 128 IDs for 4 crowns).

    Raises
    ------
    InvalidParamsError
        If ``params`` fails validation (for example ``n_crowns=5`` or ``num_threads=0``).
    BankError
        If loading the built-in bank fails or the supplied bank is empty.

    Examples
    --------
    >>> import cctag
    >>> params = cctag.Params.for_low_contrast(n_crowns=3)
    >>> detector = cctag.Detector(params=params)
    >>> img = cctag.generate(marker_id=0, crowns=3, size=512)
    >>> result = detector.detect(img, reliable_only=True)
    >>> len(result)
    1
    """

    __slots__ = ("_native",)

    def __init__(
        self,
        params: Params | None = None,
        bank: MarkerBank | None = None,
    ) -> None:
        self._native = _NativeDetector(params=params, bank=bank)

    @property
    def params(self) -> Params:
        """Copy of the active, validated detection parameters.

        Modifying the returned object does not mutate this detector.
        """
        return self._native.params

    @property
    def bank(self) -> MarkerBank:
        """Copy of the active marker identification bank.

        Modifying the returned object does not mutate this detector.
        """
        return self._native.bank

    def detect(
        self,
        source: ImageSource,
        *,
        reliable_only: bool = False,
        color_order: ColorOrder = "rgb",
    ) -> DetectionResult:
        """Detect CCTag markers in a single image (GIL released).

        Parameters
        ----------
        source : ImageSource
            File path (``str`` / ``os.PathLike``), encoded image bytes
            (``bytes``, ``bytearray``, ``io.BytesIO``), ``uint8`` NumPy array
            of shape ``(H, W)`` or ``(H, W, 1|3|4)``, or a PIL/Pillow image.
        reliable_only : bool, default False
            If ``True``, return only candidates with ``Status.Reliable``.
        color_order : {"rgb", "bgr"}, default "rgb"
            Channel order of 3- or 4-channel arrays. Pass ``"bgr"`` for OpenCV
            frames (``cv2.imread`` / ``cv2.VideoCapture``). Ignored for file
            paths, encoded bytes, and 2-D grayscale arrays.

        Returns
        -------
        DetectionResult
            Immutable sequence of detected markers sorted deterministically.

        Raises
        ------
        OSError
            If ``source`` is a path that cannot be opened or read.
        InvalidImageError
            If the image cannot be decoded, has an invalid dtype/shape, or
            ``color_order`` is not ``"rgb"`` or ``"bgr"``.
        InvalidParamsError
            If the underlying pipeline rejects parameters.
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
        """Detect markers across a sequence of images in parallel (GIL released).

        Images are processed in chunks bounded by ``params.max_concurrent_images``
        so peak memory stays predictable on large high-resolution batches.
        Input order is strictly preserved and outputs are bit-for-bit deterministic.

        Parameters
        ----------
        sources : Sequence[ImageSource]
            Sequence of paths, encoded byte buffers, NumPy arrays, or PIL images.
            Homogeneous batches (all paths, all bytes, or all arrays) take the
            fastest native Rust path; mixed sequences are resolved per item.
        reliable_only : bool, default False
            If ``True``, keep only ``Status.Reliable`` detections in each result.
        color_order : {"rgb", "bgr"}, default "rgb"
            Channel order for 3- or 4-channel NumPy arrays.
        on_error : {"raise", "skip"}, default "raise"
            Error-handling policy. When ``"skip"``, missing, corrupted, or
            invalid inputs yield an empty ``DetectionResult()`` instead of
            aborting the batch.

        Returns
        -------
        list[DetectionResult]
            One ``DetectionResult`` per input item, in the original order.

        Raises
        ------
        ValueError
            If ``on_error`` is not ``"raise"`` or ``"skip"``.
        OSError
            If a file path cannot be read and ``on_error="raise"``.
        InvalidImageError
            If an image cannot be decoded or has invalid dtype/shape/color order
            and ``on_error="raise"``.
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

        Yields one :class:`DetectionResult` per input item in order, making it
        ideal for streaming huge folders with ``tqdm``. Chunk size equals ``1``
        when ``params.num_threads == 1`` and ``max(1, params.max_concurrent_images)``
        otherwise.

        Parameters
        ----------
        sources : Iterable[ImageSource]
            Any iterable (including generators) of valid image sources.
        reliable_only : bool, default False
            If ``True``, keep only ``Status.Reliable`` detections in each result.
        color_order : {"rgb", "bgr"}, default "rgb"
            Channel order for 3- or 4-channel NumPy arrays.
        on_error : {"raise", "skip"}, default "raise"
            When ``"skip"``, unreadable or invalid items yield an empty
            ``DetectionResult()``.

        Yields
        ------
        DetectionResult
            Detection result corresponding to the next item from ``sources``.

        Raises
        ------
        ValueError
            If ``on_error`` is not ``"raise"`` or ``"skip"``.
        InvalidImageError
            If ``color_order`` is invalid, or an item fails when ``on_error="raise"``.
        OSError
            If a file path cannot be read when ``on_error="raise"``.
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
    """Detect CCTag markers in a single image (one-off convenience wrapper).

    For repeated calls on video frames or batches, construct a :class:`Detector`
    once to avoid re-validating parameters and reloading the marker bank.

    Parameters
    ----------
    source : ImageSource
        File path, encoded bytes (``bytes``, ``bytearray``, ``io.BytesIO``),
        ``uint8`` NumPy array, or PIL/Pillow image.
    params : Params | None, optional
        Custom detection parameters. Copied before applying ``threads`` so the
        caller's instance is never mutated. When ``None``, creates
        ``Params(n_crowns=crowns)``.
    crowns : int, default 3
        Marker family (``3`` for IDs ``0..=31``, ``4`` for IDs ``0..=127``).
        Ignored when ``params`` is provided.
    threads : int | None, optional
        Optional override for ``params.num_threads``: ``None`` uses all CPU
        cores, ``1`` runs sequentially, ``>= 2`` uses a fixed Rayon pool.
        Passing ``0`` raises :class:`InvalidParamsError`.
    reliable_only : bool, default False
        If ``True``, return only ``Status.Reliable`` markers.
    color_order : {"rgb", "bgr"}, default "rgb"
        Channel order for 3- or 4-channel NumPy arrays. Pass ``"bgr"`` for
        OpenCV frames.

    Returns
    -------
    DetectionResult
        Detected markers sorted deterministically.

    Raises
    ------
    InvalidParamsError
        If parameters fail validation (e.g., ``crowns=5`` or ``threads=0``).
    OSError
        If a file path cannot be opened or read.
    InvalidImageError
        If the image cannot be decoded or has invalid dtype/shape/color order.

    Examples
    --------
    >>> import cctag
    >>> img = cctag.generate(marker_id=5, crowns=3, size=512)
    >>> res = cctag.detect(img, crowns=3, reliable_only=True)
    >>> res.ids()
    [5]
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
    """Detect markers across a sequence of images in parallel via Rayon (GIL released).

    Parameters
    ----------
    sources : Sequence[ImageSource]
        Sequence of image sources (paths, encoded bytes, NumPy arrays, or PIL images).
    params : Params | None, optional
        Custom detection parameters. Copied before applying overrides.
    crowns : int, default 3
        Marker family (``3`` or ``4``). Ignored when ``params`` is provided.
    threads : int | None, optional
        Optional override for ``params.num_threads`` (``None`` = auto, ``0`` invalid).
    max_concurrent : int | None, optional
        Optional override for ``params.max_concurrent_images`` (bounds peak RAM).
    reliable_only : bool, default False
        If ``True``, keep only ``Status.Reliable`` markers in each result.
    color_order : {"rgb", "bgr"}, default "rgb"
        Channel order for 3- or 4-channel NumPy arrays.
    on_error : {"raise", "skip"}, default "raise"
        When ``"skip"``, unreadable or corrupt items produce an empty
        ``DetectionResult()``.

    Returns
    -------
    list[DetectionResult]
        One ``DetectionResult`` per input item, preserving input order.

    Raises
    ------
    ValueError
        If ``on_error`` is not ``"raise"`` or ``"skip"``.
    InvalidParamsError
        If parameters fail validation.
    OSError
        If a file path cannot be read and ``on_error="raise"``.
    InvalidImageError
        If an image fails validation/decoding and ``on_error="raise"``.
    """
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
    """Lazily detect an iterable of images in bounded-memory parallel chunks.

    Parameters
    ----------
    sources : Iterable[ImageSource]
        Any iterable or generator yielding image sources.
    params : Params | None, optional
        Custom detection parameters. Copied before applying overrides.
    crowns : int, default 3
        Marker family (``3`` or ``4``). Ignored when ``params`` is provided.
    threads : int | None, optional
        Optional override for ``params.num_threads`` (``None`` = auto, ``0`` invalid).
    max_concurrent : int | None, optional
        Optional override for ``params.max_concurrent_images`` (chunk size).
    reliable_only : bool, default False
        If ``True``, keep only ``Status.Reliable`` markers in each result.
    color_order : {"rgb", "bgr"}, default "rgb"
        Channel order for 3- or 4-channel NumPy arrays.
    on_error : {"raise", "skip"}, default "raise"
        When ``"skip"``, unreadable or corrupt items yield an empty
        ``DetectionResult()``.

    Yields
    ------
    DetectionResult
        Detection result corresponding to each input item in order.

    Raises
    ------
    ValueError
        If ``on_error`` is not ``"raise"`` or ``"skip"``.
    InvalidParamsError
        If parameters fail validation.
    """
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
