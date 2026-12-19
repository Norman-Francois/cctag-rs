#![no_main]

use cctag_core::{color_buffer_to_gray, detect_raw_gray, Params};
use libfuzzer_sys::fuzz_target;

const MAX_DIM: u32 = 256;

fuzz_target!(|data: &[u8]| {
    if data.len() < 9 {
        return;
    }

    // Bound dimensions to 0..=256 so fuzzing stays fast and avoids OOM while
    // exercising zero, small, rectangular, and padded-stride inputs.
    let width = u32::from(u16::from_le_bytes([data[0], data[1]])) % (MAX_DIM + 1);
    let height = u32::from(u16::from_le_bytes([data[2], data[3]])) % (MAX_DIM + 1);
    let stride_delta = data[4] as isize - 8;
    let stride = (width as isize + stride_delta).max(0) as usize;
    let channels = usize::from(data[5] % 6); // includes invalid values (0, 2, 5)
    let bgr = (data[6] & 1) != 0;
    let n_crowns = match data[7] % 4 {
        0 => 3,
        1 => 4,
        2 => 0,
        _ => 5,
    };
    let do_identification = (data[8] & 1) != 0;
    let payload = &data[9..];

    let _ = color_buffer_to_gray(payload, width, height, channels, bgr);

    let params = Params::new(n_crowns)
        .with_layers(1)
        .with_threads(Some(1))
        .with_identification(do_identification);
    let _ = detect_raw_gray(payload, width, height, stride, &params);
});
