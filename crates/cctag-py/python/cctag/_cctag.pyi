"""Type stubs and canonical API docstrings for the native ``cctag._cctag`` PyO3 extension."""

from __future__ import annotations

import os
from collections.abc import Sequence
from typing import Any

import numpy as np
from numpy.typing import NDArray

__version__: str
"""Package version string (matches ``cctag-core`` and ``Cargo.toml``)."""

class CctagError(Exception):
    """Base exception raised for domain errors in ``cctag-rs``."""

class InvalidParamsError(CctagError):
    """Raised when detection parameters, paper sizes, or generator options are invalid."""

class InvalidImageError(CctagError):
    """Raised for empty, corrupted, unsupported, or wrongly typed/shaped images."""

class BankError(CctagError):
    """Raised when loading a marker bank fails, a bank is empty, or an ID is out of range."""

class Status:
    """Classification status of a detected CCTag candidate.

    Supports integer conversion (``int(status)``) and equality comparisons with
    both ``Status`` values and ``int`` codes.
    """

    Reliable: Status
    """Reliably identified marker (code ``0``). The only valid status in production."""
    Unidentified: Status
    """Geometrically localized marker whose photometric identification failed (code ``1``)."""
    NoSelectedCuts: Status
    """No radial cuts could be selected during identification (code ``2``)."""
    Rejected: Status
    """Candidate rejected by geometric validation checks (code ``3``)."""

    def __int__(self) -> int:
        """Return the numeric status code (``0``–``3``)."""
        ...

    def __eq__(self, other: object) -> bool:
        """Compare equality against another ``Status`` or integer code."""
        ...

    def __ne__(self, other: object) -> bool:
        """Compare inequality against another ``Status`` or integer code."""
        ...

class Ellipse:
    """Immutable geometric ellipse with canonical invariants.

    All instances guarantee ``a >= b > 0`` (semi-major / semi-minor axes in pixels)
    and ``angle`` in ``(-pi/2, pi/2]`` radians.
    """

    @property
    def center(self) -> tuple[float, float]:
        """Ellipse center ``(x, y)`` in pixel coordinates (top-left pixel center = ``(0, 0)``)."""
        ...

    @property
    def x(self) -> float:
        """Horizontal center coordinate ``x`` in pixels."""
        ...

    @property
    def y(self) -> float:
        """Vertical center coordinate ``y`` in pixels."""
        ...

    @property
    def a(self) -> float:
        """Semi-major axis length in pixels (``a >= b > 0``)."""
        ...

    @property
    def b(self) -> float:
        """Semi-minor axis length in pixels (``0 < b <= a``)."""
        ...

    @property
    def angle(self) -> float:
        """Orientation of the semi-major axis in radians within ``(-pi/2, pi/2]``."""
        ...

    @property
    def area(self) -> float:
        """Enclosed ellipse area ``pi * a * b`` in square pixels."""
        ...

    @property
    def eccentricity(self) -> float:
        """Eccentricity ``sqrt(1 - (b / a)^2)`` in ``[0, 1)``."""
        ...

    @property
    def bbox(self) -> tuple[float, float, float, float]:
        """Axis-aligned bounding box ``(xmin, ymin, xmax, ymax)`` in pixels."""
        ...

    def sample_points(self, n: int = 64) -> NDArray[np.float32]:
        """Sample points uniformly in angular parameter along the ellipse contour.

        Parameters
        ----------
        n : int, default 64
            Number of contour points to sample.

        Returns
        -------
        numpy.ndarray
            Array of shape ``(N, 2)`` and dtype ``float32`` containing ``(x, y)`` pixels.
        """
        ...

    def contains(self, x: float, y: float) -> bool:
        """Return ``True`` if pixel ``(x, y)`` lies inside or on the ellipse boundary.

        Parameters
        ----------
        x : float
            Horizontal coordinate in pixels.
        y : float
            Vertical coordinate in pixels.

        Returns
        -------
        bool
            ``True`` when ``(x, y)`` is inside or on the contour.
        """
        ...

    def conic(self) -> NDArray[np.float32]:
        """Return the symmetric 3x3 conic matrix ``C`` satisfying ``x^T C x = 0``.

        Returns
        -------
        numpy.ndarray
            Array of shape ``(3, 3)`` and dtype ``float32``.
        """
        ...

    def to_dict(self) -> dict[str, float]:
        """Serialize ellipse geometry to a plain Python dictionary.

        Returns
        -------
        dict[str, float]
            Dictionary with keys ``x``, ``y``, ``a``, ``b``, ``angle``, ``area``,
            and ``eccentricity``.
        """
        ...

    def __eq__(self, other: object) -> bool:
        """Return ``True`` when two ellipses have identical parameters."""
        ...

class Marker:
    """Immutable representation of a detected CCTag marker candidate."""

    @property
    def id(self) -> int | None:
        """0-based marker bank ID (``0..=31`` for 3 crowns, ``0..=127`` for 4 crowns).

        Returns ``None`` when identification did not succeed or was disabled.
        """
        ...

    @property
    def center(self) -> tuple[float, float]:
        """Refined sub-pixel center ``(x, y)`` in OpenCV pixel coordinates."""
        ...

    @property
    def x(self) -> float:
        """Horizontal sub-pixel center coordinate ``x`` in pixels."""
        ...

    @property
    def y(self) -> float:
        """Vertical sub-pixel center coordinate ``y`` in pixels."""
        ...

    @property
    def ellipses(self) -> list[Ellipse]:
        """Concentric crown ellipses ordered from innermost to outermost (``2 * n_crowns``)."""
        ...

    @property
    def outer_ellipse(self) -> Ellipse | None:
        """Outermost ellipse (maps to the unit circle in the marker plane), if present."""
        ...

    @property
    def inner_ellipse(self) -> Ellipse | None:
        """Innermost detected or reprojected ellipse, if present."""
        ...

    @property
    def homography(self) -> NDArray[np.float32]:
        """Image-to-marker-plane homography matrix.

        Row-major C-contiguous ``float32`` array of shape ``(3, 3)`` mapping
        pixel coordinates ``(x, y)`` into the normalized marker plane where the
        outer ellipse is the unit circle centered at ``(0, 0)``.
        """
        ...

    @property
    def pyramid_level(self) -> int:
        """Index of the pyramid layer where the marker was initially detected (``0`` = full res)."""
        ...

    @property
    def scale(self) -> float:
        """Scale factor ``2 ** pyramid_level`` between the detection layer and full resolution."""
        ...

    @property
    def quality(self) -> float:
        """Detection quality score (higher is better).

        Equals ``1.0 / residual`` (with ``residual >= 1e-6``) when identification
        runs, or ``scale * sum(normGradient)`` in localization-only mode.
        """
        ...

    @property
    def status(self) -> Status:
        """Final classification :class:`Status` of this candidate."""
        ...

    @property
    def is_reliable(self) -> bool:
        """``True`` if and only if ``self.status == Status.Reliable``."""
        ...

    @property
    def bbox(self) -> tuple[float, float, float, float] | None:
        """Axis-aligned bounding box ``(xmin, ymin, xmax, ymax)`` of the outer ellipse."""
        ...

    def quad_corners(self) -> NDArray[np.float32] | None:
        """Project the four corners of the circumscribed square ``[-1, 1]^2`` into image pixels.

        Returns
        -------
        numpy.ndarray | None
            Array of shape ``(4, 2)`` and dtype ``float32``, or ``None`` if the
            homography is singular or degenerate.
        """
        ...

    def image_to_plane(self, x: float, y: float) -> tuple[float, float] | None:
        """Project a single pixel ``(x, y)`` into the normalized marker plane.

        Parameters
        ----------
        x : float
            Horizontal coordinate in image pixels.
        y : float
            Vertical coordinate in image pixels.

        Returns
        -------
        tuple[float, float] | None
            Normalized plane coordinates ``(X, Y)``, or ``None`` if projection
            is degenerate.
        """
        ...

    def image_to_plane_many(self, points: NDArray[np.float32]) -> NDArray[np.float32]:
        """Project a batch of ``(N, 2)`` image pixels into the normalized marker plane.

        Parameters
        ----------
        points : numpy.ndarray
            ``float32`` array of shape ``(N, 2)``.

        Returns
        -------
        numpy.ndarray
            ``float32`` array of shape ``(N, 2)``. Degenerate points contain ``NaN``.

        Raises
        ------
        InvalidImageError
            If ``points`` does not have shape ``(N, 2)``.
        """
        ...

    def plane_to_image(self, x: float, y: float) -> tuple[float, float] | None:
        """Project a single point ``(x, y)`` from the marker plane back to image pixels.

        Parameters
        ----------
        x : float
            Horizontal coordinate in the normalized marker plane.
        y : float
            Vertical coordinate in the normalized marker plane.

        Returns
        -------
        tuple[float, float] | None
            Image pixel coordinates ``(u, v)``, or ``None`` if the inverse
            homography is singular or degenerate.
        """
        ...

    def plane_to_image_many(self, points: NDArray[np.float32]) -> NDArray[np.float32]:
        """Project a batch of ``(N, 2)`` marker-plane points back to image pixels.

        Parameters
        ----------
        points : numpy.ndarray
            ``float32`` array of shape ``(N, 2)``.

        Returns
        -------
        numpy.ndarray
            ``float32`` array of shape ``(N, 2)``. Degenerate points contain ``NaN``.

        Raises
        ------
        InvalidImageError
            If ``points`` does not have shape ``(N, 2)``.
        """
        ...

    def to_dict(self) -> dict[str, Any]:
        """Serialize marker fields to a Python dictionary.

        Returns
        -------
        dict[str, Any]
            Keys include ``id``, ``x``, ``y``, ``quality``, ``status``,
            ``is_reliable``, ``pyramid_level``, ``scale``, ``homography``
            (``(3, 3)`` ``float32`` ndarray), and — when an outer ellipse is
            present — ``outer_a``, ``outer_b``, and ``outer_angle``.
        """
        ...

    def __eq__(self, other: object) -> bool:
        """Return ``True`` when two markers are strictly equal."""
        ...

class Params:
    """Explicit detection pipeline configuration (33 fields + presets).

    All attributes mirror ``cctag_core::Params`` and ``alicevision/CCTag``'s
    ``Parameters`` struct, with no mutable global state. Supports ``copy.copy``,
    ``copy.deepcopy``, ``pickle``, and JSON round-trips compatible with the CLI.

    Notes
    -----
    Mutating attributes after construction does not revalidate immediately.
    Call :meth:`validate` or pass the instance to :class:`Detector` / :func:`detect`
    to verify invariants.

    Unlike the CLI flag ``-j 0``, passing ``num_threads=0`` raises
    :class:`InvalidParamsError`; use ``num_threads=None`` for automatic threading.

    Raises
    ------
    InvalidParamsError
        If any supplied keyword argument violates validation constraints.
    """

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
    ) -> None:
        """Create a validated ``Params`` instance starting from upstream defaults.

        Only keyword arguments set to non-``None`` values override defaults.
        See the Parameters Reference page for full descriptions and constraints
        for all 33 fields.
        """
        ...

    @classmethod
    def three_crowns(cls) -> Params:
        """Return default parameters for 3-crown markers (32 IDs, ``0..=31``)."""
        ...

    @classmethod
    def four_crowns(cls) -> Params:
        """Return default parameters for 4-crown markers (128 IDs, ``0..=127``)."""
        ...

    @classmethod
    def for_large_markers(cls, n_crowns: int = 3) -> Params:
        """Preset for very large close-up markers (5 pyramid layers).

        Parameters
        ----------
        n_crowns : int, default 3
            Marker family (``3`` or ``4``).

        Raises
        ------
        InvalidParamsError
            If ``n_crowns`` is not ``3`` or ``4``.
        """
        ...

    @classmethod
    def for_low_contrast(cls, n_crowns: int = 3) -> Params:
        """Preset for dim or low-contrast scenes (lowered Canny and vote thresholds).

        Sets ``canny_thr_low=0.005``, ``canny_thr_high=0.02``, and
        ``thr_gradient_mag_in_vote=1200``.

        Parameters
        ----------
        n_crowns : int, default 3
            Marker family (``3`` or ``4``).

        Raises
        ------
        InvalidParamsError
            If ``n_crowns`` is not ``3`` or ``4``.
        """
        ...

    @classmethod
    def low_memory(cls, n_crowns: int = 3) -> Params:
        """Preset minimizing peak RAM on batch jobs (``max_concurrent_images=1``).

        Parameters
        ----------
        n_crowns : int, default 3
            Marker family (``3`` or ``4``).

        Raises
        ------
        InvalidParamsError
            If ``n_crowns`` is not ``3`` or ``4``.
        """
        ...

    @classmethod
    def localize_only(cls, n_crowns: int = 3) -> Params:
        """Geometric localization preset with Orazio identification disabled.

        Parameters
        ----------
        n_crowns : int, default 3
            Marker family (``3`` or ``4``).

        Raises
        ------
        InvalidParamsError
            If ``n_crowns`` is not ``3`` or ``4``.
        """
        ...

    def validate(self) -> None:
        """Validate parameter ranges and cross-field invariants.

        Raises
        ------
        InvalidParamsError
            If any invariant fails (for example ``n_crowns`` not in ``{3, 4}``,
            ``num_threads == 0``, ``max_concurrent_images < 1``, invalid Canny
            thresholds, even/small ``imaged_center_n_grid_sample``, or processed
            layers exceeding built layers).
        """
        ...

    def copy(self) -> Params:
        """Return an independent copy of this ``Params`` object."""
        ...

    def __copy__(self) -> Params:
        """Return a shallow copy (identical to :meth:`copy`)."""
        ...

    def __deepcopy__(self, memo: dict[int, Any]) -> Params:
        """Return a deep copy (identical to :meth:`copy`)."""
        ...

    def __getstate__(self) -> str:
        """Serialize parameters to JSON for ``pickle`` support."""
        ...

    def __setstate__(self, state: str) -> None:
        """Restore and validate parameters from JSON during unpickling."""
        ...

    @property
    def n_circles(self) -> int:
        """Total number of concentric boundary ellipses (``2 * n_crowns``)."""
        ...

    def to_dict(self) -> dict[str, Any]:
        """Return a dictionary mapping all 33 parameter names to their values."""
        ...

    def to_json(self, *, indent: int | None = 2) -> str:
        """Serialize this configuration to a JSON string compatible with ``cctag`` CLI.

        Parameters
        ----------
        indent : int | None, default 2
            Indentation passed to ``json.dumps`` (``None`` for compact output).

        Returns
        -------
        str
            JSON object string containing all 33 fields.
        """
        ...

    @classmethod
    def from_json(cls, json_str: str) -> Params:
        """Deserialize and validate a ``Params`` instance from a JSON object string.

        Missing keys fall back to default values (partial configs supported).

        Parameters
        ----------
        json_str : str
            JSON object mapping parameter names to values.

        Returns
        -------
        Params
            Validated parameter configuration.

        Raises
        ------
        InvalidParamsError
            If the JSON is malformed, not an object, contains unknown keys, or
            fails validation.
        """
        ...

    def __eq__(self, other: object) -> bool:
        """Return ``True`` when all 33 parameter values are equal."""
        ...

    canny_thr_low: float
    """Low normalized Canny threshold (default ``0.01``; finite, ``>= 0``, ``< high``)."""
    canny_thr_high: float
    """High normalized Canny hysteresis threshold (default ``0.04``; finite, ``> low``)."""
    dist_search: int
    """Maximum search distance along a field line in pixels (default ``30``)."""
    thr_gradient_mag_in_vote: int
    """Minimum squared gradient magnitude during S3 voting (default ``2500``)."""
    angle_voting: float
    """Maximum angle cosine threshold between consecutive gradients (default ``0.0``)."""
    ratio_voting: float
    """Maximum distance ratio between consecutive crown edge points (default ``4.0``)."""
    average_vote_min: float
    """Minimum average vote threshold (default ``0.0``)."""
    thr_median_distance_ellipse: float
    """Maximum median contour distance to accept a fitted ellipse (default ``3.0``)."""
    maximum_nb_seeds: int
    """Seed budget cap; floor of ``max(height // 2, maximum_nb_seeds)`` (default ``500``)."""
    maximum_nb_candidates_loop_two: int
    """Maximum candidates retained after the first linking loop (default ``40``)."""
    n_crowns: int
    """Number of concentric marker crowns: ``3`` (IDs ``0..=31``) or ``4`` (IDs ``0..=127``)."""
    min_points_segment_candidate: int
    """Minimum edge points required to retain a segment candidate (default ``10``)."""
    min_votes_to_select_candidate: int
    """Minimum S3 votes for an edge point to become a seed (default ``3``)."""
    thresh_robust_estimation_of_outer_ellipse: float
    """LMeDs outlier rejection threshold for the outer ellipse (default ``30.0``)."""
    ellipse_growing_elliptic_hull_width: float
    """Elliptic hull half-width during ellipse growing (default ``2.3``)."""
    window_size_on_inner_elliptic_segment: int
    """Sliding convexity window size on inner elliptic segments (default ``20``)."""
    number_of_multires_layers: int
    """Number of multi-resolution pyramid layers built (default ``4``; ``>= 1``)."""
    number_of_processed_multires_layers: int
    """Number of pyramid layers processed (default ``4``; ``1 <= processed <= built``)."""
    n_samples_outer_ellipse: int
    """Maximum points sampled along the outer ellipse in S7 (default ``150``)."""
    num_cuts_in_ident_step: int
    """Number of radial cuts selected for identification (default ``22``)."""
    num_samples_outer_edge_points_refinement: int
    """Samples used for sub-pixel outer-edge refinement (default ``20``; ``>= 2``)."""
    cuts_selection_trials: int
    """Compatibility-only field retained for upstream parity (default ``500``; unused)."""
    sample_cut_length: int
    """Length of each rectified radial cut in samples (default ``100``; ``>= 2``)."""
    imaged_center_n_grid_sample: int
    """Side length of the center-refinement search grid (default ``5``; odd and ``>= 5``)."""
    imaged_center_neighbour_size: float
    """Relative size of center search grid vs. major axis (default ``0.20``; finite, ``> 0``)."""
    min_ident_proba: float
    """Minimum Orazio probability required for ``Status.Reliable`` (default ``1e-6``)."""
    use_lm_dif: bool
    """Compatibility-only field retained for upstream parity (default ``True``; unused)."""
    search_for_another_segment: bool
    """Search for a complementary second arc at intermediate quality (default ``True``)."""
    do_identification: bool
    """Run Orazio identification in S7; set ``False`` for localization only (default ``True``)."""
    max_edges: int
    """Compatibility-only field retained for upstream parity (default ``20000``; unused)."""
    seed: int
    """Local ``Pcg32`` PRNG seed ensuring bit-for-bit determinism (default ``271828``)."""
    num_threads: int | None
    """CPU threads: ``None`` (auto), ``1`` (sequential), or ``>= 2`` (fixed; ``0`` invalid)."""
    max_concurrent_images: int
    """Maximum images decoded/processed concurrently in batch mode (default ``2``; ``>= 1``)."""

class MarkerBank:
    """Signature database mapping concentric radius ratios to marker IDs."""

    def __init__(self, n_crowns: int = 3) -> None:
        """Load the built-in signature bank for ``n_crowns`` (``3`` or ``4``).

        Parameters
        ----------
        n_crowns : int, default 3
            ``3`` loads 32 signatures; ``4`` loads 128 signatures.

        Raises
        ------
        BankError
            If ``n_crowns`` is not ``3`` or ``4``.
        """
        ...

    @classmethod
    def from_file(cls, path: str | os.PathLike[str]) -> MarkerBank:
        """Load a custom marker bank from a whitespace-separated text file.

        Each non-empty line must contain ``2N - 1`` strictly decreasing
        floating-point ratios ``r_outer / r_i`` ordered inside to outside.

        Parameters
        ----------
        path : str | os.PathLike[str]
            Path to the custom bank file.

        Returns
        -------
        MarkerBank
            Loaded custom marker bank.

        Raises
        ------
        OSError
            If ``path`` cannot be opened or read.
        BankError
            If the file is empty or contains malformed signatures.
        """
        ...

    @classmethod
    def from_text(cls, text: str) -> MarkerBank:
        """Parse a custom marker bank from an in-memory text string.

        Parameters
        ----------
        text : str
            One signature per line (``2N - 1`` whitespace-separated floats).

        Returns
        -------
        MarkerBank
            Parsed marker bank.

        Raises
        ------
        BankError
            If ``text`` is empty or contains malformed signatures.
        """
        ...

    def __len__(self) -> int:
        """Return the number of marker signatures in this bank."""
        ...

    def __copy__(self) -> MarkerBank:
        """Return an independent copy of this bank."""
        ...

    def __deepcopy__(self, memo: dict[int, Any]) -> MarkerBank:
        """Return an independent deep copy of this bank."""
        ...

    def is_empty(self) -> bool:
        """Return ``True`` if this bank contains zero signatures."""
        ...

    def signature(self, index: int) -> list[float] | None:
        """Return the ratio signature at 0-based ``index``, or ``None`` if out of range.

        Parameters
        ----------
        index : int
            0-based index into the bank.

        Returns
        -------
        list[float] | None
            Radius ratios ``r_outer / r_i``, or ``None`` if ``index >= len(self)``.
        """
        ...

    def identify(self, ratios: Sequence[float]) -> int:
        """Match a radius-ratio vector and return a **1-based** marker ID.

        Preserves upstream ``alicevision/CCTag`` ``CCTagMarkersBank::identify()``
        semantics (``1..=32`` for 3 crowns, ``1..=128`` for 4 crowns). Prefer
        :meth:`identify_zero_based` to match :attr:`Marker.id`.

        Parameters
        ----------
        ratios : Sequence[float]
            Observed radius ratios ``r_outer / r_i``.

        Returns
        -------
        int
            1-based marker ID.

        Raises
        ------
        BankError
            If the ratio vector does not match any signature within tolerance.
        """
        ...

    def identify_zero_based(self, ratios: Sequence[float]) -> int:
        """Match a radius-ratio vector and return a **0-based** marker ID.

        Matches :attr:`Marker.id`, CLI outputs, and printable target filenames
        (``0..=31`` for 3 crowns, ``0..=127`` for 4 crowns).

        Parameters
        ----------
        ratios : Sequence[float]
            Observed radius ratios ``r_outer / r_i``.

        Returns
        -------
        int
            0-based marker ID.

        Raises
        ------
        BankError
            If the ratio vector does not match any signature within tolerance.
        """
        ...

class Detector:
    """Low-level native detector exposed by ``cctag._cctag``.

    End users should normally use the higher-level :class:`cctag.Detector`
    wrapper, which accepts any ``ImageSource`` and returns :class:`DetectionResult`.
    """

    def __init__(
        self,
        params: Params | None = None,
        bank: MarkerBank | None = None,
    ) -> None:
        """Create a validated native detector."""
        ...

    @property
    def params(self) -> Params:
        """Copy of the validated parameters."""
        ...

    @property
    def bank(self) -> MarkerBank:
        """Copy of the active marker bank."""
        ...

    def detect_file(self, path: str | os.PathLike[str]) -> list[Marker]:
        """Load an image file from disk and detect markers (GIL released)."""
        ...

    def detect_bytes(self, data: bytes) -> list[Marker]:
        """Decode encoded image bytes in memory and detect markers (GIL released)."""
        ...

    def detect_array2(self, array: NDArray[np.uint8]) -> list[Marker]:
        """Detect markers from a 2-D grayscale ``uint8`` NumPy array (GIL released)."""
        ...

    def detect_array3(
        self,
        array: NDArray[np.uint8],
        color_order: str = "rgb",
    ) -> list[Marker]:
        """Detect markers from a 3-D ``uint8`` array with 1, 3, or 4 channels (GIL released)."""
        ...

    def detect_batch_files(
        self,
        paths: Sequence[str | os.PathLike[str]],
        *,
        skip_errors: bool = False,
    ) -> list[list[Marker]]:
        """Detect markers across a batch of image paths in parallel chunks (GIL released)."""
        ...

    def detect_batch_bytes(
        self,
        buffers: Sequence[bytes],
        *,
        skip_errors: bool = False,
    ) -> list[list[Marker]]:
        """Detect markers across a batch of encoded byte buffers in parallel chunks."""
        ...

    def detect_batch_arrays(
        self,
        images: Sequence[NDArray[np.uint8]],
        color_order: str = "rgb",
        *,
        skip_errors: bool = False,
    ) -> list[list[Marker]]:
        """Detect markers across a batch of NumPy arrays in parallel chunks (GIL released)."""
        ...

class OverlayStyle:
    """Visual styling options for :func:`draw_overlay` and :meth:`DetectionResult.draw`.

    Colors are 3-tuples ``(c0, c1, c2)`` in the same channel order passed via
    ``color_order`` (RGB by default, or BGR when ``color_order="bgr"``).
    """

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
    ) -> None:
        """Create an overlay style configuration."""
        ...

    reliable_color: tuple[int, int, int]
    """Color for ``Status.Reliable`` ellipses (default ``(0, 255, 0)``)."""
    unidentified_color: tuple[int, int, int]
    """Color for non-reliable candidate ellipses (default ``(255, 165, 0)``)."""
    cross_color: tuple[int, int, int]
    """Color for the sub-pixel center crosshair (default ``(255, 40, 40)``)."""
    label_color: tuple[int, int, int]
    """Color for the ``#id`` text label (default ``(255, 230, 0)``)."""
    draw_ellipses: bool
    """Draw concentric marker ellipses (default ``True``)."""
    draw_center_cross: bool
    """Draw a cross at each refined marker center (default ``True``)."""
    draw_id_label: bool
    """Draw the 0-based marker ID label (default ``True``)."""
    ellipse_samples: int
    """Number of segments used to draw each ellipse contour (default ``128``)."""

def draw_overlay_array(
    image: NDArray[np.uint8],
    markers: Sequence[Marker],
    *,
    style: OverlayStyle | None = None,
    color_order: str = "rgb",
) -> NDArray[np.uint8]:
    """Low-level overlay renderer operating on a ``uint8`` NumPy array."""
    ...

def draw_overlay_file(
    path: str | os.PathLike[str],
    markers: Sequence[Marker],
    *,
    style: OverlayStyle | None = None,
    color_order: str = "rgb",
) -> NDArray[np.uint8]:
    """Low-level overlay renderer loading an image file from disk."""
    ...

def draw_overlay_bytes(
    data: bytes,
    markers: Sequence[Marker],
    *,
    style: OverlayStyle | None = None,
    color_order: str = "rgb",
) -> NDArray[np.uint8]:
    """Low-level overlay renderer decoding encoded image bytes in memory."""
    ...

def generate(
    marker_id: int,
    *,
    crowns: int = 3,
    size: int = 600,
    margin_ratio: float = 0.15,
    add_cross: bool = False,
) -> NDArray[np.uint8]:
    """Render an 8x8 supersampled grayscale CCTag target as a NumPy array (GIL released).

    Parameters
    ----------
    marker_id : int
        0-based marker ID (``0..=31`` for 3 crowns, ``0..=127`` for 4 crowns).
    crowns : int, default 3
        Marker family (``3`` or ``4``).
    size : int, default 600
        Square output image width and height in pixels (``>= 16``).
    margin_ratio : float, default 0.15
        White quiet-zone margin fraction per side in ``[0.0, 0.45)``.
        Values in ``0.12..0.20`` are recommended for clean detection.
    add_cross : bool, default False
        If ``True``, draw a subtle light-gray centering cross inside the white
        inner disk (matches upstream ``alicevision/CCTag --addCross``).

    Returns
    -------
    numpy.ndarray
        2-D ``uint8`` grayscale array of shape ``(size, size)``.

    Raises
    ------
    InvalidParamsError
        If ``size < 16`` or ``margin_ratio`` is outside ``[0.0, 0.45)``.
    BankError
        If ``crowns`` is not ``3`` or ``4``, or ``marker_id`` is out of range.
    """
    ...

def generate_svg(
    marker_id: int,
    *,
    crowns: int = 3,
    outer_radius_mm: float = 50.0,
    margin_mm: float = 15.0,
    show_id_label: bool = True,
    add_cross: bool = False,
) -> str:
    """Generate a standalone vector SVG CCTag target sized in millimeters.

    Parameters
    ----------
    marker_id : int
        0-based marker ID (``0..=31`` for 3 crowns, ``0..=127`` for 4 crowns).
    crowns : int, default 3
        Marker family (``3`` or ``4``).
    outer_radius_mm : float, default 50.0
        Radius of the outermost black ring in millimeters (finite, ``> 0``).
    margin_mm : float, default 15.0
        White quiet-zone margin around the outer ring in millimeters
        (finite, ``>= 0``; ``>= 0.25 * outer_radius_mm`` recommended).
    show_id_label : bool, default True
        Print a subtle ``#id`` label in the bottom margin when ``margin_mm >= 3.0``.
    add_cross : bool, default False
        Draw a light-gray centering cross inside the inner white disk.

    Returns
    -------
    str
        UTF-8 SVG XML document string ready to save as ``.svg`` and print.

    Raises
    ------
    InvalidParamsError
        If ``outer_radius_mm`` or ``margin_mm`` is non-finite or out of range.
    BankError
        If ``crowns`` is not ``3`` or ``4``, or ``marker_id`` is out of range.
    """
    ...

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
) -> bytes:
    """Generate a multi-page printable vector PDF 1.4 marker sheet as raw bytes.

    Print at **100% / Actual Size** (disable "Fit to page") and verify the
    50 mm scale bar on every page with a physical ruler.

    Parameters
    ----------
    ids : Sequence[int]
        0-based marker IDs to place on the sheet (must be non-empty).
    crowns : int, default 3
        Marker family (``3`` or ``4``).
    paper : str, default "a4"
        Paper format: ``"a4"``, ``"letter"``, or ``"a3"`` (case-insensitive).
    outer_radius_mm : float, default 35.0
        Outer radius of the outermost black ring in millimeters.
    cell_margin_mm : float, default 12.0
        White quiet-zone margin around each marker inside its cell (mm).
    page_margin_mm : float, default 12.0
        Outer page margin (mm).
    show_id_label : bool, default True
        Print ``CCTag{n} #{id}`` below each marker.
    add_cross : bool, default False
        Draw a light-gray centering cross inside each marker's inner white disk.
    crop_marks : bool, default True
        Draw corner crop marks around each marker cell.
    show_ruler : bool, default True
        Print a labeled 50 mm verification scale bar on every page.

    Returns
    -------
    bytes
        Pure vector PDF 1.4 file contents ready to write to ``.pdf`` or stream over HTTP.

    Raises
    ------
    InvalidParamsError
        If ``paper`` is unsupported, dimensions/margins do not fit the page, or
        ``ids`` is empty.
    BankError
        If ``crowns`` is not ``3`` or ``4``, or any ID in ``ids`` is out of range.
    """
    ...
