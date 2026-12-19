#!/usr/bin/env python3
"""Real-time CCTag webcam detection with OpenCV BGR frames and overlay rendering.

Requirements:
    pip install cctag-rs opencv-python

Usage:
    python webcam_opencv.py --camera 0 --crowns 3
"""

from __future__ import annotations

import argparse
import sys
import time

import cctag


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description="Real-time CCTag detector on a webcam stream.")
    parser.add_argument("--camera", type=int, default=0, help="OpenCV camera index (default: 0).")
    parser.add_argument(
        "--crowns",
        type=int,
        choices=(3, 4),
        default=3,
        help="Number of marker crowns: 3 (IDs 0..31) or 4 (IDs 0..127).",
    )
    parser.add_argument(
        "--all-candidates",
        action="store_true",
        help="Display unidentified/rejected candidates in addition to reliable markers.",
    )
    return parser.parse_args()


def main() -> int:
    args = parse_args()
    try:
        import cv2
    except ImportError:
        print("OpenCV is required for this example: pip install opencv-python", file=sys.stderr)
        return 1

    # Reuse one Detector instance across frames so the marker bank is built only once.
    params = cctag.Params(n_crowns=args.crowns)
    detector = cctag.Detector(params=params)
    style = cctag.OverlayStyle(
        draw_ellipses=True,
        draw_center_cross=True,
        draw_id_label=True,
    )

    cap = cv2.VideoCapture(args.camera)
    if not cap.isOpened():
        print(f"Failed to open camera index {args.camera}", file=sys.stderr)
        return 1

    print("Press 'q' in the preview window to quit.")
    prev_time = time.perf_counter()
    fps = 0.0

    try:
        while True:
            ok, frame_bgr = cap.read()
            if not ok:
                print("Camera frame grab failed; exiting.", file=sys.stderr)
                break

            # OpenCV returns BGR frames; pass color_order="bgr" to avoid extra channel copies.
            result = detector.detect(
                frame_bgr,
                reliable_only=not args.all_candidates,
                color_order="bgr",
            )
            annotated = result.draw(frame_bgr, style=style, color_order="bgr")

            now = time.perf_counter()
            dt = now - prev_time
            prev_time = now
            if dt > 0.0:
                inst_fps = 1.0 / dt
                fps = inst_fps if fps == 0.0 else (0.9 * fps + 0.1 * inst_fps)

            hud = f"FPS: {fps:5.1f} | Markers: {len(result.reliable)}"
            cv2.putText(
                annotated,
                hud,
                (12, 28),
                cv2.FONT_HERSHEY_SIMPLEX,
                0.75,
                (0, 255, 0),
                2,
                cv2.LINE_AA,
            )
            cv2.imshow("cctag-rs webcam", annotated)

            if (cv2.waitKey(1) & 0xFF) == ord("q"):
                break
    finally:
        cap.release()
        cv2.destroyAllWindows()

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
