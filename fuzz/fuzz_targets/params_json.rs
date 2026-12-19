#![no_main]

use cctag_core::Params;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(params) = serde_json::from_slice::<Params>(data) {
        if params.validate().is_ok() {
            let _ = serde_json::to_string(&params);
        }
    }
});
