#!/usr/bin/env python3
"""Compare étape par étape (S1..S7) l'oracle C++ et CCTag_Rust."""

import argparse
import json
import math
import os
import struct
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image


def read_s1(path: Path) -> np.ndarray:
    data = path.read_bytes()
    w, h = struct.unpack_from("<II", data, 0)
    return np.frombuffer(data, dtype=np.uint8, offset=8).reshape((h, w))


def read_s2(path: Path):
    data = path.read_bytes()
    w, h = struct.unpack_from("<II", data, 0)
    n = w * h
    dx = np.frombuffer(data, dtype=np.int16, count=n, offset=8)
    dy = np.frombuffer(data, dtype=np.int16, count=n, offset=8 + 2 * n)
    edges = np.frombuffer(data, dtype=np.uint8, count=n, offset=8 + 4 * n)
    return w, h, dx, dy, edges


def read_s3(path: Path):
    data = path.read_bytes()
    n_pts, n_seeds = struct.unpack_from("<II", data, 0)
    dt = np.dtype([("before", "<i4"), ("after", "<i4"), ("votes", "<u4"), ("flow_length", "<f4")])
    pts = np.frombuffer(data, dtype=dt, count=n_pts, offset=8)
    seeds = np.frombuffer(data, dtype="<u4", count=n_seeds, offset=8 + n_pts * 16)
    return pts, seeds


def compare_image(image_path: Path, n_crowns: int, layers: int, oracle_bin: Path, rust_bin: Path, work_dir: Path):
    name = image_path.stem
    raw = work_dir / f"{name}.gray"
    im = Image.open(image_path).convert("L")
    w, h = im.size
    with open(raw, "wb") as f:
        f.write(struct.pack("<II", w, h))
        f.write(im.tobytes())

    cpp_dir = work_dir / f"cpp_{name}"
    rs_dir = work_dir / f"rs_{name}"
    subprocess.run([str(oracle_bin), str(raw), str(n_crowns), str(cpp_dir), str(layers)], check=True)
    subprocess.run([str(rust_bin), str(raw), str(n_crowns), str(rs_dir), str(layers)], check=True)

    print(f"================ {image_path} ({w}x{h}, n={n_crowns}, L={layers}) ================")
    all_ok = True
    for lvl in range(layers):
        c1 = read_s1(cpp_dir / f"s1_level_{lvl}.bin")
        r1 = read_s1(rs_dir / f"s1_level_{lvl}.bin")
        s1_match = float(np.mean(c1 == r1)) if c1.shape == r1.shape else 0.0

        cw, ch, cdx, cdy, ce = read_s2(cpp_dir / f"s2_level_{lvl}.bin")
        rw, rh, rdx, rdy, re = read_s2(rs_dir / f"s2_level_{lvl}.bin")
        dx_match = float(np.mean(cdx == rdx)) if cw == rw and ch == rh else 0.0
        dy_match = float(np.mean(cdy == rdy)) if cw == rw and ch == rh else 0.0
        edge_match = float(np.mean(ce == re)) if cw == rw and ch == rh else 0.0
        c_cnt = int(np.sum(ce == 255))
        r_cnt = int(np.sum(re == 255))

        c_pts, c_seeds = read_s3(cpp_dir / f"s3_level_{lvl}.bin")
        r_pts, r_seeds = read_s3(rs_dir / f"s3_level_{lvl}.bin")
        if len(c_pts) == len(r_pts) and len(c_pts) > 0:
            b_match = float(np.mean(c_pts["before"] == r_pts["before"]))
            a_match = float(np.mean(c_pts["after"] == r_pts["after"]))
            v_match = float(np.mean(c_pts["votes"] == r_pts["votes"]))
            seed_jac = len(set(c_seeds.tolist()) & set(r_seeds.tolist())) / max(1, len(set(c_seeds.tolist()) | set(r_seeds.tolist())))
            s3_str = f"before={b_match:.4f} after={a_match:.4f} votes={v_match:.4f} seeds(cpp={len(c_seeds)},rs={len(r_seeds)},jac={seed_jac:.4f})"
        else:
            b_match = a_match = v_match = seed_jac = 0.0
            s3_str = f"pts_mismatch(cpp={len(c_pts)},rs={len(r_pts)}) seeds(cpp={len(c_seeds)},rs={len(r_seeds)})"

        c4 = json.loads((cpp_dir / f"s4_level_{lvl}.json").read_text())
        r4 = json.loads((rs_dir / f"s4_level_{lvl}.json").read_text())
        c5 = json.loads((cpp_dir / f"s5_level_{lvl}.json").read_text())
        r5 = json.loads((rs_dir / f"s5_level_{lvl}.json").read_text())

        print(f"  [L{lvl}] S1={s1_match:.5f} | S2 dx={dx_match:.5f} dy={dy_match:.5f} edges={edge_match:.5f} (cpp={c_cnt},rs={r_cnt})")
        print(f"       S3 {s3_str}")
        print(f"       S4 cands cpp={len(c4)} rs={len(r4)} | S5 markers cpp={len(c5)} rs={len(r5)}")

    c7 = json.loads((cpp_dir / "s7_markers.json").read_text())
    r7 = json.loads((rs_dir / "s7_markers.json").read_text())
    c_rel = [m for m in c7 if m["status"] == 1]
    r_rel = [m for m in r7 if m["status"] == 1]

    used = set()
    matched = 0
    max_center_err = 0.0
    max_axis_err = 0.0
    for em in c_rel:
        for idx, am in enumerate(r_rel):
            if idx in used:
                continue
            d = math.hypot(em["center"]["x"] - am["center"]["x"], em["center"]["y"] - am["center"]["y"])
            if d <= 2.0 and em["id"] == am["id"]:
                used.add(idx)
                matched += 1
                max_center_err = max(max_center_err, d)
                if len(em["ellipses"]) == len(am["ellipses"]):
                    for e1, e2 in zip(em["ellipses"], am["ellipses"]):
                        max_axis_err = max(max_axis_err, abs(e1["a"] - e2["a"]), abs(e1["b"] - e2["b"]))
                break

    prec = matched / len(r_rel) if r_rel else (1.0 if not c_rel else 0.0)
    rec = matched / len(c_rel) if c_rel else 1.0
    print(f"  [S7] cpp_reliable={len(c_rel)} rs_reliable={len(r_rel)} matched={matched} prec={prec:.4f} rec={rec:.4f} max_center_err={max_center_err:.4f}px max_axis_err={max_axis_err:.4f}px")
    for m in c_rel:
        print(f"    CPP: id={m['id']:2d} ({m['center']['x']:7.2f}, {m['center']['y']:7.2f}) L={m['level']} a_out={m['ellipses'][-1]['a']:.2f}")
    for m in r_rel:
        print(f"    RS : id={m['id']:2d} ({m['center']['x']:7.2f}, {m['center']['y']:7.2f}) L={m['level']} a_out={m['ellipses'][-1]['a']:.2f}")
    if prec < 0.999 or rec < 0.999:
        all_ok = False
    return all_ok


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("images", nargs="+", type=Path)
    parser.add_argument("--n-crowns", type=int, default=3)
    parser.add_argument("--layers", type=int, default=4)
    parser.add_argument("--oracle", type=Path, default=Path("/tmp/cctag_oracle/oracle"))
    parser.add_argument("--rust-bin", type=Path, default=Path("target/release/examples/dump_stages"))
    parser.add_argument("--work-dir", type=Path, default=Path("/tmp/cctag_oracle/compare"))
    args = parser.parse_args()

    args.work_dir.mkdir(parents=True, exist_ok=True)
    ok = True
    for img in args.images:
        if not compare_image(img, args.n_crowns, args.layers, args.oracle, args.rust_bin, args.work_dir):
            ok = False
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
