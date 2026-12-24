"""High-level RGB/BGR visual overlay rendering for detected CCTag markers."""

from __future__ import annotations

import io
import os
from collections.abc import Sequence

import numpy as np
from numpy.typing import NDArray

from ._cctag import (
    Marker,
    OverlayStyle,
    draw_overlay_array,
    draw_overlay_bytes,
    draw_overlay_file,
)
from ._input import (
    ColorOrder,
    ImageSource,
    extract_bytes,
    to_uint8_array,
    validate_color_order,
)


def draw_overlay(
    image: ImageSource,
    markers: Sequence[Marker],
    *,
    style: OverlayStyle | None = None,
    color_order: ColorOrder = "rgb",
) -> NDArray[np.uint8]:
    """Render detected markers (ellipses, sub-pixel cross, ID label) onto an image.

    Parameters
    ----------
    image : ImageSource
        File path, encoded bytes (``bytes``, ``bytearray``, ``io.BytesIO``),
        ``uint8`` NumPy array of shape ``(H, W)`` or ``(H, W, 1|3|4)``, or a
        PIL/Pillow image.
    markers : Sequence[Marker]
        Markers to render (a ``DetectionResult`` or ``list[Marker]``).
    style : OverlayStyle | None, optional
        Drawing colors and toggles. Defaults to ``OverlayStyle()`` when ``None``.
    color_order : {"rgb", "bgr"}, default "rgb"
        When ``"bgr"``, both the overlay style colors and the returned image use
        BGR ordering for direct use with ``cv2.imshow`` / ``cv2.imwrite``.

    Returns
    -------
    numpy.ndarray
        Annotated ``uint8`` image with shape ``(H, W, 3)`` in ``color_order``.

    Raises
    ------
    OSError
        If ``image`` is a file path that cannot be opened or read.
    InvalidImageError
        If ``image`` cannot be decoded, is empty, has an unsupported dtype/shape,
        or ``color_order`` is invalid.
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
