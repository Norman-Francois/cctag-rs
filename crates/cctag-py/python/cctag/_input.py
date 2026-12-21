from __future__ import annotations

import io
import os
from collections.abc import Sequence
from typing import Literal, Protocol, Union, runtime_checkable

import numpy as np
from numpy.typing import NDArray

from ._cctag import (
    InvalidImageError,
    Marker,
    OverlayStyle,
    draw_overlay_array,
    draw_overlay_bytes,
    draw_overlay_file,
)

ColorOrder = Literal["rgb", "bgr"]
ErrorPolicy = Literal["raise", "skip"]


@runtime_checkable
class PILImageLike(Protocol):
    """Duck-typing protocol for accepting PIL/Pillow images without requiring Pillow."""

    @property
    def mode(self) -> str: ...
    @property
    def size(self) -> tuple[int, int]: ...
    def convert(self, mode: str) -> PILImageLike: ...
    def __array__(self) -> NDArray[np.uint8]: ...


ImageSource = Union[
    str,
    "os.PathLike[str]",
    bytes,
    bytearray,
    io.BytesIO,
    NDArray[np.uint8],
    PILImageLike,
]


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


def to_uint8_array(source: NDArray[np.uint8] | PILImageLike) -> NDArray[np.uint8]:
    """Validate and normalize a NumPy array or PIL-like image to a uint8 array.

    Non-contiguous views (e.g. OpenCV ROIs or channel-reversed slices) are passed
    straight to Rust to avoid an extra full-array copy under the GIL.
    """
    if not isinstance(source, np.ndarray) and isinstance(source, PILImageLike):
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


def draw_overlay(
    image: ImageSource,
    markers: Sequence[Marker],
    *,
    style: OverlayStyle | None = None,
    color_order: ColorOrder = "rgb",
) -> NDArray[np.uint8]:
    """Render detected markers (ellipses, sub-pixel cross, ID label) onto an image.

    When ``color_order='bgr'``, both the overlay style colors and the returned image use BGR
    ordering for direct use with ``cv2.imshow`` / ``cv2.imwrite``.
    """
    order = validate_color_order(color_order)
    marker_list = list(markers)
    if isinstance(image, (str, os.PathLike)):
        return draw_overlay_file(os.fspath(image), marker_list, style=style, color_order=order)
    if isinstance(image, (bytes, bytearray, io.BytesIO)):
        return draw_overlay_bytes(
            extract_bytes(image), marker_list, style=style, color_order=order
        )
    arr = to_uint8_array(image)
    return draw_overlay_array(arr, marker_list, style=style, color_order=order)
