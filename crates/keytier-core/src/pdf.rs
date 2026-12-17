//! A small, dependency-free PDF 1.7 writer: text in the standard 14 fonts,
//! lines and filled rectangles, multiple pages and custom document info.
//! Enough for receipts and pinning charts, nothing more.

use std::fmt::Write as _;

/// US Letter width in points.
pub const LETTER_W: f64 = 612.0;
/// US Letter height in points.
pub const LETTER_H: f64 = 792.0;

/// Standard fonts used by Keytier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Font {
    Regular,
    Bold,
    Mono,
}

impl Font {
    fn res(self) -> &'static str {
        match self {
            Font::Regular => "F1",
            Font::Bold => "F2",
            Font::Mono => "F3",
        }
    }
}

// Helvetica and Helvetica-Bold advance widths (1/1000 em) for ASCII 32..=126.
const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556,
    556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334,
    260, 334, 584,
];
const HELV_BOLD: [u16; 95] = [
    278, 333, 474, 556, 556, 889, 722, 238, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 333, 333, 584, 584, 584, 611, 975, 722, 722, 722, 722, 667, 611, 778, 722, 278, 556, 722, 611, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 333, 278, 333, 584, 556, 333, 556, 611, 556, 611,
    556, 333, 611, 611, 278, 278, 556, 278, 889, 611, 611, 611, 611, 389, 556, 333, 611, 556, 778, 556, 556, 500, 389,
    280, 389, 584,
];

/// Width of `s` in points at `size`.
pub fn text_width(s: &str, font: Font, size: f64) -> f64 {
    let units: u32 = s
        .chars()
        .map(|c| match font {
            Font::Mono => 600,
            _ => {
                let table = if font == Font::Bold { &HELV_BOLD } else { &HELV };
                let i = c as u32;
                if (32..=126).contains(&i) { u32::from(table[(i - 32) as usize]) } else { 556 }
            }
        })
        .sum();
    f64::from(units) * size / 1000.0
}

/// Greedy word wrap to `max` points.
pub fn wrap(s: &str, font: Font, size: f64, max: f64) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if text_width(&candidate, font, size) > max && !line.is_empty() {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = candidate;
            }
        }
        lines.push(line);
    }
    lines
}

/// Encode text as a PDF literal string in WinAnsiEncoding.
fn literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('(');
    for c in s.chars() {
        let b: u32 = match c {
            '(' | ')' | '\\' => {
                out.push('\\');
                c as u32
            }
            '\u{2013}' => 0x96,
            '\u{2014}' => 0x97,
            '\u{2022}' => 0x95,
            '\u{2018}' => 0x91,
            '\u{2019}' => 0x92,
            '\u{201C}' => 0x93,
            '\u{201D}' => 0x94,
            '\u{2026}' => 0x85,
            '\u{00B7}' => 0xB7,
            c if (c as u32) < 0x20 => 0x20,
            c if (c as u32) < 0x7F => c as u32,
            c if (0xA0..=0xFF).contains(&(c as u32)) => c as u32,
            _ => '?' as u32,
        };
        if b < 0x80 {
            out.push(char::from_u32(b).unwrap_or('?'));
        } else {
            let _ = write!(out, "\\{b:03o}");
        }
    }
    out.push(')');
    out
}

/// Document-info strings: plain ASCII as a literal, anything else as
/// UTF-16BE with a byte-order mark (PDF text string encoding).
fn info_string(s: &str) -> String {
    if s.chars().all(|c| (' '..='~').contains(&c)) {
        return literal(s);
    }
    let mut out = String::from("<FEFF");
    for unit in s.encode_utf16() {
        let _ = write!(out, "{unit:04X}");
    }
    out.push('>');
    out
}

/// RGB colour in 0..=1.
pub type Rgb = (f64, f64, f64);

/// One page's drawing operations. Coordinates are from the top-left corner.
#[derive(Debug, Default, Clone)]
pub struct Page {
    ops: String,
}

impl Page {
    /// Draw text with its baseline at `y` points from the top.
    pub fn text(&mut self, x: f64, y: f64, size: f64, font: Font, color: Rgb, s: &str) {
        let _ = writeln!(
            self.ops,
            "BT {:.3} {:.3} {:.3} rg /{} {size:.2} Tf {x:.2} {:.2} Td {} Tj ET",
            color.0,
            color.1,
            color.2,
            font.res(),
            LETTER_H - y,
            literal(s)
        );
    }

    /// Right-aligned text ending at `x`.
    pub fn text_right(&mut self, x: f64, y: f64, size: f64, font: Font, color: Rgb, s: &str) {
        let w = text_width(s, font, size);
        self.text(x - w, y, size, font, color, s);
    }

    /// Filled rectangle; `y` is the top edge.
    pub fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: Rgb) {
        let _ = writeln!(
            self.ops,
            "{:.3} {:.3} {:.3} rg {x:.2} {:.2} {w:.2} {h:.2} re f",
            color.0,
            color.1,
            color.2,
            LETTER_H - y - h
        );
    }

    /// Stroked rectangle.
    pub fn stroke_rect(&mut self, x: f64, y: f64, w: f64, h: f64, width: f64, color: Rgb) {
        let _ = writeln!(
            self.ops,
            "{:.3} {:.3} {:.3} RG {width:.2} w {x:.2} {:.2} {w:.2} {h:.2} re S",
            color.0,
            color.1,
            color.2,
            LETTER_H - y - h
        );
    }

    /// Straight line.
    pub fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, width: f64, color: Rgb) {
        let _ = writeln!(
            self.ops,
            "{:.3} {:.3} {:.3} RG {width:.2} w {x1:.2} {:.2} m {x2:.2} {:.2} l S",
            color.0,
            color.1,
            color.2,
            LETTER_H - y1,
            LETTER_H - y2
        );
    }
}

/// A document under construction.
#[derive(Debug, Default, Clone)]
pub struct Document {
    pub pages: Vec<Page>,
    info: Vec<(String, String)>,
}

impl Document {
    /// New empty document.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add an entry to the document information dictionary.
    pub fn info(&mut self, key: &str, value: &str) {
        let key: String = key.chars().filter(char::is_ascii_alphanumeric).collect();
        self.info.push((key, value.to_string()));
    }

    /// Append a page and return it for drawing.
    pub fn page(&mut self) -> &mut Page {
        self.pages.push(Page::default());
        self.pages.last_mut().expect("pushed")
    }

    /// Serialise to bytes.
    pub fn finish(&self) -> Vec<u8> {
        let mut objs: Vec<String> = Vec::new();
        // 1 catalog, 2 pages, 3-5 fonts, 6 info, then (content, page) pairs.
        let n = self.pages.len().max(1);
        let page_ids: Vec<usize> = (0..n).map(|i| 9 + i * 2).collect();
        objs.push("<< /Type /Catalog /Pages 2 0 R >>".into());
        objs.push(format!(
            "<< /Type /Pages /Kids [{}] /Count {n} >>",
            page_ids.iter().map(|i| format!("{i} 0 R")).collect::<Vec<_>>().join(" ")
        ));
        objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".into());
        objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".into());
        objs.push("<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>".into());
        let mut info = String::from("<< /Producer (Keytier)");
        for (k, v) in &self.info {
            let _ = write!(info, " /{k} {}", info_string(v));
        }
        info.push_str(" >>");
        objs.push(info);
        objs.push("<< /F1 3 0 R /F2 4 0 R /F3 5 0 R >>".into()); // 7: font resources
        let empty = Page::default();
        for (i, page_id) in page_ids.iter().enumerate() {
            let page = self.pages.get(i).unwrap_or(&empty);
            objs.push(format!("<< /Length {} >>\nstream\n{}endstream", page.ops.len(), page.ops));
            objs.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {LETTER_W} {LETTER_H}] /Resources << /Font 7 0 R >> /Contents {} 0 R >>",
                page_id - 1
            ));
        }
        let mut out: Vec<u8> = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets = Vec::with_capacity(objs.len());
        for (i, o) in objs.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
        }
        let xref = out.len();
        let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", objs.len() + 1);
        for off in offsets {
            let _ = writeln!(tail, "{off:010} 00000 n ");
        }
        let _ =
            write!(tail, "trailer\n<< /Size {} /Root 1 0 R /Info 6 0 R >>\nstartxref\n{xref}\n%%EOF\n", objs.len() + 1);
        out.extend_from_slice(tail.as_bytes());
        out
    }
}

/// Read back a document-info value written by [`Document::info`] (only for
/// values made of characters that need no escaping, e.g. base64).
pub fn read_info(pdf: &[u8], key: &str) -> Option<String> {
    let needle = format!("/{key} (");
    let text = String::from_utf8_lossy(pdf);
    let start = text.rfind(&needle)? + needle.len();
    let end = text[start..].find(')')? + start;
    Some(text[start..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_wellformed_file() {
        let mut d = Document::new();
        d.info("Title", "Test (1)");
        d.info("KeytierPayload", "eyJhIjoxfQ==");
        let p = d.page();
        p.text(72.0, 72.0, 12.0, Font::Bold, (0.0, 0.0, 0.0), "Hello – (world) · café");
        p.fill_rect(72.0, 100.0, 100.0, 20.0, (0.9, 0.9, 0.9));
        p.line(72.0, 130.0, 300.0, 130.0, 1.0, (0.0, 0.0, 0.0));
        d.page().text(72.0, 72.0, 10.0, Font::Mono, (0.0, 0.0, 0.0), "page 2");
        let bytes = d.finish();
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.starts_with("%PDF-1.7"));
        assert!(s.contains("/Count 2"));
        assert!(s.trim_end().ends_with("%%EOF"));
        // xref offsets point at objects
        let xref_at: usize = s.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(bytes[xref_at..].starts_with(b"xref"));
        assert_eq!(read_info(&bytes, "KeytierPayload").as_deref(), Some("eyJhIjoxfQ=="));
        assert!(s.contains("\\(world\\)"));
    }

    #[test]
    fn wraps_text() {
        let lines = wrap("the quick brown fox jumps over the lazy dog", Font::Regular, 12.0, 100.0);
        assert!(lines.len() > 2);
        assert!(lines.iter().all(|l| text_width(l, Font::Regular, 12.0) <= 100.0 || !l.contains(' ')));
    }
}
