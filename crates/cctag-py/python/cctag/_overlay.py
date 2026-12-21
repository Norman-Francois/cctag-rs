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
