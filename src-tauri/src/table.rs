//! A loaded table plus detection: header row, column names, key candidates, column pairing.

use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default)]
pub struct Table {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// 0-based index of the header row in the original sheet
    pub header_row: usize,
}

fn is_texty(s: &str) -> bool {
    let t = s.trim();
    !t.is_empty() && t.chars().any(|c| c.is_alphabetic()) && t.parse::<f64>().is_err()
}

/// First row in the top 30 that is mostly text with ≥ 2 filled cells.
pub fn detect_header(raw: &[Vec<String>]) -> usize {
    raw.iter()
        .take(30)
        .position(|r| {
            let filled = r.iter().filter(|c| !c.trim().is_empty()).count();
            let texty = r.iter().filter(|c| is_texty(c)).count();
            texty >= 2 && texty * 10 >= filled * 6
        })
        .unwrap_or(0)
}

pub fn col_letter(mut c: usize) -> String {
    let mut s = Vec::new();
    c += 1;
    while c > 0 {
        s.push(b'A' + ((c - 1) % 26) as u8);
        c = (c - 1) / 26;
    }
    s.reverse();
    String::from_utf8(s).unwrap()
}

/// Normalised header for matching: lower case, only letters/digits.
pub fn norm_header(s: &str) -> String {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

pub fn build(raw: Vec<Vec<String>>, header_row: Option<usize>) -> Table {
    let hr = header_row.unwrap_or_else(|| detect_header(&raw)).min(raw.len().saturating_sub(1));
    let width = raw.iter().skip(hr).map(|r| r.len()).max().unwrap_or(0);
    let mut seen: HashMap<String, usize> = HashMap::new();
    let headers: Vec<String> = (0..width)
        .map(|i| {
            let h = raw.get(hr).and_then(|r| r.get(i)).map(|s| s.trim().replace('\n', " ")).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("Column {}", col_letter(i)));
            let n = seen.entry(h.to_lowercase()).or_insert(0);
            *n += 1;
            if *n > 1 { format!("{h} ({n})") } else { h }
        })
        .collect();
    let rows: Vec<Vec<String>> = raw
        .into_iter()
        .skip(hr + 1)
        .filter(|r| r.iter().any(|c| !c.trim().is_empty())) // drop blank rows
        .map(|mut r| {
            r.resize(width, String::new());
            r
        })
        .collect();
    Table { headers, rows, header_row: hr }
}

/// Columns of A paired with columns of B by normalised header name: (a_idx, b_idx).
pub fn pair_columns(a: &Table, b: &Table) -> Vec<(usize, usize)> {
    let bmap: HashMap<String, usize> = b.headers.iter().enumerate().map(|(i, h)| (norm_header(h), i)).collect();
    a.headers.iter().enumerate().filter_map(|(i, h)| bmap.get(&norm_header(h)).map(|j| (i, *j))).collect()
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct KeyCandidate {
    pub column: String,
    /// distinct non-empty values / rows, the lower of the two files (1.0 = perfectly unique)
    pub uniqueness: f32,
    pub empty: usize,
    pub score: f32,
}

const KEY_WORDS: &[&str] = &["id", "key", "code", "kode", "no", "number", "nomor", "nr", "imei", "sku", "serial", "nik", "nip", "email", "uuid", "ref", "plate", "nopol", "account", "invoice"];

fn uniqueness(t: &Table, col: usize) -> (f32, usize) {
    let mut set = HashSet::new();
    let mut empty = 0;
    for r in &t.rows {
        let v = r[col].trim();
        if v.is_empty() {
            empty += 1;
        } else {
            set.insert(v.to_lowercase());
        }
    }
    (if t.rows.is_empty() { 0.0 } else { set.len() as f32 / t.rows.len() as f32 }, empty)
}

pub fn key_candidates(a: &Table, b: &Table) -> Vec<KeyCandidate> {
    let mut out: Vec<KeyCandidate> = pair_columns(a, b)
        .into_iter()
        .map(|(i, j)| {
            let (ua, ea) = uniqueness(a, i);
            let (ub, eb) = uniqueness(b, j);
            let name = &a.headers[i];
            let n = norm_header(name);
            let words: Vec<String> = name.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect();
            let bonus = if words.iter().any(|w| KEY_WORDS.contains(&w.as_str())) || KEY_WORDS.iter().any(|k| n.ends_with(k) && k.len() >= 3) { 0.15 } else { 0.0 };
            let position = if i == 0 { 0.03 } else { 0.0 };
            let u = ua.min(ub);
            KeyCandidate { column: name.clone(), uniqueness: u, empty: ea + eb, score: u + bonus + position - (ea + eb) as f32 * 0.01 }
        })
        .collect();
    out.sort_by(|x, y| y.score.partial_cmp(&x.score).unwrap_or(std::cmp::Ordering::Equal));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(rows: &[&[&str]]) -> Vec<Vec<String>> {
        rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect()
    }

    #[test]
    fn skips_title_rows_and_names_blank_headers() {
        let t = build(raw(&[&["MONTHLY REPORT", "", ""], &["", "", ""], &["Unit ID", "", "Status"], &["DT-1", "5", "OK"], &["", "", ""], &["DT-2", "7", "Down"]]), None);
        assert_eq!(t.header_row, 2);
        assert_eq!(t.headers, ["Unit ID", "Column B", "Status"]);
        assert_eq!(t.rows.len(), 2, "blank rows dropped");
    }

    #[test]
    fn duplicate_headers_are_made_unique() {
        let t = build(raw(&[&["Name", "Phone", "Phone"], &["a", "1", "2"]]), None);
        assert_eq!(t.headers, ["Name", "Phone", "Phone (2)"]);
    }

    #[test]
    fn pairs_columns_by_normalised_name() {
        let a = build(raw(&[&["Unit ID", "Price (USD)", "Old col"], &["1", "2", "3"]]), None);
        let b = build(raw(&[&["price_usd", "unit id", "New col"], &["2", "1", "4"]]), None);
        assert_eq!(pair_columns(&a, &b), vec![(0, 1), (1, 0)]);
    }

    #[test]
    fn suggests_the_unique_id_like_column() {
        let a = build(raw(&[&["Name", "Device IMEI", "Site"], &["Ann", "356938035643809", "A"], &["Bob", "356938035643817", "A"], &["Ann", "356938035643825", "B"]]), None);
        let b = a.clone();
        let k = key_candidates(&a, &b);
        assert_eq!(k[0].column, "Device IMEI");
        assert!((k[0].uniqueness - 1.0).abs() < 1e-6);
        assert!(k.iter().find(|c| c.column == "Site").unwrap().uniqueness < 1.0);
    }
}
