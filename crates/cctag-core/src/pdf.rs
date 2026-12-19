//! Zero-dependency pure-Rust PDF 1.4 vector generator for printable CCTag marker sheets.
//!
//! Renders multi-page, print-ready sheets with exact millimeter dimensions, concentric rings
//! approximated by four cubic Bézier curves per circle, optional center crosshairs, corner
//! crop marks, `#id` labels, and a 50 mm verification ruler on every page so users can
//! confirm their printer scaled the document at 100% (Actual Size).

use std::fmt::Write as _;

use crate::bank::MarkerBank;
use crate::error::{CctagError, Result};

/// Exact conversion factor from millimeters to PDF points (`72 pt = 1 in = 25.4 mm`).
const MM_TO_PT: f64 = 72.0 / 25.4;

/// Cubic Bézier control-point factor for a quarter-circle arc: `4/3 * (sqrt(2) - 1)`.
const BEZIER_CIRCLE_K: f64 = 0.552_284_749_830_793_6;

/// Height reserved at the top of each page for the metadata header (mm).
const HEADER_HEIGHT_MM: f64 = 10.0;

/// Height reserved at the bottom of each page when the 50 mm ruler is enabled (mm).
const RULER_FOOTER_HEIGHT_MM: f64 = 14.0;

/// Standard paper formats supported for printable marker sheets.
#[non_exhaustive]
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum PaperSize {
    /// ISO A4 (`210.0 × 297.0 mm`).
    #[default]
    A4,
    /// US Letter (`215.9 × 279.4 mm`).
    Letter,
    /// ISO A3 (`297.0 × 420.0 mm`).
    A3,
}

impl PaperSize {
    /// Returns the page width and height in millimeters `(width_mm, height_mm)`.
    #[inline]
    pub const fn size_mm(self) -> (f32, f32) {
        match self {
            Self::A4 => (210.0, 297.0),
            Self::Letter => (215.9, 279.4),
            Self::A3 => (297.0, 420.0),
        }
    }

    /// Returns the page width and height in PDF points `(width_pt, height_pt)`.
    #[inline]
    pub fn size_pt(self) -> (f32, f32) {
        let (w_mm, h_mm) = self.size_mm();
        (
            (w_mm as f64 * MM_TO_PT) as f32,
            (h_mm as f64 * MM_TO_PT) as f32,
        )
    }

    /// Returns the human-readable paper size label.
    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::Letter => "Letter",
            Self::A3 => "A3",
        }
    }
}

/// Layout and annotation options for [`render_marker_sheet_pdf`].
#[derive(Clone, Debug, PartialEq)]
pub struct PdfSheetOptions {
    /// Target paper format (default: [`PaperSize::A4`]).
    pub paper: PaperSize,
    /// Outer radius of the outermost black ring in millimeters (default: `35.0`).
    pub outer_radius_mm: f32,
    /// White guard margin around each marker inside its cell in millimeters (default: `12.0`).
    pub cell_margin_mm: f32,
    /// Outer page margin in millimeters (default: `12.0`).
    pub page_margin_mm: f32,
    /// Print a subtle `CCTag{n} #{id}` label in the bottom margin of each cell (default: `true`).
    pub show_id_label: bool,
    /// Draw a centered light-gray cross inside the inner white disk (default: `false`).
    pub add_cross: bool,
    /// Draw thin corner crop marks at each marker cell boundary (default: `true`).
    pub crop_marks: bool,
    /// Print a labeled 50 mm scale bar with 10 mm ticks on every page (default: `true`).
    pub show_ruler: bool,
}

impl Default for PdfSheetOptions {
    fn default() -> Self {
        Self {
            paper: PaperSize::A4,
            outer_radius_mm: 35.0,
            cell_margin_mm: 12.0,
            page_margin_mm: 12.0,
            show_id_label: true,
            add_cross: false,
            crop_marks: true,
            show_ruler: true,
        }
    }
}

/// Computes concentric ring radii from outermost black ring down to the inner white disk.
fn marker_radii_mm(
    bank: &MarkerBank,
    id: usize,
    n_crowns: usize,
    outer_radius_mm: f64,
) -> Result<Vec<f64>> {
    let ratios = bank.signature(id).ok_or_else(|| {
        CctagError::Bank(format!(
            "marker ID {id} is out of range for {n_crowns} crowns (max {})",
            bank.len().saturating_sub(1)
        ))
    })?;
    let mut radii = Vec::with_capacity(ratios.len() + 1);
    radii.push(outer_radius_mm);
    for &ratio in ratios.iter().rev() {
        radii.push(outer_radius_mm / ratio as f64);
    }
    Ok(radii)
}

/// Escapes special characters for a PDF literal string `(...)`.
fn escape_pdf_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

/// Appends a filled circle path using 4 cubic Bézier segments centered at `(cx, cy)`.
fn push_filled_circle(stream: &mut String, cx: f64, cy: f64, r: f64) {
    let d = r * BEZIER_CIRCLE_K;
    let _ = writeln!(stream, "{:.4} {:.4} m", cx + r, cy);
    let _ = writeln!(
        stream,
        "{:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c",
        cx + r,
        cy + d,
        cx + d,
        cy + r,
        cx,
        cy + r
    );
    let _ = writeln!(
        stream,
        "{:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c",
        cx - d,
        cy + r,
        cx - r,
        cy + d,
        cx - r,
        cy
    );
    let _ = writeln!(
        stream,
        "{:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c",
        cx - r,
        cy - d,
        cx - d,
        cy - r,
        cx,
        cy - r
    );
    let _ = writeln!(
        stream,
        "{:.4} {:.4} {:.4} {:.4} {:.4} {:.4} c",
        cx + d,
        cy - r,
        cx + r,
        cy - d,
        cx + r,
        cy
    );
    let _ = writeln!(stream, "h f");
}

/// Appends a PDF text show operation at `(x, y)` using font alias `font` (e.g. `/F1` or `/F2`).
fn push_text(stream: &mut String, font: &str, size_pt: f64, x: f64, y: f64, text: &str) {
    let escaped = escape_pdf_string(text);
    let _ = writeln!(
        stream,
        "BT {font} {size_pt:.3} Tf 1 0 0 1 {x:.4} {y:.4} Tm ({escaped}) Tj ET"
    );
}

/// Renders the page header displaying crown count, outer diameter, print instruction, and page number.
fn draw_header(
    stream: &mut String,
    page_w_pt: f64,
    page_h_pt: f64,
    n_crowns: usize,
    options: &PdfSheetOptions,
    page_idx: usize,
    total_pages: usize,
) {
    let margin_pt = options.page_margin_mm as f64 * MM_TO_PT;
    let outer_radius_mm = options.outer_radius_mm as f64;
    let top_y = page_h_pt - margin_pt;
    let baseline_y = top_y - 4.5 * MM_TO_PT;
    let diameter_mm = 2.0 * outer_radius_mm;

    let left_text = format!(
        "CCTag{n_crowns} Sheet | Outer diameter: {diameter_mm:.1} mm (r = {outer_radius_mm:.1} mm) | Print at 100% / Actual Size"
    );
    let right_text = format!("Page {} / {total_pages}", page_idx + 1);

    let _ = writeln!(stream, "0.2 g");
    push_text(stream, "/F2", 8.5, margin_pt, baseline_y, &left_text);

    // Estimate right-aligned width conservatively for Helvetica (~0.52 * font_size per char).
    let est_right_w = right_text.len() as f64 * 8.5 * 0.52;
    push_text(
        stream,
        "/F1",
        8.5,
        (page_w_pt - margin_pt - est_right_w).max(margin_pt),
        baseline_y,
        &right_text,
    );

    let rule_y = top_y - (HEADER_HEIGHT_MM - 2.0) * MM_TO_PT;
    let _ = writeln!(stream, "0.75 G 0.4 w");
    let _ = writeln!(
        stream,
        "{:.4} {:.4} m {:.4} {:.4} l S",
        margin_pt,
        rule_y,
        page_w_pt - margin_pt,
        rule_y
    );
}

/// Renders a 50 mm verification ruler with 10 mm tick marks centered at the bottom of the page.
fn draw_ruler(stream: &mut String, page_w_pt: f64, page_margin_mm: f64) {
    let ruler_mm = 50.0;
    let ruler_pt = ruler_mm * MM_TO_PT;
    let x0 = (page_w_pt - ruler_pt) * 0.5;
    let base_y = (page_margin_mm + 4.5) * MM_TO_PT;

    let _ = writeln!(stream, "0.15 g");
    let title = "Verify print scale: 50 mm";
    let est_title_w = title.len() as f64 * 8.0 * 0.48;
    push_text(
        stream,
        "/F2",
        8.0,
        (page_w_pt - est_title_w) * 0.5,
        base_y + 4.8 * MM_TO_PT,
        title,
    );

    // Main horizontal bar and 10 mm ticks.
    let _ = writeln!(stream, "0 G 0.6 w");
    let _ = writeln!(
        stream,
        "{x0:.4} {base_y:.4} m {:.4} {base_y:.4} l S",
        x0 + ruler_pt
    );

    let _ = writeln!(stream, "0.1 g");
    for tick_mm in (0..=50).step_by(10) {
        let tx = x0 + tick_mm as f64 * MM_TO_PT;
        let tick_h = if tick_mm == 0 || tick_mm == 50 {
            3.5 * MM_TO_PT
        } else {
            2.4 * MM_TO_PT
        };
        let _ = writeln!(
            stream,
            "{tx:.4} {base_y:.4} m {tx:.4} {:.4} l S",
            base_y + tick_h
        );
        let label = if tick_mm == 50 {
            "50 mm".to_string()
        } else {
            format!("{tick_mm}")
        };
        let est_label_w = label.len() as f64 * 6.5 * 0.5;
        push_text(
            stream,
            "/F1",
            6.5,
            tx - est_label_w * 0.5,
            base_y - 2.8 * MM_TO_PT,
            &label,
        );
    }
}

/// Renders thin inward-pointing L-shaped corner crop marks around a cell rectangle.
fn draw_crop_marks(
    stream: &mut String,
    cell_x0: f64,
    cell_y0: f64,
    cell_size_pt: f64,
    cell_margin_mm: f64,
) {
    let tick_mm = (cell_margin_mm * 0.5).min(3.0);
    if tick_mm <= 0.5 {
        return;
    }
    let len = tick_mm * MM_TO_PT;
    let x1 = cell_x0 + cell_size_pt;
    let y1 = cell_y0 + cell_size_pt;

    let _ = writeln!(stream, "0.55 G 0.25 w");
    // Bottom-left
    let _ = writeln!(
        stream,
        "{cell_x0:.4} {:.4} m {cell_x0:.4} {cell_y0:.4} l {:.4} {cell_y0:.4} l S",
        cell_y0 + len,
        cell_x0 + len
    );
    // Bottom-right
    let _ = writeln!(
        stream,
        "{:.4} {cell_y0:.4} m {x1:.4} {cell_y0:.4} l {x1:.4} {:.4} l S",
        x1 - len,
        cell_y0 + len
    );
    // Top-left
    let _ = writeln!(
        stream,
        "{cell_x0:.4} {:.4} m {cell_x0:.4} {y1:.4} l {:.4} {y1:.4} l S",
        y1 - len,
        cell_x0 + len
    );
    // Top-right
    let _ = writeln!(
        stream,
        "{:.4} {y1:.4} m {x1:.4} {y1:.4} l {x1:.4} {:.4} l S",
        x1 - len,
        y1 - len
    );
}

/// Draws a single marker cell centered inside `[cell_x0, cell_x0 + cell_size_pt] x [cell_y0, cell_y0 + cell_size_pt]`.
#[allow(clippy::too_many_arguments)]
fn draw_marker_cell(
    stream: &mut String,
    bank: &MarkerBank,
    id: usize,
    n_crowns: usize,
    cell_x0: f64,
    cell_y0: f64,
    cell_size_pt: f64,
    options: &PdfSheetOptions,
) -> Result<()> {
    let cx = cell_x0 + cell_size_pt * 0.5;
    let cy = cell_y0 + cell_size_pt * 0.5;
    let radii_mm = marker_radii_mm(bank, id, n_crowns, options.outer_radius_mm as f64)?;

    for (idx, &r_mm) in radii_mm.iter().enumerate() {
        let gray = if idx % 2 == 0 { "0 g" } else { "1 g" };
        let _ = writeln!(stream, "{gray}");
        push_filled_circle(stream, cx, cy, r_mm * MM_TO_PT);
    }

    if options.add_cross {
        let inner_r_mm = *radii_mm.last().unwrap_or(&(options.outer_radius_mm as f64));
        let arm_pt = inner_r_mm * 0.35 * MM_TO_PT;
        let stroke_pt = (inner_r_mm * 0.04).clamp(0.15, 0.6) * MM_TO_PT;
        let _ = writeln!(stream, "0.72 G {stroke_pt:.4} w");
        let _ = writeln!(
            stream,
            "{:.4} {cy:.4} m {:.4} {cy:.4} l S",
            cx - arm_pt,
            cx + arm_pt
        );
        let _ = writeln!(
            stream,
            "{cx:.4} {:.4} m {cx:.4} {:.4} l S",
            cy - arm_pt,
            cy + arm_pt
        );
    }

    if options.crop_marks {
        draw_crop_marks(
            stream,
            cell_x0,
            cell_y0,
            cell_size_pt,
            options.cell_margin_mm as f64,
        );
    }

    if options.show_id_label && options.cell_margin_mm >= 3.0 {
        let font_pt = (options.cell_margin_mm as f64 * 0.35).clamp(2.2, 4.0) * MM_TO_PT;
        let label_offset_x = if options.crop_marks { 2.0 } else { 1.0 } * MM_TO_PT;
        let label_offset_y = (options.cell_margin_mm as f64 * 0.25).clamp(1.2, 3.0) * MM_TO_PT;
        let _ = writeln!(stream, "0.35 g");
        push_text(
            stream,
            "/F1",
            font_pt,
            cell_x0 + label_offset_x,
            cell_y0 + label_offset_y,
            &format!("CCTag{n_crowns} #{id}"),
        );
    }

    Ok(())
}

/// Assembles raw PDF 1.4 bytes with an accurate byte-offset `xref` table.
fn assemble_pdf(
    page_w_pt: f64,
    page_h_pt: f64,
    n_crowns: usize,
    page_streams: &[String],
) -> Vec<u8> {
    let num_pages = page_streams.len();
    // Object layout:
    //   1: Catalog
    //   2: Pages
    //   3: Font /F1 (Helvetica)
    //   4: Font /F2 (Helvetica-Bold)
    //   5: Info dictionary
    //   6 + 2*i: Page content stream for page i
    //   7 + 2*i: Page dictionary for page i
    let total_objects = 5 + num_pages * 2;
    let mut offsets = vec![0usize; total_objects + 1];
    let mut pdf = Vec::with_capacity(4096 + num_pages * 4096);

    // Header + binary marker comment per PDF 1.4 specification.
    pdf.extend_from_slice(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n");

    let write_obj = |buf: &mut Vec<u8>, offsets: &mut [usize], obj_id: usize, body: &[u8]| {
        offsets[obj_id] = buf.len();
        buf.extend_from_slice(format!("{obj_id} 0 obj\n").as_bytes());
        buf.extend_from_slice(body);
        if !body.ends_with(b"\n") {
            buf.push(b'\n');
        }
        buf.extend_from_slice(b"endobj\n");
    };

    // 1: Catalog
    write_obj(
        &mut pdf,
        &mut offsets,
        1,
        b"<< /Type /Catalog /Pages 2 0 R >>",
    );

    // 2: Pages
    let mut kids = String::new();
    for i in 0..num_pages {
        if i > 0 {
            kids.push(' ');
        }
        let page_obj_id = 7 + i * 2;
        let _ = write!(kids, "{page_obj_id} 0 R");
    }
    let pages_body = format!("<< /Type /Pages /Kids [{kids}] /Count {num_pages} >>");
    write_obj(&mut pdf, &mut offsets, 2, pages_body.as_bytes());

    // 3: Helvetica
    write_obj(
        &mut pdf,
        &mut offsets,
        3,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    );

    // 4: Helvetica-Bold
    write_obj(
        &mut pdf,
        &mut offsets,
        4,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>",
    );

    // 5: Document Info
    let info_title = escape_pdf_string(&format!("CCTag{n_crowns} Printable Marker Sheet"));
    let info_body = format!("<< /Title ({info_title}) /Creator (cctag-rs) >>");
    write_obj(&mut pdf, &mut offsets, 5, info_body.as_bytes());

    // Page content streams and Page dictionaries.
    for (i, content) in page_streams.iter().enumerate() {
        let content_id = 6 + i * 2;
        let page_id = 7 + i * 2;
        let content_bytes = content.as_bytes();

        offsets[content_id] = pdf.len();
        pdf.extend_from_slice(
            format!(
                "{content_id} 0 obj\n<< /Length {} >>\nstream\n",
                content_bytes.len()
            )
            .as_bytes(),
        );
        pdf.extend_from_slice(content_bytes);
        if !content_bytes.ends_with(b"\n") {
            pdf.push(b'\n');
        }
        pdf.extend_from_slice(b"endstream\nendobj\n");

        let page_body = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w_pt:.4} {page_h_pt:.4}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_id} 0 R >>"
        );
        write_obj(&mut pdf, &mut offsets, page_id, page_body.as_bytes());
    }

    // Cross-reference table (each entry strictly 20 bytes).
    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", total_objects + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for &offset in &offsets[1..=total_objects] {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }

    // Trailer and EOF.
    let trailer = format!(
        "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
        total_objects + 1
    );
    pdf.extend_from_slice(trailer.as_bytes());
    pdf
}

/// Renders one or more printable CCTag marker sheets as a pure-Rust PDF 1.4 byte buffer.
///
/// The returned bytes can be written directly to a `.pdf` file or streamed over HTTP without
/// requiring any external PDF library or font files.
///
/// # Errors
///
/// Returns [`CctagError::Config`] if `ids` is empty, if any dimension/margin is non-finite or
/// invalid, or if a single marker cell does not fit on the chosen paper size. Returns
/// [`CctagError::Bank`] if `n_crowns` is unsupported or any ID is out of range for that bank.
pub fn render_marker_sheet_pdf(
    ids: &[usize],
    n_crowns: usize,
    options: &PdfSheetOptions,
) -> Result<Vec<u8>> {
    if ids.is_empty() {
        return Err(CctagError::Config(
            "ids must contain at least one marker ID".into(),
        ));
    }
    if !options.outer_radius_mm.is_finite() || options.outer_radius_mm <= 0.0 {
        return Err(CctagError::Config(
            "outer_radius_mm must be finite and > 0".into(),
        ));
    }
    if !options.cell_margin_mm.is_finite() || options.cell_margin_mm < 0.0 {
        return Err(CctagError::Config(
            "cell_margin_mm must be finite and >= 0".into(),
        ));
    }
    if !options.page_margin_mm.is_finite() || options.page_margin_mm < 0.0 {
        return Err(CctagError::Config(
            "page_margin_mm must be finite and >= 0".into(),
        ));
    }

    let bank = MarkerBank::new(n_crowns)?;
    // Validate all IDs upfront so errors report clearly before building PDF streams.
    for &id in ids {
        if bank.signature(id).is_none() {
            return Err(CctagError::Bank(format!(
                "marker ID {id} is out of range for {n_crowns} crowns (max {})",
                bank.len().saturating_sub(1)
            )));
        }
    }

    let (page_w_mm_f32, page_h_mm_f32) = options.paper.size_mm();
    let page_w_mm = page_w_mm_f32 as f64;
    let page_h_mm = page_h_mm_f32 as f64;
    let page_w_pt = page_w_mm * MM_TO_PT;
    let page_h_pt = page_h_mm * MM_TO_PT;
    let page_margin_mm = options.page_margin_mm as f64;
    let footer_h_mm = if options.show_ruler {
        RULER_FOOTER_HEIGHT_MM
    } else {
        0.0
    };

    let avail_w_mm = page_w_mm - 2.0 * page_margin_mm;
    let avail_h_mm = page_h_mm - 2.0 * page_margin_mm - HEADER_HEIGHT_MM - footer_h_mm;
    let cell_size_mm = 2.0 * (options.outer_radius_mm as f64 + options.cell_margin_mm as f64);

    if avail_w_mm < cell_size_mm || avail_h_mm < cell_size_mm {
        return Err(CctagError::Config(format!(
            "marker cell ({cell_size_mm:.1} x {cell_size_mm:.1} mm) does not fit inside printable area ({avail_w_mm:.1} x {avail_h_mm:.1} mm) on {} paper",
            options.paper.label()
        )));
    }

    let cols = (avail_w_mm / cell_size_mm).floor() as usize;
    let rows = (avail_h_mm / cell_size_mm).floor() as usize;
    let per_page = cols * rows;
    let total_pages = ids.len().div_ceil(per_page);

    let cell_size_pt = cell_size_mm * MM_TO_PT;
    let grid_w_pt = cols as f64 * cell_size_pt;
    let grid_h_pt = rows as f64 * cell_size_pt;

    let usable_left_pt = page_margin_mm * MM_TO_PT;
    let usable_bottom_pt = (page_margin_mm + footer_h_mm) * MM_TO_PT;
    let usable_w_pt = avail_w_mm * MM_TO_PT;
    let usable_h_pt = avail_h_mm * MM_TO_PT;

    let grid_x0 = usable_left_pt + (usable_w_pt - grid_w_pt) * 0.5;
    let grid_top_y = usable_bottom_pt + (usable_h_pt + grid_h_pt) * 0.5;

    let mut page_streams = Vec::with_capacity(total_pages);
    for (page_idx, chunk) in ids.chunks(per_page).enumerate() {
        let mut stream = String::with_capacity(2048 + chunk.len() * 1024);

        draw_header(
            &mut stream,
            page_w_pt,
            page_h_pt,
            n_crowns,
            options,
            page_idx,
            total_pages,
        );

        for (slot, &id) in chunk.iter().enumerate() {
            let row = slot / cols;
            let col = slot % cols;
            let cell_x0 = grid_x0 + col as f64 * cell_size_pt;
            let cell_y0 = grid_top_y - (row + 1) as f64 * cell_size_pt;
            draw_marker_cell(
                &mut stream,
                &bank,
                id,
                n_crowns,
                cell_x0,
                cell_y0,
                cell_size_pt,
                options,
            )?;
        }

        if options.show_ruler {
            draw_ruler(&mut stream, page_w_pt, page_margin_mm);
        }

        page_streams.push(stream);
    }

    Ok(assemble_pdf(page_w_pt, page_h_pt, n_crowns, &page_streams))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parses the xref table offsets and checks every object header matches its byte offset.
    fn verify_pdf_structure(bytes: &[u8]) -> (usize, Vec<String>) {
        assert!(bytes.starts_with(b"%PDF-1.4\n"), "missing PDF 1.4 header");
        assert!(bytes.ends_with(b"%%EOF\n"), "missing %%EOF trailer");

        let startxref_needle = b"startxref\n";
        let startxref_pos = bytes
            .windows(startxref_needle.len())
            .rposition(|w| w == startxref_needle)
            .expect("missing startxref");
        let after_startxref = std::str::from_utf8(&bytes[startxref_pos + startxref_needle.len()..])
            .expect("valid UTF-8 trailer");
        let xref_offset: usize = after_startxref
            .lines()
            .next()
            .expect("missing xref offset")
            .trim()
            .parse()
            .expect("invalid xref offset");

        assert!(
            bytes[xref_offset..].starts_with(b"xref\n"),
            "xref offset {xref_offset} does not point to xref keyword"
        );

        let xref_section =
            std::str::from_utf8(&bytes[xref_offset..startxref_pos]).expect("valid ASCII xref");
        let mut lines = xref_section.lines();
        assert_eq!(lines.next(), Some("xref"));
        let header_parts: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
        let count: usize = header_parts[1].parse().unwrap();

        let mut verified = 0usize;
        for idx in 0..count {
            let entry = lines.next().expect("missing xref entry");
            // Each entry line without newline is 19 bytes (+1 for '\n' = 20 bytes in PDF).
            assert_eq!(entry.len(), 19, "xref entry {idx} length != 19: {entry:?}");
            let offset: usize = entry[0..10].parse().unwrap();
            let flag = entry.as_bytes()[17];
            if idx == 0 {
                assert_eq!(flag, b'f');
            } else {
                assert_eq!(flag, b'n');
                let expected_prefix = format!("{idx} 0 obj\n");
                assert!(
                    bytes[offset..].starts_with(expected_prefix.as_bytes()),
                    "object {idx} not found at xref offset {offset}"
                );
                verified += 1;
            }
        }
        assert_eq!(verified, count - 1);

        let text = String::from_utf8_lossy(bytes);
        let mediaboxes: Vec<String> = text
            .split("/MediaBox [")
            .skip(1)
            .map(|s| s.split(']').next().unwrap().to_string())
            .collect();

        let page_count = text.matches("/Type /Page ").count();
        (page_count, mediaboxes)
    }

    #[test]
    fn paper_sizes_match_exact_points_in_mediabox() {
        for paper in [PaperSize::A4, PaperSize::Letter, PaperSize::A3] {
            let opts = PdfSheetOptions {
                paper,
                outer_radius_mm: 25.0,
                cell_margin_mm: 8.0,
                ..PdfSheetOptions::default()
            };
            let pdf = render_marker_sheet_pdf(&[0, 1], 3, &opts).unwrap();
            let (pages, mediaboxes) = verify_pdf_structure(&pdf);
            assert_eq!(pages, 1);
            assert_eq!(mediaboxes.len(), 1);

            let dims: Vec<f64> = mediaboxes[0]
                .split_whitespace()
                .map(|s| s.parse().unwrap())
                .collect();
            assert_eq!(dims.len(), 4);
            assert_eq!(dims[0], 0.0);
            assert_eq!(dims[1], 0.0);

            let (w_pt, h_pt) = paper.size_pt();
            assert!((dims[2] - w_pt as f64).abs() < 0.01, "paper={paper:?}");
            assert!((dims[3] - h_pt as f64).abs() < 0.01, "paper={paper:?}");
        }
    }

    #[test]
    fn multipage_pagination_and_annotations_work() {
        let ids: Vec<usize> = (0..32).collect();
        let opts = PdfSheetOptions {
            paper: PaperSize::A4,
            outer_radius_mm: 35.0,
            cell_margin_mm: 12.0,
            show_id_label: true,
            add_cross: true,
            crop_marks: true,
            show_ruler: true,
            ..PdfSheetOptions::default()
        };
        let pdf = render_marker_sheet_pdf(&ids, 3, &opts).unwrap();
        let (pages, mediaboxes) = verify_pdf_structure(&pdf);
        assert!(pages > 1, "expected multi-page PDF for 32 markers on A4");
        assert_eq!(mediaboxes.len(), pages);

        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("Verify print scale: 50 mm"));
        assert!(text.contains("Print at 100% / Actual Size"));
        assert!(text.contains("CCTag3 #0"));
        assert!(text.contains("CCTag3 #31"));
        assert!(text.contains("0.72 G")); // center cross stroke
        assert!(text.contains("0.55 G")); // crop marks stroke
        assert!(text.contains("50 mm"));
    }

    #[test]
    fn invalid_inputs_and_oversized_markers_return_errors() {
        let opts = PdfSheetOptions::default();

        // Empty IDs
        assert!(render_marker_sheet_pdf(&[], 3, &opts).is_err());
        // Invalid crown count
        assert!(render_marker_sheet_pdf(&[0], 5, &opts).is_err());
        // Out-of-range ID
        assert!(render_marker_sheet_pdf(&[32], 3, &opts).is_err());
        // Non-positive or non-finite radius
        assert!(render_marker_sheet_pdf(
            &[0],
            3,
            &PdfSheetOptions {
                outer_radius_mm: 0.0,
                ..opts.clone()
            }
        )
        .is_err());
        assert!(render_marker_sheet_pdf(
            &[0],
            3,
            &PdfSheetOptions {
                outer_radius_mm: f32::NAN,
                ..opts.clone()
            }
        )
        .is_err());
        // Negative margins
        assert!(render_marker_sheet_pdf(
            &[0],
            3,
            &PdfSheetOptions {
                cell_margin_mm: -1.0,
                ..opts.clone()
            }
        )
        .is_err());
        assert!(render_marker_sheet_pdf(
            &[0],
            3,
            &PdfSheetOptions {
                page_margin_mm: -1.0,
                ..opts.clone()
            }
        )
        .is_err());
        // Marker too large for A4 page
        assert!(render_marker_sheet_pdf(
            &[0],
            3,
            &PdfSheetOptions {
                paper: PaperSize::A4,
                outer_radius_mm: 120.0,
                ..opts
            }
        )
        .is_err());
    }
}
