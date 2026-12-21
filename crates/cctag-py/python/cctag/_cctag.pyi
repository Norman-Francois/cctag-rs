from __future__ import annotations

import os
from collections.abc import Sequence
from typing import Any

import numpy as np
from numpy.typing import NDArray

__version__: str

class CctagError(Exception): ...
class InvalidParamsError(CctagError): ...
class InvalidImageError(CctagError): ...
class BankError(CctagError): ...

class Status:
    Reliable: Status
    Unidentified: Status
    NoSelectedCuts: Status
    Rejected: Status
    def __int__(self) -> int: ...
    def __eq__(self, other: object) -> bool: ...
    def __ne__(self, other: object) -> bool: ...

class Ellipse:
    @property
    def center(self) -> tuple[float, float]: ...
    @property
    def x(self) -> float: ...
    @property
    def y(self) -> float: ...
    @property
    def a(self) -> float: ...
    @property
    def b(self) -> float: ...
    @property
    def angle(self) -> float: ...
    @property
    def area(self) -> float: ...
    @property
    def eccentricity(self) -> float: ...
    @property
    def bbox(self) -> tuple[float, float, float, float]: ...
    def sample_points(self, n: int = 64) -> NDArray[np.float32]: ...
    def contains(self, x: float, y: float) -> bool: ...
    def conic(self) -> NDArray[np.float32]: ...
    def to_dict(self) -> dict[str, float]: ...
    def __eq__(self, other: object) -> bool: ...

class Marker:
    @property
    def id(self) -> int | None: ...
    @property
    def center(self) -> tuple[float, float]: ...
    @property
    def x(self) -> float: ...
    @property
    def y(self) -> float: ...
    @property
    def ellipses(self) -> list[Ellipse]: ...
    @property
    def outer_ellipse(self) -> Ellipse | None: ...
    @property
    def inner_ellipse(self) -> Ellipse | None: ...
    @property
    def homography(self) -> NDArray[np.float32]: ...
    @property
    def pyramid_level(self) -> int: ...
    @property
    def scale(self) -> float: ...
    @property
    def quality(self) -> float: ...
    @property
    def status(self) -> Status: ...
    @property
    def is_reliable(self) -> bool: ...
    @property
    def bbox(self) -> tuple[float, float, float, float] | None: ...
    def quad_corners(self) -> NDArray[np.float32] | None: ...
    def image_to_plane(self, x: float, y: float) -> tuple[float, float] | None: ...
    def image_to_plane_many(self, points: NDArray[np.float32]) -> NDArray[np.float32]: ...
    def plane_to_image(self, x: float, y: float) -> tuple[float, float] | None: ...
    def plane_to_image_many(self, points: NDArray[np.float32]) -> NDArray[np.float32]: ...
    def to_dict(self) -> dict[str, Any]: ...
    def __eq__(self, other: object) -> bool: ...

class Params:
    def __init__(
        self,
        *,
        canny_thr_low: float | None = None,
        canny_thr_high: float | None = None,
        dist_search: int | None = None,
        thr_gradient_mag_in_vote: int | None = None,
        angle_voting: float | None = None,
        ratio_voting: float | None = None,
        average_vote_min: float | None = None,
        thr_median_distance_ellipse: float | None = None,
        maximum_nb_seeds: int | None = None,
        maximum_nb_candidates_loop_two: int | None = None,
        n_crowns: int | None = None,
        min_points_segment_candidate: int | None = None,
        min_votes_to_select_candidate: int | None = None,
        thresh_robust_estimation_of_outer_ellipse: float | None = None,
        ellipse_growing_elliptic_hull_width: float | None = None,
        window_size_on_inner_elliptic_segment: int | None = None,
        number_of_multires_layers: int | None = None,
        number_of_processed_multires_layers: int | None = None,
        n_samples_outer_ellipse: int | None = None,
        num_cuts_in_ident_step: int | None = None,
        num_samples_outer_edge_points_refinement: int | None = None,
        cuts_selection_trials: int | None = None,
        sample_cut_length: int | None = None,
        imaged_center_n_grid_sample: int | None = None,
        imaged_center_neighbour_size: float | None = None,
        min_ident_proba: float | None = None,
        use_lm_dif: bool | None = None,
        search_for_another_segment: bool | None = None,
        do_identification: bool | None = None,
        max_edges: int | None = None,
        seed: int | None = None,
        num_threads: int | None = None,
        max_concurrent_images: int | None = None,
    ) -> None: ...
    @classmethod
    def three_crowns(cls) -> Params: ...
    @classmethod
    def four_crowns(cls) -> Params: ...
    @classmethod
    def for_large_markers(cls, n_crowns: int = 3) -> Params: ...
    @classmethod
    def for_low_contrast(cls, n_crowns: int = 3) -> Params: ...
    @classmethod
    def low_memory(cls, n_crowns: int = 3) -> Params: ...
    @classmethod
    def localize_only(cls, n_crowns: int = 3) -> Params: ...
    def validate(self) -> None: ...
    def copy(self) -> Params: ...
    def __copy__(self) -> Params: ...
    def __deepcopy__(self, memo: dict[int, Any]) -> Params: ...
    def __getstate__(self) -> str: ...
    def __setstate__(self, state: str) -> None: ...
    @property
    def n_circles(self) -> int: ...
    def to_dict(self) -> dict[str, Any]: ...
    def to_json(self, *, indent: int | None = 2) -> str: ...
    @classmethod
    def from_json(cls, json_str: str) -> Params: ...
    def __eq__(self, other: object) -> bool: ...
    canny_thr_low: float
    canny_thr_high: float
    dist_search: int
    thr_gradient_mag_in_vote: int
    angle_voting: float
    ratio_voting: float
    average_vote_min: float
    thr_median_distance_ellipse: float
    maximum_nb_seeds: int
    maximum_nb_candidates_loop_two: int
    n_crowns: int
    min_points_segment_candidate: int
    min_votes_to_select_candidate: int
    thresh_robust_estimation_of_outer_ellipse: float
    ellipse_growing_elliptic_hull_width: float
    window_size_on_inner_elliptic_segment: int
    number_of_multires_layers: int
    number_of_processed_multires_layers: int
    n_samples_outer_ellipse: int
    num_cuts_in_ident_step: int
    num_samples_outer_edge_points_refinement: int
    cuts_selection_trials: int
    sample_cut_length: int
    imaged_center_n_grid_sample: int
    imaged_center_neighbour_size: float
    min_ident_proba: float
    use_lm_dif: bool
    search_for_another_segment: bool
    do_identification: bool
    max_edges: int
    seed: int
    num_threads: int | None
    max_concurrent_images: int

class MarkerBank:
    def __init__(self, n_crowns: int = 3) -> None: ...
    @classmethod
    def from_file(cls, path: str | os.PathLike[str]) -> MarkerBank: ...
    @classmethod
    def from_text(cls, text: str) -> MarkerBank: ...
    def __len__(self) -> int: ...
    def __copy__(self) -> MarkerBank: ...
    def __deepcopy__(self, memo: dict[int, Any]) -> MarkerBank: ...
    def is_empty(self) -> bool: ...
    def signature(self, index: int) -> list[float] | None: ...
    def identify(self, ratios: Sequence[float]) -> int: ...
    def identify_zero_based(self, ratios: Sequence[float]) -> int: ...

class Detector:
    def __init__(
        self,
        params: Params | None = None,
        bank: MarkerBank | None = None,
    ) -> None: ...
    @property
    def params(self) -> Params: ...
    @property
    def bank(self) -> MarkerBank: ...
    def detect_file(self, path: str | os.PathLike[str]) -> list[Marker]: ...
    def detect_bytes(self, data: bytes) -> list[Marker]: ...
    def detect_array2(self, array: NDArray[np.uint8]) -> list[Marker]: ...
    def detect_array3(
        self,
        array: NDArray[np.uint8],
        color_order: str = "rgb",
    ) -> list[Marker]: ...
    def detect_batch_files(
        self,
        paths: Sequence[str | os.PathLike[str]],
        *,
        skip_errors: bool = False,
    ) -> list[list[Marker]]: ...
    def detect_batch_bytes(
        self,
        buffers: Sequence[bytes],
        *,
        skip_errors: bool = False,
    ) -> list[list[Marker]]: ...
    def detect_batch_arrays(
        self,
        images: Sequence[NDArray[np.uint8]],
        color_order: str = "rgb",
        *,
        skip_errors: bool = False,
    ) -> list[list[Marker]]: ...

class OverlayStyle:
    def __init__(
        self,
        *,
        reliable_color: tuple[int, int, int] = (0, 255, 0),
        unidentified_color: tuple[int, int, int] = (255, 165, 0),
        cross_color: tuple[int, int, int] = (255, 40, 40),
        label_color: tuple[int, int, int] = (255, 230, 0),
        draw_ellipses: bool = True,
        draw_center_cross: bool = True,
        draw_id_label: bool = True,
        ellipse_samples: int = 128,
    ) -> None: ...
    reliable_color: tuple[int, int, int]
    unidentified_color: tuple[int, int, int]
    cross_color: tuple[int, int, int]
    label_color: tuple[int, int, int]
    draw_ellipses: bool
    draw_center_cross: bool
    draw_id_label: bool
    ellipse_samples: int

def draw_overlay_array(
    image: NDArray[np.uint8],
    markers: Sequence[Marker],
    *,
    style: OverlayStyle | None = None,
    color_order: str = "rgb",
) -> NDArray[np.uint8]: ...

def draw_overlay_file(
    path: str | os.PathLike[str],
    markers: Sequence[Marker],
    *,
    style: OverlayStyle | None = None,
    color_order: str = "rgb",
) -> NDArray[np.uint8]: ...

def draw_overlay_bytes(
    data: bytes,
    markers: Sequence[Marker],
    *,
    style: OverlayStyle | None = None,
    color_order: str = "rgb",
) -> NDArray[np.uint8]: ...

def generate(
    marker_id: int,
    *,
    crowns: int = 3,
    size: int = 600,
    margin_ratio: float = 0.15,
    add_cross: bool = False,
) -> NDArray[np.uint8]: ...

def generate_svg(
    marker_id: int,
    *,
    crowns: int = 3,
    outer_radius_mm: float = 50.0,
    margin_mm: float = 15.0,
    show_id_label: bool = True,
    add_cross: bool = False,
) -> str: ...

def generate_pdf_sheet(
    ids: Sequence[int],
    crowns: int = 3,
    paper: str = "a4",
    outer_radius_mm: float = 35.0,
    cell_margin_mm: float = 12.0,
    page_margin_mm: float = 12.0,
    show_id_label: bool = True,
    add_cross: bool = False,
    crop_marks: bool = True,
    show_ruler: bool = True,
) -> bytes: ...
