from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import cctag
import numpy as np
import pytest

FIXTURES = Path(__file__).resolve().parents[3] / "fixtures" / "golden"


def test_detect_batch_files_and_arrays() -> None:
    p1 = FIXTURES / "01.png"
    p2 = FIXTURES / "02.png"
    batch_files = cctag.detect_batch([p1, p2], reliable_only=True, threads=2, max_concurrent=2)
    assert len(batch_files) == 2
    assert sorted(m.id for m in batch_files[0] if m.id is not None) == [0, 15, 16, 19, 20]
    assert sorted(m.id for m in batch_files[1] if m.id is not None) == [6, 11, 16, 17, 22, 25]

    imgs = [
        cctag.generate(marker_id=0, crowns=3, size=256),
        cctag.generate(marker_id=15, crowns=3, size=256),
        cctag.generate(marker_id=31, crowns=3, size=256),
    ]
    bgr_imgs = [np.repeat(im[:, :, None], 3, axis=2) for im in imgs]
    batch_arr = cctag.detect_batch(bgr_imgs, reliable_only=True, color_order="bgr")
    assert [res[0].id for res in batch_arr] == [0, 15, 31]


def test_detector_with_custom_bank() -> None:
    bank = cctag.MarkerBank(3)
    assert len(bank) == 32
    sig0 = bank.signature(0)
    assert sig0 is not None
    assert bank.identify(sig0) == 1
    assert bank.identify_zero_based(sig0) == 0

    custom_text = " ".join(str(v) for v in sig0) + "\n"
    custom_bank = cctag.MarkerBank.from_text(custom_text)
    assert len(custom_bank) == 1

    detector = cctag.Detector(params=cctag.Params.three_crowns(), bank=custom_bank)
    res = detector.detect(cctag.generate(0, crowns=3, size=256), reliable_only=True)
    assert len(res) == 1
    assert res[0].id == 0

    with pytest.raises(cctag.BankError):
        bank.identify([9.0, 9.0, 9.0, 9.0, 9.0])


def test_gil_released_in_python_threads() -> None:
    detector = cctag.Detector(params=cctag.Params(n_crowns=3, num_threads=1))
    imgs = [cctag.generate(marker_id=i % 32, crowns=3, size=256) for i in range(6)]

    with ThreadPoolExecutor(max_workers=4) as pool:
        results = list(pool.map(lambda im: detector.detect(im, reliable_only=True), imgs))

    assert [res[0].id for res in results] == [0, 1, 2, 3, 4, 5]
