//! Pure-Rust PDF 1.4 vector generator for printable CCTag marker sheets using [`pdf_writer`].
//!
//! Renders multi-page, print-ready sheets with exact millimeter dimensions, concentric rings
//! approximated by four cubic Bézier curves per circle, optional center crosshairs, corner
//! crop marks, `#id` labels, and a 50 mm verification ruler on every page so users can
//! confirm their printer scaled the document at 100% (Actual Size).

use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str, TextStr};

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

/// Resource name for the standard Type 1 Helvetica font.
const FONT_REGULAR: Name<'_> = Name(b"F1");

/// Resource name for the standard Type 1 Helvetica-Bold font.
const FONT_BOLD: Name<'_> = Name(b"F2");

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

/// Appends a filled circle path using 4 cubic Bézier segments centered at `(cx, cy)`.
fn push_filled_circle(content: &mut Content, cx: f64, cy: f64, r: f64) {
    let d = r * BEZIER_CIRCLE_K;
    content
        .move_to((cx + r) as f32, cy as f32)
        .cubic_to(
            (cx + r) as f32,
            (cy + d) as f32,
            (cx + d) as f32,
            (cy + r) as f32,
            cx as f32,
            (cy + r) as f32,
        )
        .cubic_to(
            (cx - d) as f32,
            (cy + r) as f32,
            (cx - r) as f32,
            (cy + d) as f32,
            (cx - r) as f32,
            cy as f32,
        )
        .cubic_to(
            (cx - r) as f32,
            (cy - d) as f32,
            (cx - d) as f32,
            (cy - r) as f32,
            cx as f32,
            (cy - r) as f32,
        )
        .cubic_to(
            (cx + d) as f32,
            (cy - r) as f32,
            (cx + r) as f32,
            (cy - d) as f32,
            (cx + r) as f32,
            cy as f32,
        )
        .close_path()
        .fill_nonzero();
}

/// Appends a PDF text show operation at `(x, y)` using font resource `font`.
fn push_text(content: &mut Content, font: Name<'_>, size_pt: f64, x: f64, y: f64, text: &str) {
    content
        .begin_text()
        .set_font(font, size_pt as f32)
        .next_line(x as f32, y as f32)
        .show(Str(text.as_bytes()))
        .end_text();
}

/// Renders the page header displaying crown count, outer diameter, print instruction, and page number.
fn draw_header(
    content: &mut Content,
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

    content.set_fill_gray(0.2);
    push_text(content, FONT_BOLD, 8.5, margin_pt, baseline_y, &left_text);

    // Estimate right-aligned width conservatively for Helvetica (~0.52 * font_size per char).
    let est_right_w = right_text.len() as f64 * 8.5 * 0.52;
    push_text(
        content,
        FONT_REGULAR,
        8.5,
        (page_w_pt - margin_pt - est_right_w).max(margin_pt),
        baseline_y,
        &right_text,
    );

    let rule_y = (top_y - (HEADER_HEIGHT_MM - 2.0) * MM_TO_PT) as f32;
    content
        .set_stroke_gray(0.75)
        .set_line_width(0.4)
        .move_to(margin_pt as f32, rule_y)
        .line_to((page_w_pt - margin_pt) as f32, rule_y)
        .stroke();
}

/// Renders a 50 mm verification ruler with 10 mm tick marks centered at the bottom of the page.
fn draw_ruler(content: &mut Content, page_w_pt: f64, page_margin_mm: f64) {
    let ruler_mm = 50.0;
    let ruler_pt = ruler_mm * MM_TO_PT;
    let x0 = (page_w_pt - ruler_pt) * 0.5;
    let base_y = (page_margin_mm + 4.5) * MM_TO_PT;

    content.set_fill_gray(0.15);
    let title = "Verify print scale: 50 mm";
    let est_title_w = title.len() as f64 * 8.0 * 0.48;
    push_text(
        content,
        FONT_BOLD,
        8.0,
        (page_w_pt - est_title_w) * 0.5,
        base_y + 4.8 * MM_TO_PT,
        title,
    );

    // Main horizontal bar and 10 mm ticks.
    content
        .set_stroke_gray(0.0)
        .set_line_width(0.6)
        .move_to(x0 as f32, base_y as f32)
        .line_to((x0 + ruler_pt) as f32, base_y as f32)
        .stroke();

    content.set_fill_gray(0.1);
    for tick_mm in (0..=50).step_by(10) {
        let tx = x0 + tick_mm as f64 * MM_TO_PT;
        let tick_h = if tick_mm == 0 || tick_mm == 50 {
            3.5 * MM_TO_PT
        } else {
            2.4 * MM_TO_PT
        };
        content
            .move_to(tx as f32, base_y as f32)
            .line_to(tx as f32, (base_y + tick_h) as f32)
            .stroke();
        let label = if tick_mm == 50 {
            "50 mm".to_string()
        } else {
            format!("{tick_mm}")
        };
        let est_label_w = label.len() as f64 * 6.5 * 0.5;
        push_text(
            content,
            FONT_REGULAR,
            6.5,
            tx - est_label_w * 0.5,
            base_y - 2.8 * MM_TO_PT,
            &label,
        );
    }
}

/// Renders thin inward-pointing L-shaped corner crop marks around a cell rectangle.
fn draw_crop_marks(
    content: &mut Content,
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
    let x0 = cell_x0 as f32;
    let y0 = cell_y0 as f32;
    let x1 = (cell_x0 + cell_size_pt) as f32;
    let y1 = (cell_y0 + cell_size_pt) as f32;
    let len_pt = len as f32;

    content.set_stroke_gray(0.55).set_line_width(0.25);
    // Bottom-left
    content
        .move_to(x0, y0 + len_pt)
        .line_to(x0, y0)
        .line_to(x0 + len_pt, y0)
        .stroke();
    // Bottom-right
    content
        .move_to(x1 - len_pt, y0)
        .line_to(x1, y0)
        .line_to(x1, y0 + len_pt)
        .stroke();
    // Top-left
    content
        .move_to(x0, y1 - len_pt)
        .line_to(x0, y1)
        .line_to(x0 + len_pt, y1)
        .stroke();
    // Top-right
    content
        .move_to(x1 - len_pt, y1)
        .line_to(x1, y1)
        .line_to(x1, y1 - len_pt)
        .stroke();
}

/// Draws a single marker cell centered inside `[cell_x0, cell_x0 + cell_size_pt] x [cell_y0, cell_y0 + cell_size_pt]`.
#[allow(clippy::too_many_arguments)]
fn draw_marker_cell(
    content: &mut Content,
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
        let gray = if idx % 2 == 0 { 0.0 } else { 1.0 };
        content.set_fill_gray(gray);
        push_filled_circle(content, cx, cy, r_mm * MM_TO_PT);
    }

    if options.add_cross {
        let inner_r_mm = *radii_mm.last().unwrap_or(&(options.outer_radius_mm as f64));
        let arm_pt = inner_r_mm * 0.35 * MM_TO_PT;
        let stroke_pt = (inner_r_mm * 0.04).clamp(0.15, 0.6) * MM_TO_PT;
        content
            .set_stroke_gray(0.72)
            .set_line_width(stroke_pt as f32)
            .move_to((cx - arm_pt) as f32, cy as f32)
            .line_to((cx + arm_pt) as f32, cy as f32)
            .stroke()
            .move_to(cx as f32, (cy - arm_pt) as f32)
            .line_to(cx as f32, (cy + arm_pt) as f32)
            .stroke();
    }

    if options.crop_marks {
        draw_crop_marks(
            content,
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
        content.set_fill_gray(0.35);
        push_text(
            content,
            FONT_REGULAR,
            font_pt,
            cell_x0 + label_offset_x,
            cell_y0 + label_offset_y,
            &format!("CCTag{n_crowns} #{id}"),
        );
    }

    Ok(())
}

/// Assembles PDF 1.4 bytes via [`pdf_writer::Pdf`] (catalog, pages, fonts, info, xref, trailer).
fn assemble_pdf(
    page_w_pt: f64,
    page_h_pt: f64,
    n_crowns: usize,
    page_contents: Vec<Content>,
) -> Vec<u8> {
    let mut pdf = Pdf::new();
    pdf.set_version(1, 4);
    pdf.set_binary_marker(b"\xe2\xe3\xcf\xd3");

    let mut alloc = Ref::new(1);
    let catalog_id = alloc.bump();
    let pages_id = alloc.bump();
    let font_f1_id = alloc.bump();
    let font_f2_id = alloc.bump();
    let info_id = alloc.bump();

    let mut page_ids = Vec::with_capacity(page_contents.len());
    let mut content_ids = Vec::with_capacity(page_contents.len());
    for _ in &page_contents {
        content_ids.push(alloc.bump());
        page_ids.push(alloc.bump());
    }

    pdf.catalog(catalog_id).pages(pages_id);
    pdf.pages(pages_id)
        .kids(page_ids.iter().copied())
        .count(page_ids.len() as i32);

    pdf.type1_font(font_f1_id)
        .base_font(Name(b"Helvetica"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    pdf.type1_font(font_f2_id)
        .base_font(Name(b"Helvetica-Bold"))
        .encoding_predefined(Name(b"WinAnsiEncoding"));

    let info_title = format!("CCTag{n_crowns} Printable Marker Sheet");
    pdf.document_info(info_id)
        .title(TextStr(&info_title))
        .creator(TextStr("cctag-rs"));

    let media_box = Rect::new(0.0, 0.0, page_w_pt as f32, page_h_pt as f32);
    for (i, content) in page_contents.into_iter().enumerate() {
        let content_id = content_ids[i];
        let page_id = page_ids[i];

        pdf.stream(content_id, &content.finish());

        let mut page = pdf.page(page_id);
        page.parent(pages_id)
            .media_box(media_box)
            .contents(content_id);
        page.resources()
            .fonts()
            .pair(FONT_REGULAR, font_f1_id)
            .pair(FONT_BOLD, font_f2_id);
        page.finish();
    }

    pdf.finish()
}

/// Renders one or more printable CCTag marker sheets as a pure-Rust PDF 1.4 byte buffer.
///
/// Built with [`pdf_writer`], the returned bytes can be written directly to a `.pdf` file
/// or streamed over HTTP without requiring any external C/C++ PDF library or font files.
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

    let mut page_contents = Vec::with_capacity(total_pages);
    for (page_idx, chunk) in ids.chunks(per_page).enumerate() {
        let mut content = Content::new();

        draw_header(
            &mut content,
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
                &mut content,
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
            draw_ruler(&mut content, page_w_pt, page_margin_mm);
        }

        page_contents.push(content);
    }

    Ok(assemble_pdf(page_w_pt, page_h_pt, n_crowns, page_contents))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parses the xref table offsets and checks every object header matches its byte offset.
    fn verify_pdf_structure(bytes: &[u8]) -> (usize, Vec<String>) {
        assert!(bytes.starts_with(b"%PDF-1.4\n"), "missing PDF 1.4 header");
        assert!(
            bytes.ends_with(b"%%EOF") || bytes.ends_with(b"%%EOF\n"),
            "missing %%EOF trailer"
        );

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

        let trailer_needle = b"trailer\n";
        let trailer_pos = bytes[xref_offset..startxref_pos]
            .windows(trailer_needle.len())
            .position(|w| w == trailer_needle)
            .map(|rel| xref_offset + rel)
            .expect("missing trailer section");

        let xref_section =
            std::str::from_utf8(&bytes[xref_offset..trailer_pos]).expect("valid ASCII xref");
        let mut lines = xref_section.lines();
        assert_eq!(lines.next(), Some("xref"));
        let header_parts: Vec<&str> = lines.next().unwrap().split_whitespace().collect();
        let count: usize = header_parts[1].parse().unwrap();

        let mut verified = 0usize;
        for idx in 0..count {
            let entry = lines.next().expect("missing xref entry");
            // ISO 32000-1 requires 20-byte entries: either `0000000000 00000 n\r\n` (18 chars
            // after `lines()` strips `\r\n`) or `0000000000 00000 n \n` (19 chars).
            assert!(
                entry.len() == 18 || entry.len() == 19,
                "xref entry {idx} unexpected length {}: {entry:?}",
                entry.len()
            );
            let offset: usize = entry[0..10].parse().unwrap();
            let flag = entry.as_bytes()[17];
            if idx == 0 {
                assert_eq!(flag, b'f');
            } else {
                assert_eq!(flag, b'n');
                let expected_prefix = format!("{idx} 0 obj");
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

        // Count `/Type /Page` entries while excluding `/Type /Pages`.
        let page_count = text
            .match_indices("/Type /Page")
            .filter(|(pos, needle)| {
                text.as_bytes()
                    .get(pos + needle.len())
                    .is_some_and(|&b| b != b's')
            })
            .count();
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
        assert_eq!(pages, 16, "expected 2 markers per A4 page for 32 markers");
        assert_eq!(mediaboxes.len(), pages);

        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("Verify print scale: 50 mm"));
        assert!(text.contains("Print at 100% / Actual Size"));
        assert!(text.contains("CCTag3 #0"));
        assert!(text.contains("CCTag3 #31"));
        assert!(text.contains("0.72 G")); // center cross stroke
        assert!(text.contains("0.55 G")); // crop marks stroke
        assert!(text.contains("50 mm"));
        assert!(text.contains("/BaseFont /Helvetica"));
        assert!(text.contains("/BaseFont /Helvetica-Bold"));
        assert!(text.contains("/Title (CCTag3 Printable Marker Sheet)"));
    }

    #[test]
    fn disabling_annotations_omits_optional_elements() {
        let opts = PdfSheetOptions {
            paper: PaperSize::A4,
            outer_radius_mm: 30.0,
            cell_margin_mm: 10.0,
            show_id_label: false,
            add_cross: false,
            crop_marks: false,
            show_ruler: false,
            ..PdfSheetOptions::default()
        };
        let pdf = render_marker_sheet_pdf(&[0, 127], 4, &opts).unwrap();
        let (pages, mediaboxes) = verify_pdf_structure(&pdf);
        assert_eq!(pages, 1);
        assert_eq!(mediaboxes.len(), 1);

        let text = String::from_utf8_lossy(&pdf);
        assert!(!text.contains("Verify print scale: 50 mm"));
        assert!(!text.contains("CCTag4 #0"));
        assert!(!text.contains("CCTag4 #127"));
        assert!(!text.contains("0.72 G")); // center cross stroke
        assert!(!text.contains("0.55 G")); // crop marks stroke
        assert!(text.contains("CCTag4 Sheet"));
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
        assert!(render_marker_sheet_pdf(
            &[0],
            3,
            &PdfSheetOptions {
                outer_radius_mm: f32::INFINITY,
                ..opts.clone()
            }
        )
        .is_err());
        // Negative or non-finite margins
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
        assert!(render_marker_sheet_pdf(
            &[0],
            3,
            &PdfSheetOptions {
                cell_margin_mm: f32::NAN,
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
