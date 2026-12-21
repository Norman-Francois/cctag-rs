from __future__ import annotations

import copy
import pickle

import cctag
import pytest


def test_params_defaults_and_presets() -> None:
    p3 = cctag.Params.three_crowns()
    assert p3.n_crowns == 3
    assert p3.n_circles == 6
    assert p3.num_threads is None

    p4 = cctag.Params.four_crowns()
    assert p4.n_crowns == 4
    assert p4.n_circles == 8

    large = cctag.Params.for_large_markers(3)
    assert large.number_of_multires_layers == 5
    assert large.number_of_processed_multires_layers == 5

    low_c = cctag.Params.for_low_contrast(3)
    assert low_c.canny_thr_low == pytest.approx(0.005)
    assert low_c.canny_thr_high == pytest.approx(0.02)
    assert low_c.thr_gradient_mag_in_vote == 1200

    low_m = cctag.Params.low_memory(4)
    assert low_m.n_crowns == 4
    assert low_m.max_concurrent_images == 1

    loc = cctag.Params.localize_only(3)
    assert loc.do_identification is False


def test_params_all_fields_copy_and_dict() -> None:
    p = cctag.Params(
        n_crowns=3,
        canny_thr_low=0.015,
        canny_thr_high=0.05,
        num_threads=2,
        max_concurrent_images=4,
        seed=42,
    )
    assert p.canny_thr_low == pytest.approx(0.015)
    assert p.num_threads == 2
    assert p.max_concurrent_images == 4
    assert p.seed == 42

    d = p.to_dict()
    assert len(d) == 33
    assert d["seed"] == 42

    c = p.copy()
    assert c == p
    c.seed = 99
    assert p.seed == 42
    assert c != p


def test_params_validation_errors() -> None:
    with pytest.raises(cctag.InvalidParamsError):
        cctag.Params(n_crowns=5)

    with pytest.raises(cctag.InvalidParamsError):
        cctag.Params(num_threads=0)

    with pytest.raises(cctag.InvalidParamsError):
        cctag.Params(max_concurrent_images=0)

    with pytest.raises(cctag.InvalidParamsError):
        cctag.Params(imaged_center_n_grid_sample=4)

    with pytest.raises(cctag.InvalidParamsError):
        cctag.Params(canny_thr_low=0.05, canny_thr_high=0.01)

    p = cctag.Params()
    p.n_crowns = 2
    with pytest.raises(cctag.InvalidParamsError):
        p.validate()


def test_params_json_roundtrip_and_errors() -> None:
    p = cctag.Params(
        n_crowns=4,
        canny_thr_low=0.012,
        canny_thr_high=0.04,
        num_threads=2,
        max_concurrent_images=3,
        seed=7,
    )
    payload = p.to_json()
    restored = cctag.Params.from_json(payload)
    assert restored == p

    compact = p.to_json(indent=None)
    assert "\n" not in compact
    assert cctag.Params.from_json(compact) == p

    partial = cctag.Params.from_json('{"n_crowns": 4, "num_threads": null}')
    assert partial.n_crowns == 4
    assert partial.num_threads is None

    with pytest.raises(cctag.InvalidParamsError):
        cctag.Params.from_json("{not valid json")

    with pytest.raises(cctag.InvalidParamsError):
        cctag.Params.from_json("[1, 2, 3]")

    with pytest.raises(cctag.InvalidParamsError):
        cctag.Params.from_json('{"n_crowns": 9}')

    with pytest.raises(cctag.InvalidParamsError):
        cctag.Params.from_json('{"unknown_key": 1}')

    p_repr = repr(cctag.Params(num_threads=2))
    assert "num_threads=2" in p_repr
    assert "Some(" not in p_repr
    assert "num_threads=None" in repr(cctag.Params())

    d_repr = repr(cctag.Detector(cctag.Params(num_threads=2)))
    assert "num_threads=2" in d_repr
    assert "Some(" not in d_repr


def test_params_and_bank_copy_and_pickle() -> None:
    p = cctag.Params(
        n_crowns=4,
        canny_thr_low=0.012,
        canny_thr_high=0.04,
        num_threads=2,
        max_concurrent_images=3,
        seed=7,
    )

    p_shallow = copy.copy(p)
    p_deep = copy.deepcopy(p)
    p_pickled = pickle.loads(pickle.dumps(p))

    assert p_shallow == p
    assert p_deep == p
    assert p_pickled == p

    # Mutating copies must not affect the original.
    p_shallow.seed = 100
    p_deep.seed = 200
    p_pickled.seed = 300
    assert p.seed == 7

    bank = cctag.MarkerBank(3)
    bank_shallow = copy.copy(bank)
    bank_deep = copy.deepcopy(bank)
    assert len(bank_shallow) == len(bank) == 32
    assert len(bank_deep) == len(bank) == 32
    assert bank_shallow.signature(0) == bank.signature(0)
    assert bank_deep.signature(0) == bank.signature(0)
