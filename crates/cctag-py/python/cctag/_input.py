from __future__ import annotations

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
    draw_overlay_file,
)

ColorOrder = Literal["rgb", "bgr"]


@runtime_checkable
class PILImageLike(Protocol):
    """Protocole duck-typing pour accepter une image PIL sans imposer Pillow."""

    @property
    def mode(self) -> str: ...
    @property
    def size(self) -> tuple[int, int]: ...
    def convert(self, mode: str) -> PILImageLike: ...
    def __array__(self) -> NDArray[np.uint8]: ...


ImageSource = Union[str, "os.PathLike[str]", NDArray[np.uint8], PILImageLike]


def validate_color_order(color_order: str) -> ColorOrder:
    lowered = color_order.lower()
    if lowered == "rgb":
        return "rgb"
    if lowered == "bgr":
        return "bgr"
    raise InvalidImageError(f"color_order invalide {color_order!r} (attendu 'rgb' ou 'bgr')")


def to_uint8_array(source: NDArray[np.uint8] | PILImageLike) -> NDArray[np.uint8]:
    """Valide et normalise un ndarray NumPy ou un objet PIL en tableau uint8 2D/3D."""
    if not isinstance(source, np.ndarray) and isinstance(source, PILImageLike):
        mode = source.mode
        if mode not in ("L", "RGB", "RGBA"):
            source = source.convert("RGB")
        arr_any = np.asarray(source)
    elif isinstance(source, np.ndarray):
        arr_any = source
    else:
        raise InvalidImageError(
            f"source image non supportée ({type(source).__name__}) : "
            "attendu str, Path, np.ndarray ou PIL.Image"
        )

    if arr_any.dtype != np.uint8:
        raise InvalidImageError(
            f"dtype NumPy invalide ({arr_any.dtype}) : uint8 requis (0..255)"
        )
    if arr_any.ndim not in (2, 3):
        raise InvalidImageError(
            f"dimension tableau invalide ({arr_any.ndim}D) : forme (H, W) ou (H, W, C) attendue"
        )
    if not arr_any.flags.c_contiguous:
        arr_any = np.ascontiguousarray(arr_any)
    return arr_any


def draw_overlay(
    image: ImageSource,
    markers: Sequence[Marker],
    *,
    style: OverlayStyle | None = None,
    color_order: ColorOrder = "rgb",
) -> NDArray[np.uint8]:
    """Dessine les marqueurs détectés (ellipses, croix sous-pixel, ID) sur une image.

    Si ``color_order='bgr'``, les couleurs du style et l'image retournée sont au format BGR
    directement exploitable par ``cv2.imshow`` / ``cv2.imwrite``.
    """
    order = validate_color_order(color_order)
    marker_list = list(markers)
    if isinstance(image, (str, os.PathLike)):
        return draw_overlay_file(os.fspath(image), marker_list, style=style, color_order=order)
    arr = to_uint8_array(image)
    return draw_overlay_array(arr, marker_list, style=style, color_order=order)
