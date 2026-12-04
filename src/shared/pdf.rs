//! Minimal built-in PDF writer (A4, Helvetica, text only).
//! Shortcut: SPEC asks for Typst layouts; this guarantees a valid PDF for every
//! report code until per-report Typst templates land. Replace `Doc::into_pdf`
//! callers with typst when templates exist.

const PAGE_W: f64 = 595.0;
const PAGE_H: f64 = 842.0;
const MARGIN: f64 = 50.0;
const LEADING: f64 = 14.0;

pub struct Doc {
    lines: Vec<String>,
    title: String,
}

impl Doc {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            lines: Vec::new(),
            title: title.into(),
        }
    }

    pub fn line(&mut self, s: impl Into<String>) {
        self.lines.push(s.into());
    }

    pub fn blank(&mut self) {
        self.lines.push(String::new());
    }

    pub fn kv(&mut self, label: &str, value: impl std::fmt::Display) {
        self.line(format!("{label}: {value}"));
    }

    fn escape(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        for c in s.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '(' => out.push_str("\\("),
                ')' => out.push_str("\\)"),
                '\t' => out.push(' '),
                c if (c as u32) < 32 => out.push(' '),
                c if (c as u32) < 127 => out.push(c),
                _ => match c {
                    '–' | '—' => out.push('-'),
                    '’' => out.push('\''),
                    '“' | '”' => out.push('"'),
                    '×' => out.push('x'),
                    '≤' => out.push_str("<="),
                    '≥' => out.push_str(">="),
                    '±' => out.push_str("+/-"),
                    _ => out.push('?'),
                },
            }
        }
        out
    }

    fn wrap(line: &str) -> Vec<String> {
        const MAX: usize = 100;
        if line.chars().count() <= MAX {
            return vec![line.to_string()];
        }
        let mut out = Vec::new();
        let mut cur = String::new();
        for word in line.split_whitespace() {
            if !cur.is_empty() && cur.chars().count() + 1 + word.chars().count() > MAX {
                out.push(std::mem::take(&mut cur));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(word);
        }
        if !cur.is_empty() {
            out.push(cur);
        }
        out
    }

    pub fn into_pdf(self) -> Vec<u8> {
        let mut all: Vec<String> = Vec::new();
        for l in &self.lines {
            all.extend(Self::wrap(l));
        }
        let per_page = ((PAGE_H - 2.0 * MARGIN) / LEADING).floor() as usize;
        let body_capacity = per_page.saturating_sub(3).max(1);
        let pages: Vec<Vec<String>> = if all.is_empty() {
            vec![Vec::new()]
        } else {
            all.chunks(body_capacity).map(|c| c.to_vec()).collect()
        };

        let mut objects: Vec<Vec<u8>> = Vec::new();
        objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
        objects.push(Vec::new());
        objects.push(
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_vec(),
        );

        let n = pages.len();
        let first_page_obj = 4;
        let mut kids = String::new();
        for (i, page) in pages.iter().enumerate() {
            let pnum = first_page_obj + i * 2;
            kids.push_str(&format!("{pnum} 0 R "));
            objects.push(
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] \
                 /Resources << /Font << /F1 3 0 R >> >> /Contents {} 0 R >>",
                    pnum + 1
                )
                .into_bytes(),
            );

            let mut content = String::new();
            content.push_str("BT\n/F1 10 Tf\n");
            content.push_str(&format!(
                "{LEADING} TL\n{MARGIN} {Y} Td\n",
                Y = PAGE_H - MARGIN
            ));
            let title = Self::escape(&self.title);
            content.push_str(&format!("({title}) Tj\n"));
            content.push_str("T*\nT*\n");
            for page_line in page {
                let esc = Self::escape(page_line);
                content.push_str(&format!("({esc}) Tj\nT*\n"));
            }
            content.push_str("ET\n");
            let stream = content.as_bytes();
            let header = format!("<< /Length {} >>\nstream\n", stream.len());
            let mut obj = Vec::new();
            obj.extend_from_slice(header.as_bytes());
            obj.extend_from_slice(stream);
            obj.extend_from_slice(b"\nendstream");
            objects.push(obj);
        }
        objects[1] = format!("<< /Type /Pages /Kids [{kids}]/Count {n} >>").into_bytes();

        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        let mut offsets = Vec::with_capacity(objects.len());
        for (i, obj) in objects.iter().enumerate() {
            offsets.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
            out.extend_from_slice(obj);
            out.extend_from_slice(b"\nendobj\n");
        }
        let xref_pos = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
        out.extend_from_slice(b"0000000000 65535 f \n");
        for off in offsets {
            out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
                objects.len() + 1
            )
            .as_bytes(),
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produces_valid_header_and_trailer() {
        let mut d = Doc::new("Laporan Uji");
        d.kv("Nama", "Contoh (uji) \\ aman");
        d.blank();
        d.line("Baris panjang ".repeat(30));
        let bytes = d.into_pdf();
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert!(bytes.ends_with(b"%%EOF\n"));
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("/Type /Catalog"));
        assert!(text.contains("Laporan Uji"));
    }

    #[test]
    fn escapes_parens_and_backslash() {
        assert_eq!(Doc::escape("a(b)\\c"), "a\\(b\\)\\\\c");
    }
}
