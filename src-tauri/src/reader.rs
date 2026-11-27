//! Read xlsx/xlsm/xlsb/xls/ods (calamine) and csv/tsv/txt into a grid of strings.

use calamine::{open_workbook_auto, Data, Reader};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct SheetInfo {
    pub name: String,
    pub rows: usize,
    pub cols: usize,
}

pub fn is_csv(path: &Path) -> bool {
    matches!(path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("csv" | "tsv" | "txt"))
}

/// Excel serial date → "YYYY-MM-DD" (or with "HH:MM" when there's a time part).
pub fn excel_date(serial: f64) -> String {
    let days = serial.floor() as i64;
    let secs = ((serial - serial.floor()) * 86_400.0).round() as i64;
    // days since 1899-12-30 → civil date (Howard Hinnant's algorithm)
    let z = days - 25_569 + 719_468; // to days since 0000-03-01, via 1970-01-01
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    if secs == 0 {
        format!("{y:04}-{m:02}-{d:02}")
    } else {
        format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", secs / 3600, (secs % 3600) / 60)
    }
}

pub fn cell(d: &Data) -> String {
    match d {
        Data::Empty => String::new(),
        Data::String(s) => s.clone(),
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e16 => format!("{}", *f as i64),
        Data::Float(f) => {
            let s = format!("{f}");
            s
        }
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => if *b { "TRUE".into() } else { "FALSE".into() },
        Data::DateTime(dt) => excel_date(dt.as_f64()),
        Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
        Data::Error(e) => format!("#{e:?}"),
    }
}

pub fn sheets(path: &Path) -> Result<Vec<SheetInfo>, String> {
    if is_csv(path) {
        let raw = read_csv(path)?;
        return Ok(vec![SheetInfo { name: "CSV".into(), rows: raw.len(), cols: raw.iter().map(|r| r.len()).max().unwrap_or(0) }]);
    }
    let mut wb = open_workbook_auto(path).map_err(|e| friendly(&e.to_string()))?;
    let names = wb.sheet_names();
    let mut out = Vec::new();
    for n in names {
        if let Ok(r) = wb.worksheet_range(&n) {
            let (h, w) = r.get_size();
            out.push(SheetInfo { name: n, rows: h, cols: w });
        }
    }
    Ok(out)
}

pub fn read_raw(path: &Path, sheet: &str) -> Result<Vec<Vec<String>>, String> {
    if is_csv(path) {
        return read_csv(path);
    }
    let mut wb = open_workbook_auto(path).map_err(|e| friendly(&e.to_string()))?;
    let r = wb.worksheet_range(sheet).map_err(|e| e.to_string())?;
    Ok(r.rows().map(|row| row.iter().map(cell).collect()).collect())
}

fn friendly(e: &str) -> String {
    let l = e.to_lowercase();
    if l.contains("password") || l.contains("encrypt") {
        "This file is password-protected. Open it in Excel, remove the password, and try again.".into()
    } else {
        format!("Couldn't read this file: {e}")
    }
}

// ---------------------------------------------------------------- CSV

pub fn decode(bytes: &[u8]) -> String {
    fn utf16(b: &[u8], le: bool) -> String {
        let u: Vec<u16> = b.chunks_exact(2).map(|c| if le { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) }).collect();
        String::from_utf16_lossy(&u)
    }
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, true),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, false),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => match std::str::from_utf8(bytes) {
            Ok(s) => s.to_string(),
            // not UTF-8: most likely Windows-1252 from Excel's "CSV" export
            Err(_) => bytes.iter().map(|&b| b as char).collect(),
        },
    }
}

/// The delimiter that splits the first lines most consistently.
pub fn sniff_delimiter(text: &str) -> char {
    let lines: Vec<&str> = text.lines().take(10).filter(|l| !l.trim().is_empty()).collect();
    let mut best = (',', 0usize);
    for d in [',', ';', '\t', '|'] {
        let counts: Vec<usize> = lines.iter().map(|l| parse_csv(l, d).first().map(|r| r.len()).unwrap_or(0)).collect();
        let first = counts.first().copied().unwrap_or(0);
        let consistent = counts.iter().filter(|c| **c == first).count();
        let score = if first > 1 { consistent * 100 + first } else { 0 };
        if score > best.1 {
            best = (d, score);
        }
    }
    best.0
}

/// RFC 4180-style parser: quoted fields, doubled quotes, newlines inside quotes.
pub fn parse_csv(text: &str, delim: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => quoted = false,
                _ => field.push(c),
            }
            continue;
        }
        match c {
            '"' if field.is_empty() => quoted = true,
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            c if c == delim => row.push(std::mem::take(&mut field)),
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

pub fn read_csv(path: &Path) -> Result<Vec<Vec<String>>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let text = decode(&bytes);
    let ext_tab = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("tsv"));
    let d = if ext_tab { '\t' } else { sniff_delimiter(&text) };
    Ok(parse_csv(&text, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn excel_dates() {
        assert_eq!(excel_date(45658.0), "2025-01-01");
        assert_eq!(excel_date(1.0), "1899-12-31");
        assert_eq!(excel_date(45658.5), "2025-01-01 12:00");
    }

    #[test]
    fn csv_quotes_newlines_and_delimiters() {
        let t = "id;name;note\n1;\"Doe; Jane\";\"line1\nline2\"\n2;Bob;\"say \"\"hi\"\"\"\n";
        assert_eq!(sniff_delimiter(t), ';');
        let rows = parse_csv(t, ';');
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[1], vec!["1", "Doe; Jane", "line1\nline2"]);
        assert_eq!(rows[2][2], "say \"hi\"");
    }

    #[test]
    fn decodes_utf16_and_cp1252() {
        let mut b = vec![0xFF, 0xFE];
        for u in "a,b".encode_utf16() {
            b.extend(u.to_le_bytes());
        }
        assert_eq!(decode(&b), "a,b");
        assert_eq!(decode(&[0x63, 0x61, 0x66, 0xE9]), "café");
    }
}
