//! Integration tests for the `cctag` CLI binary.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use cctag_core::{render_marker_gray, Params};
use image::{ImageBuffer, Luma};
use serde_json::Value;

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "cctag_cli_it_{}_{}_{}",
            std::process::id(),
            label,
            id
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        Self(dir)
    }

    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn cctag_cmd() -> Command {
    Command::new(env!("CARGO_BIN_EXE_cctag"))
}

fn save_marker_8bit(path: &std::path::Path, id: usize, n_crowns: usize, size_px: u32) {
    let img = render_marker_gray(id, n_crowns, size_px, 0.15).expect("render marker");
    img.save(path).expect("save 8-bit marker");
}

fn save_marker_12bit_in_16bit(path: &std::path::Path, id: usize, n_crowns: usize, size_px: u32) {
    let gray8 = render_marker_gray(id, n_crowns, size_px, 0.15).expect("render marker");
    // Compress 8-bit range [0, 255] into 12-bit-in-16-bit range [0, 4095].
    let gray16 = ImageBuffer::from_fn(gray8.width(), gray8.height(), |x, y| {
        let p = gray8.get_pixel(x, y)[0] as u16;
        Luma([((p as u32 * 4095) / 255) as u16])
    });
    gray16.save(path).expect("save 16-bit marker");
}

#[test]
fn detect_subcommand_and_legacy_invocation_match() {
    let tmp = TempDir::new("detect_legacy");
    let img_path = tmp.path().join("m0.png");
    save_marker_8bit(&img_path, 0, 3, 256);

    let legacy = cctag_cmd()
        .args(["-i", img_path.to_str().unwrap(), "--json"])
        .output()
        .expect("run legacy cctag");
    assert!(
        legacy.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&legacy.stderr)
    );

    let explicit = cctag_cmd()
        .args(["detect", "-i", img_path.to_str().unwrap(), "--json"])
        .output()
        .expect("run cctag detect");
    assert!(
        explicit.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&explicit.stderr)
    );

    assert_eq!(legacy.stdout, explicit.stdout);
    let parsed: Value = serde_json::from_slice(&explicit.stdout).expect("valid JSON");
    let arr = parsed.as_array().expect("flat JSON array in single mode");
    assert_eq!(arr.len(), 1);
    assert_eq!(arr[0]["id"], 0);
    assert_eq!(arr[0]["status"], "Reliable");
}

#[test]
fn init_config_emits_valid_preset_json_to_stdout_and_file() {
    let out = cctag_cmd()
        .args(["init-config", "--preset", "low-contrast", "-n", "4"])
        .output()
        .expect("run init-config");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let params: Params = serde_json::from_slice(&out.stdout).expect("valid Params JSON");
    assert_eq!(params, Params::for_low_contrast(4));

    let tmp = TempDir::new("init_config");
    let cfg_path = tmp.path().join("sub/params.json");
    let out_file = cctag_cmd()
        .args([
            "init-config",
            "--preset",
            "low-contrast",
            "-n",
            "4",
            "-o",
            cfg_path.to_str().unwrap(),
        ])
        .output()
        .expect("run init-config -o");
    assert!(
        out_file.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out_file.stderr)
    );
    let file_text = fs::read_to_string(&cfg_path).expect("read config file");
    let from_file: Params = serde_json::from_str(&file_text).expect("valid file JSON");
    assert_eq!(from_file, Params::for_low_contrast(4));
}

#[test]
fn completions_generate_for_all_supported_shells() {
    for shell in ["bash", "zsh", "fish", "powershell"] {
        let out = cctag_cmd()
            .args(["completions", shell])
            .output()
            .expect("run completions");
        assert!(
            out.status.success(),
            "shell {shell} stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = String::from_utf8(out.stdout).expect("utf8 completion output");
        assert!(text.contains("cctag"), "{shell} missing cctag");
        assert!(text.contains("init-config"), "{shell} missing init-config");
        assert!(text.contains("completions"), "{shell} missing completions");
        assert!(text.contains("metashape"), "{shell} missing metashape");
        assert!(text.contains("meshroom"), "{shell} missing meshroom");
        assert!(text.contains("colmap"), "{shell} missing colmap");
    }
}

#[test]
fn from_file_and_stdin_ignore_comments_and_blank_lines() {
    let tmp = TempDir::new("from_file");
    let img0 = tmp.path().join("m0.png");
    let img1 = tmp.path().join("m1.png");
    save_marker_8bit(&img0, 0, 3, 256);
    save_marker_8bit(&img1, 1, 3, 256);

    let list_content = format!(
        "# Sample list\n\n  {}\n# Ignored comment\n{}\n   \n",
        img0.display(),
        img1.display()
    );
    let list_path = tmp.path().join("images.txt");
    fs::write(&list_path, &list_content).expect("write list file");

    let out = cctag_cmd()
        .args([
            "detect",
            "--from-file",
            list_path.to_str().unwrap(),
            "--format",
            "json",
            "-j",
            "2",
        ])
        .output()
        .expect("run --from-file");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let arr: Vec<Value> = serde_json::from_slice(&out.stdout).expect("valid batch JSON");
    assert_eq!(arr.len(), 2);
    assert_eq!(arr[0]["markers"][0]["id"], 0);
    assert_eq!(arr[1]["markers"][0]["id"], 1);

    // Same list piped via stdin (`--from-file -`).
    let mut child = cctag_cmd()
        .args(["detect", "--from-file", "-", "--format", "json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn --from-file -");
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(list_content.as_bytes())
        .expect("write stdin");
    let stdin_out = child.wait_with_output().expect("wait stdin");
    assert!(
        stdin_out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&stdin_out.stderr)
    );
    let stdin_arr: Vec<Value> = serde_json::from_slice(&stdin_out.stdout).expect("valid JSON");
    assert_eq!(stdin_arr.len(), 2);
}

#[test]
fn all_output_formats_and_conflict_detection() {
    let tmp = TempDir::new("formats");
    let img = tmp.path().join("m2.png");
    save_marker_8bit(&img, 2, 3, 256);
    let img_s = img.to_str().unwrap();

    // text
    let out_text = cctag_cmd()
        .args(["detect", "-i", img_s, "--format", "text"])
        .output()
        .unwrap();
    assert!(out_text.status.success());
    let text = String::from_utf8(out_text.stdout).unwrap();
    assert!(text.contains("id=Some(2)"));
    assert!(text.contains("status=Reliable"));

    // json (and agreeing shortcut --format json --json)
    let out_json = cctag_cmd()
        .args(["detect", "-i", img_s, "--format", "json", "--json"])
        .output()
        .unwrap();
    assert!(out_json.status.success());
    let json_val: Value = serde_json::from_slice(&out_json.stdout).unwrap();
    assert_eq!(json_val[0]["id"], 2);

    // csv (and agreeing shortcut --format csv --csv)
    let out_csv = cctag_cmd()
        .args(["detect", "-i", img_s, "--format", "csv", "--csv"])
        .output()
        .unwrap();
    assert!(out_csv.status.success());
    let csv = String::from_utf8(out_csv.stdout).unwrap();
    let csv_lines: Vec<&str> = csv.lines().collect();
    assert_eq!(
        csv_lines[0],
        "image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level"
    );
    assert!(csv_lines[1].contains(",2,Reliable,"));

    // metashape
    let out_ms = cctag_cmd()
        .args(["detect", "-i", img_s, "--format", "metashape"])
        .output()
        .unwrap();
    assert!(out_ms.status.success());
    let ms = String::from_utf8(out_ms.stdout).unwrap();
    let ms_lines: Vec<&str> = ms.lines().collect();
    assert_eq!(ms_lines[0], "image,marker_id,x_px,y_px,status,quality");
    assert_eq!(ms_lines.len(), 2);
    let cols: Vec<&str> = ms_lines[1].split(',').collect();
    assert_eq!(cols.len(), 6);
    assert_eq!(cols[1], "2");
    assert_eq!(cols[4], "Reliable");

    // meshroom
    let out_mr = cctag_cmd()
        .args(["detect", "-i", img_s, "--format", "meshroom"])
        .output()
        .unwrap();
    assert!(out_mr.status.success());
    let mr: Value = serde_json::from_slice(&out_mr.stdout).unwrap();
    assert_eq!(mr["format"], "meshroom");
    let obs = &mr["images"][0]["observations"][0];
    assert_eq!(obs["marker_id"], 2);
    assert_eq!(obs["status"], "Reliable");
    assert!(obs["x"].as_f64().is_some());
    assert!(obs["y"].as_f64().is_some());
    assert!(obs["outer_ellipse"]["a"].as_f64().is_some());
    assert!(obs["outer_ellipse"]["b"].as_f64().is_some());
    assert!(obs["outer_ellipse"]["angle_rad"].as_f64().is_some());
    assert!(obs["quality"].as_f64().is_some());

    // colmap
    let out_col = cctag_cmd()
        .args(["detect", "-i", img_s, "--format", "colmap"])
        .output()
        .unwrap();
    assert!(out_col.status.success());
    let col = String::from_utf8(out_col.stdout).unwrap();
    assert!(col.contains("# cctag COLMAP"));
    assert!(col.contains(&format!("# {img_s}")));
    let data_lines: Vec<&str> = col.lines().filter(|l| !l.starts_with('#')).collect();
    assert_eq!(data_lines.len(), 1);
    let fields: Vec<&str> = data_lines[0].split_whitespace().collect();
    assert_eq!(fields.len(), 3);
    assert_eq!(fields[2], "2");

    // Conflicting format flags must fail.
    let conflict1 = cctag_cmd()
        .args(["detect", "-i", img_s, "--json", "--csv"])
        .output()
        .unwrap();
    assert!(!conflict1.status.success());

    let conflict2 = cctag_cmd()
        .args(["detect", "-i", img_s, "--format", "colmap", "--json"])
        .output()
        .unwrap();
    assert!(!conflict2.status.success());
}

#[test]
fn normalize_16bit_detects_synthetic_12bit_tiff_and_png() {
    let tmp = TempDir::new("norm16");
    for ext in ["png", "tif"] {
        let img_path = tmp.path().join(format!("marker12.{ext}"));
        save_marker_12bit_in_16bit(&img_path, 5, 3, 256);

        let out = cctag_cmd()
            .args([
                "detect",
                "-i",
                img_path.to_str().unwrap(),
                "--normalize-16bit",
                "--json",
            ])
            .output()
            .expect("run --normalize-16bit");
        assert!(
            out.status.success(),
            "ext={ext} stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let parsed: Value = serde_json::from_slice(&out.stdout).expect("valid JSON");
        let arr = parsed.as_array().unwrap();
        assert_eq!(arr.len(), 1, "expected 1 marker for 12-bit-in-16-bit {ext}");
        assert_eq!(arr[0]["id"], 5);
        assert_eq!(arr[0]["status"], "Reliable");
    }
}

#[test]
fn debug_dir_writes_summary_json_and_all_candidates_overlay_and_quiet_silences_stderr() {
    let tmp = TempDir::new("debug_dir");
    let img = tmp.path().join("m3.png");
    let dbg_dir = tmp.path().join("dbg");
    save_marker_8bit(&img, 3, 3, 256);

    // Run in localize-only mode without --all: stdout has 0 reliable markers,
    // but debug JSON + debug overlay PNG must still include the Unidentified candidate!
    let out = cctag_cmd()
        .args([
            "detect",
            "-i",
            img.to_str().unwrap(),
            "--preset",
            "localize-only",
            "--debug-dir",
            dbg_dir.to_str().unwrap(),
            "--json",
        ])
        .output()
        .expect("run --debug-dir");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout_arr: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(stdout_arr.as_array().unwrap().len(), 0);
    assert!(
        !out.stderr.is_empty(),
        "expected info message on stderr without --quiet"
    );

    let json_path = dbg_dir.join("m3_debug.json");
    let overlay_path = dbg_dir.join("m3_debug_overlay.png");
    assert!(json_path.is_file(), "missing debug summary JSON");
    assert!(overlay_path.is_file(), "missing debug overlay PNG");

    let summary: Value = serde_json::from_str(&fs::read_to_string(&json_path).unwrap()).unwrap();
    assert_eq!(summary["width"], 256);
    assert_eq!(summary["height"], 256);
    assert_eq!(summary["counts"]["reliable"], 0);
    assert!(summary["counts"]["unidentified"].as_u64().unwrap() >= 1);
    assert!(!summary["hints"].as_array().unwrap().is_empty());
    assert!(!summary["markers"].as_array().unwrap().is_empty());

    // Now test --quiet suppresses stderr info messages (and --stats).
    let dbg_quiet = tmp.path().join("dbg_quiet");
    let quiet_out = cctag_cmd()
        .args([
            "detect",
            "-i",
            img.to_str().unwrap(),
            "--debug-dir",
            dbg_quiet.to_str().unwrap(),
            "--stats",
            "-q",
        ])
        .output()
        .expect("run --quiet");
    assert!(quiet_out.status.success());
    assert!(
        quiet_out.stderr.is_empty(),
        "expected empty stderr with -q, got: {}",
        String::from_utf8_lossy(&quiet_out.stderr)
    );
}

#[test]
fn generate_pdf_sheet_creates_valid_multipage_a4_pdf() {
    let tmp = TempDir::new("pdf_sheet");
    let out = cctag_cmd()
        .args([
            "generate",
            "--format",
            "pdf",
            "--paper",
            "a4",
            "--ids",
            "0..=8",
            "--out",
            tmp.path().to_str().unwrap(),
        ])
        .output()
        .expect("run cctag generate --format pdf");
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let pdf_path = tmp.path().join("cctag3_sheet_a4.pdf");
    assert!(pdf_path.is_file(), "expected PDF at {}", pdf_path.display());
    let bytes = fs::read(&pdf_path).expect("read generated PDF");
    assert!(bytes.starts_with(b"%PDF-1.4\n"));
    assert!(bytes.trim_ascii_end().ends_with(b"%%EOF"));

    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("/MediaBox [0 0 595.2756 841.8898]"));
    let page_count = text
        .match_indices("/Type /Page")
        .filter(|(pos, needle)| {
            text.as_bytes()
                .get(pos + needle.len())
                .is_some_and(u8::is_ascii_whitespace)
        })
        .count();
    assert!(page_count > 1, "expected multi-page PDF, got {page_count}");
    assert!(text.contains("Verify print scale: 50 mm"));
    assert!(text.contains("CCTag3 #0"));
    assert!(text.contains("CCTag3 #8"));
}

#[test]
fn csv_and_metashape_handle_filenames_with_commas_and_quotes() {
    let tmp = TempDir::new("csv_special");
    let comma_img = tmp.path().join("cam,0.png");
    save_marker_8bit(&comma_img, 0, 3, 256);

    // `"` is an illegal filename character on Windows, so only test quote escaping on non-Windows.
    #[cfg(not(windows))]
    let quote_img = {
        let p = tmp.path().join("cam\"1.png");
        save_marker_8bit(&p, 1, 3, 256);
        p
    };

    for (fmt, expected_header, expected_cols) in [
        (
            "csv",
            vec![
                "image",
                "id",
                "status",
                "x",
                "y",
                "a_outer",
                "b_outer",
                "angle_rad",
                "quality",
                "pyramid_level",
            ],
            10,
        ),
        (
            "metashape",
            vec!["image", "marker_id", "x_px", "y_px", "status", "quality"],
            6,
        ),
    ] {
        let mut args = vec!["detect", "-i", comma_img.to_str().unwrap()];
        #[cfg(not(windows))]
        args.push(quote_img.to_str().unwrap());
        args.extend(["--format", fmt]);

        let out = cctag_cmd()
            .args(&args)
            .output()
            .expect("run csv/metashape batch");
        assert!(
            out.status.success(),
            "fmt={fmt} stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        // Piped stderr must remain clean (progress bar hidden when non-TTY).
        assert!(
            out.stderr.is_empty(),
            "fmt={fmt} expected empty stderr when piped, got: {}",
            String::from_utf8_lossy(&out.stderr)
        );

        let raw = String::from_utf8(out.stdout).expect("utf8 csv output");
        #[cfg(not(windows))]
        assert!(
            raw.contains("cam\"\"1.png"),
            "fmt={fmt} expected RFC 4180 doubled quotes in raw output:\n{raw}"
        );
        let mut rdr = csv::ReaderBuilder::new().from_reader(raw.as_bytes());
        let headers: Vec<&str> = rdr.headers().expect("header row").iter().collect();
        assert_eq!(headers, expected_header);

        let rows: Vec<csv::StringRecord> = rdr
            .records()
            .map(|r| r.expect("valid csv record"))
            .collect();
        #[cfg(not(windows))]
        {
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0].len(), expected_cols);
            assert_eq!(rows[1].len(), expected_cols);
            // Sorted order: `"` (0x22) < `,` (0x2c)
            assert_eq!(&rows[0][0], quote_img.to_str().unwrap());
            assert_eq!(&rows[0][1], "1");
            assert_eq!(&rows[1][0], comma_img.to_str().unwrap());
            assert_eq!(&rows[1][1], "0");
        }
        #[cfg(windows)]
        {
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].len(), expected_cols);
            assert_eq!(&rows[0][0], comma_img.to_str().unwrap());
            assert_eq!(&rows[0][1], "0");
        }

        // Verify `{:.6}` formatting on coordinate columns.
        let (x_idx, y_idx) = if fmt == "csv" { (3, 4) } else { (2, 3) };
        for row in &rows {
            for col_idx in [x_idx, y_idx] {
                let (_, frac) = row[col_idx]
                    .split_once('.')
                    .expect("float with decimal point");
                assert_eq!(
                    frac.len(),
                    6,
                    "fmt={fmt} expected 6 decimals in {}",
                    &row[col_idx]
                );
            }
        }
    }
}

#[test]
fn directory_traversal_respects_recursive_flag_and_sorts_deterministically() {
    let tmp = TempDir::new("walkdir");
    let sub = tmp.path().join("sub");
    let deep = sub.join("deep");
    fs::create_dir_all(&deep).expect("create nested dirs");

    let img_root = tmp.path().join("a.png");
    let img_sub = sub.join("b.png");
    let img_deep = deep.join("c.png");
    save_marker_8bit(&img_root, 0, 3, 256);
    save_marker_8bit(&img_sub, 1, 3, 256);
    save_marker_8bit(&img_deep, 2, 3, 256);
    fs::write(tmp.path().join("ignore.txt"), b"not an image").expect("write txt");

    #[cfg(unix)]
    std::os::unix::fs::symlink(tmp.path(), sub.join("loop_to_root")).expect("create symlink loop");

    // Non-recursive: only top-level image.
    let non_rec = cctag_cmd()
        .args([
            "detect",
            "-i",
            tmp.path().to_str().unwrap(),
            "--format",
            "json",
        ])
        .output()
        .expect("run non-recursive detect");
    assert!(
        non_rec.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&non_rec.stderr)
    );
    assert!(non_rec.stderr.is_empty());
    let non_rec_arr: Vec<Value> = serde_json::from_slice(&non_rec.stdout).expect("valid JSON");
    assert_eq!(non_rec_arr.len(), 1);
    assert_eq!(non_rec_arr[0]["path"], img_root.to_str().unwrap());
    assert_eq!(non_rec_arr[0]["markers"][0]["id"], 0);

    // Recursive: finds all nested images in sorted order without looping on symlinks.
    let rec = cctag_cmd()
        .args([
            "detect",
            "-i",
            tmp.path().to_str().unwrap(),
            "--recursive",
            "--format",
            "json",
        ])
        .output()
        .expect("run recursive detect");
    assert!(
        rec.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&rec.stderr)
    );
    assert!(rec.stderr.is_empty());
    let rec_arr: Vec<Value> = serde_json::from_slice(&rec.stdout).expect("valid JSON");
    let paths: Vec<&str> = rec_arr
        .iter()
        .map(|entry| entry["path"].as_str().unwrap())
        .collect();
    let mut expected = vec![
        img_root.to_str().unwrap(),
        img_sub.to_str().unwrap(),
        img_deep.to_str().unwrap(),
    ];
    expected.sort();
    assert_eq!(paths, expected);
}
