"""Input validation, normalization helpers, and typing aliases for ``cctag``."""

from __future__ import annotations

import io
import os
from typing import Any, Literal, Protocol, Union, runtime_checkable

import numpy as np
from numpy.typing import NDArray

from ._cctag import InvalidImageError

ColorOrder = Literal["rgb", "bgr"]
"""Accepted channel ordering for 3- and 4-channel NumPy arrays (``"rgb"`` or ``"bgr"``)."""

ErrorPolicy = Literal["raise", "skip"]
"""Error-handling policy for batch detection (``"raise"`` or ``"skip"``)."""


@runtime_checkable
class PILImageLike(Protocol):
    """Duck-typing protocol for PIL/Pillow images without requiring Pillow at runtime.

    Any object exposing ``mode``, ``size``, ``convert(mode)``, and
    ``__array_interface__`` (matching ``PIL.Image.Image``) is accepted wherever
    an ``ImageSource`` is expected. Objects exposing ``__array__`` are also
    accepted at runtime.
    """

    @property
    def mode(self) -> str:
        """Pillow image mode string (e.g., ``"L"``, ``"RGB"``, ``"RGBA"``)."""
        ...

    @property
    def size(self) -> tuple[int, int]:
        """Image dimensions as ``(width, height)`` in pixels."""
        ...

    def convert(self, mode: str) -> PILImageLike:
        """Return a converted copy of the image in the requested ``mode``."""
        ...

    @property
    def __array_interface__(self) -> dict[str, Any]:
        """NumPy array-interface mapping exposed by ``PIL.Image.Image``."""
        ...


ImageSource = Union[
    str,
    "os.PathLike[str]",
    bytes,
    bytearray,
    io.BytesIO,
    NDArray[np.uint8],
    PILImageLike,
]
"""Union of all image inputs accepted by ``detect``, ``Detector``, and ``draw_overlay``."""


def validate_color_order(color_order: str) -> ColorOrder:
    """Validate and normalize ``color_order`` to ``'rgb'`` or ``'bgr'``."""
    lowered = color_order.lower()
    if lowered == "rgb":
        return "rgb"
    if lowered == "bgr":
        return "bgr"
    raise InvalidImageError(
        f"invalid color_order {color_order!r} (expected 'rgb' or 'bgr')"
    )


def validate_on_error(on_error: str) -> ErrorPolicy:
    """Validate the batch error-handling policy (``'raise'`` or ``'skip'``)."""
    lowered = on_error.lower()
    if lowered == "raise":
        return "raise"
    if lowered == "skip":
        return "skip"
    raise ValueError(
        f"invalid on_error policy {on_error!r} (expected 'raise' or 'skip')"
    )


def is_path_source(source: object) -> bool:
    """Return ``True`` if ``source`` is a filesystem path (``str`` or ``os.PathLike``)."""
    return isinstance(source, (str, os.PathLike))


def is_bytes_source(source: object) -> bool:
    """Return ``True`` if ``source`` holds encoded image bytes in memory."""
    return isinstance(source, (bytes, bytearray, io.BytesIO))


def extract_bytes(source: bytes | bytearray | io.BytesIO) -> bytes:
    """Extract raw ``bytes`` from ``bytes``, ``bytearray``, or ``io.BytesIO``."""
    if isinstance(source, bytes):
        return source
    if isinstance(source, bytearray):
        return bytes(source)
    if isinstance(source, io.BytesIO):
        return source.getvalue()
    raise InvalidImageError(
        f"unsupported byte source ({type(source).__name__}): "
        "expected bytes, bytearray, or io.BytesIO"
    )


def _is_pil_image(source: object) -> bool:
    return (
        hasattr(source, "mode")
        and hasattr(source, "size")
        and callable(getattr(source, "convert", None))
        and (hasattr(source, "__array_interface__") or hasattr(source, "__array__"))
    )


def to_uint8_array(source: NDArray[np.uint8] | PILImageLike) -> NDArray[np.uint8]:
    """Validate and normalize a NumPy array or PIL-like image to a uint8 array.

    Non-contiguous views (e.g. OpenCV ROIs or channel-reversed slices) are passed
    straight to Rust to avoid an extra full-array copy under the GIL.
    """
    if not isinstance(source, np.ndarray) and _is_pil_image(source):
        mode = source.mode
        if mode not in ("L", "RGB", "RGBA"):
            source = source.convert("RGB")
        arr_any = np.asarray(source)
    elif isinstance(source, np.ndarray):
        arr_any = source
    else:
        raise InvalidImageError(
            f"unsupported image source ({type(source).__name__}): "
            "expected str, Path, bytes, bytearray, io.BytesIO, np.ndarray, or PIL.Image"
        )

    if arr_any.dtype != np.uint8:
        raise InvalidImageError(
            f"invalid NumPy dtype ({arr_any.dtype}): uint8 (0..255) is required"
        )
    if arr_any.ndim not in (2, 3):
        raise InvalidImageError(
            f"invalid array dimensions ({arr_any.ndim}D): expected shape (H, W) or (H, W, C)"
        )
    return arr_any
