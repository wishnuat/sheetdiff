//! Key-based diff of two tables. Pure functions.

use crate::table::{pair_columns, Table};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Options {
    /// Key column names (as in the OLD file's headers). Several = composite key.
    pub key: Vec<String>,
    pub ignore_case: bool,
    pub ignore_whitespace: bool,
    /// Numbers whose difference is ≤ this are equal.
    pub tolerance: f64,
    /// Column names (old file) to leave out of the comparison.
    pub ignore_columns: Vec<String>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CellChange {
    /// index into `Diff::columns`
    pub col: usize,
    pub old: String,
    pub new: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct RowChange {
    pub key: String,
    pub a: usize,
    pub b: usize,
    pub cells: Vec<CellChange>,
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    /// compared columns (old file's names), in old-file order
    pub columns: Vec<String>,
    #[serde(skip)]
    pub pairs: Vec<(usize, usize)>,
    pub key_columns: Vec<String>,
    pub only_old_columns: Vec<String>,
    pub only_new_columns: Vec<String>,
    /// row indexes into the NEW table
    pub added: Vec<usize>,
    /// row indexes into the OLD table
    pub removed: Vec<usize>,
    pub changed: Vec<RowChange>,
    pub unchanged: usize,
    pub rows_old: usize,
    pub rows_new: usize,
    /// rows whose key was empty (old, new): not compared
    pub no_key: (usize, usize),
    /// duplicate keys: (key, count in old, count in new)
    pub duplicates: Vec<(String, usize, usize)>,
    /// changes per compared column
    pub column_changes: Vec<usize>,
}

/// Parse a number written as 1234.5, 1,234.5, 1.234,5 or 12%.
pub fn as_number(s: &str) -> Option<f64> {
    let t = s.trim().trim_end_matches('%').replace([' ', '\u{a0}'], "");
    if t.is_empty() {
        return None;
    }
    if let Ok(v) = t.parse::<f64>() {
        return Some(v);
    }
    let (commas, dots) = (t.matches(',').count(), t.matches('.').count());
    let cleaned = match (commas, dots) {
        (c, 0) if c >= 1 && t.split(',').skip(1).all(|g| g.len() == 3) => t.replace(',', ""), // 1,234,567
        (1, 0) => t.replace(',', "."),                                                       // 12,5
        (_, 1) if t.rfind('.') > t.rfind(',') => t.replace(',', ""),                         // 1,234.5
        (1, _) if t.rfind(',') > t.rfind('.') => t.replace('.', "").replace(',', "."),       // 1.234,5
        (0, d) if d > 1 && t.split('.').skip(1).all(|g| g.len() == 3) => t.replace('.', ""), // 1.234.567
        _ => return None,
    };
    cleaned.parse().ok()
}

pub fn norm_text(s: &str, o: &Options) -> String {
    let mut t = if o.ignore_whitespace { s.split_whitespace().collect::<Vec<_>>().join(" ") } else { s.trim().to_string() };
    if o.ignore_case {
        t = t.to_lowercase();
    }
    t
}

pub fn equal(a: &str, b: &str, o: &Options) -> bool {
    if a == b {
        return true;
    }
    if let (Some(x), Some(y)) = (as_number(a), as_number(b)) {
        let eps = 1e-9 * x.abs().max(y.abs()).max(1.0);
        return (x - y).abs() <= o.tolerance.max(0.0) + eps;
    }
    norm_text(a, o) == norm_text(b, o)
}

fn key_of(row: &[String], cols: &[usize], o: &Options) -> Option<String> {
    let parts: Vec<String> = cols.iter().map(|c| norm_text(&row[*c], o)).collect();
    if parts.iter().all(|p| p.is_empty()) {
        return None;
    }
    // numeric keys: "1001" and "1001.0" are the same key
    let parts: Vec<String> = parts.into_iter().map(|p| match as_number(&p) { Some(v) if v.fract() == 0.0 && v.abs() < 1e16 && !p.starts_with('0') => format!("{}", v as i64), _ => p }).collect();
    Some(parts.join(" | "))
}

pub fn compare(a: &Table, b: &Table, o: &Options) -> Result<Diff, String> {
    let pairs_all = pair_columns(a, b);
    let pos = |name: &String| a.headers.iter().position(|h| h == name);
    let key_a: Vec<usize> = o.key.iter().map(|k| pos(k).ok_or(format!("Key column \"{k}\" isn't in the old file"))).collect::<Result<_, _>>()?;
    if key_a.is_empty() {
        return Err("Choose at least one key column.".into());
    }
    let key_b: Vec<usize> = key_a
        .iter()
        .map(|ka| pairs_all.iter().find(|(i, _)| i == ka).map(|(_, j)| *j).ok_or(format!("Key column \"{}\" isn't in the new file", a.headers[*ka])))
        .collect::<Result<_, _>>()?;

    let ignored: Vec<usize> = o.ignore_columns.iter().filter_map(pos).collect();
    let pairs: Vec<(usize, usize)> = pairs_all.iter().copied().filter(|(i, _)| !key_a.contains(i) && !ignored.contains(i)).collect();
    let paired_b: Vec<usize> = pairs_all.iter().map(|p| p.1).collect();

    let index = |t: &Table, cols: &[usize]| -> (HashMap<String, Vec<usize>>, Vec<String>, usize) {
        let mut m: HashMap<String, Vec<usize>> = HashMap::with_capacity(t.rows.len());
        let mut order = Vec::new();
        let mut no_key = 0;
        for (i, r) in t.rows.iter().enumerate() {
            match key_of(r, cols, o) {
                Some(k) => {
                    let e = m.entry(k.clone()).or_default();
                    if e.is_empty() {
                        order.push(k);
                    }
                    e.push(i);
                }
                None => no_key += 1,
            }
        }
        (m, order, no_key)
    };
    let (ia, order_a, nka) = index(a, &key_a);
    let (ib, order_b, nkb) = index(b, &key_b);

    let mut d = Diff {
        columns: pairs.iter().map(|(i, _)| a.headers[*i].clone()).collect(),
        key_columns: key_a.iter().map(|i| a.headers[*i].clone()).collect(),
        only_old_columns: a.headers.iter().enumerate().filter(|(i, _)| !pairs_all.iter().any(|p| p.0 == *i)).map(|(_, h)| h.clone()).collect(),
        only_new_columns: b.headers.iter().enumerate().filter(|(j, _)| !paired_b.contains(j)).map(|(_, h)| h.clone()).collect(),
        rows_old: a.rows.len(),
        rows_new: b.rows.len(),
        no_key: (nka, nkb),
        column_changes: vec![0; pairs.len()],
        pairs: pairs.clone(),
        ..Default::default()
    };

    for k in &order_a {
        let ra = &ia[k];
        match ib.get(k) {
            None => d.removed.extend(ra.iter().copied()),
            Some(rb) => {
                if ra.len() > 1 || rb.len() > 1 {
                    d.duplicates.push((k.clone(), ra.len(), rb.len()));
                }
                let (x, y) = (&a.rows[ra[0]], &b.rows[rb[0]]);
                let cells: Vec<CellChange> = pairs
                    .iter()
                    .enumerate()
                    .filter(|(_, (i, j))| !equal(&x[*i], &y[*j], o))
                    .map(|(n, (i, j))| CellChange { col: n, old: x[*i].clone(), new: y[*j].clone() })
                    .collect();
                if cells.is_empty() {
                    d.unchanged += 1;
                } else {
                    for c in &cells {
                        d.column_changes[c.col] += 1;
                    }
                    d.changed.push(RowChange { key: k.clone(), a: ra[0], b: rb[0], cells });
                }
            }
        }
    }
    for k in &order_b {
        if !ia.contains_key(k) {
            d.added.extend(ib[k].iter().copied());
        } else if ib[k].len() > 1 && !d.duplicates.iter().any(|x| &x.0 == k) {
            d.duplicates.push((k.clone(), ia[k].len(), ib[k].len()));
        }
    }
    Ok(d)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::build;

    fn t(rows: &[&[&str]]) -> Table {
        build(rows.iter().map(|r| r.iter().map(|s| s.to_string()).collect()).collect(), Some(0))
    }

    fn opts(key: &str) -> Options {
        Options { key: vec![key.into()], ..Default::default() }
    }

    #[test]
    fn numbers_in_any_format() {
        for (a, b) in [("1", "1.0"), ("1,234", "1234"), ("1.234,5", "1234.5"), ("1,234.50", "1234.5"), ("12,5", "12.5"), (" 7 ", "7"), ("1.234.567", "1234567")] {
            assert!(equal(a, b, &Options::default()), "{a} vs {b}");
        }
        assert!(!equal("10", "10.5", &Options::default()));
        assert!(equal("10", "10.4", &Options { tolerance: 0.5, ..Default::default() }));
    }

    #[test]
    fn reordered_rows_are_not_changes() {
        let a = t(&[&["ID", "Price"], &["1", "10"], &["2", "20"], &["3", "30"]]);
        let b = t(&[&["ID", "Price"], &["3", "30"], &["1", "10"], &["2", "20"]]);
        let d = compare(&a, &b, &opts("ID")).unwrap();
        assert_eq!((d.changed.len(), d.added.len(), d.removed.len(), d.unchanged), (0, 0, 0, 3));
    }

    #[test]
    fn added_removed_changed_with_cells() {
        let a = t(&[&["ID", "Name", "Price", "Status"], &["1", "Bolt", "10", "Active"], &["2", "Nut", "5", "Active"], &["3", "Gear", "40", "Active"]]);
        let b = t(&[&["Status", "ID", "Price", "Name"], &["Active", "1", "10.00", "Bolt"], &["Retired", "3", "42", "Gear"], &["Active", "4", "7", "Washer"]]);
        let d = compare(&a, &b, &opts("ID")).unwrap();
        assert_eq!(d.removed, vec![1], "ID 2 removed");
        assert_eq!(d.added, vec![2], "ID 4 added");
        assert_eq!(d.unchanged, 1, "ID 1 unchanged (10 vs 10.00, column order differs)");
        assert_eq!(d.changed.len(), 1);
        let ch = &d.changed[0];
        assert_eq!(ch.key, "3");
        let named: Vec<(String, String, String)> = ch.cells.iter().map(|c| (d.columns[c.col].clone(), c.old.clone(), c.new.clone())).collect();
        assert_eq!(named, vec![("Price".into(), "40".into(), "42".into()), ("Status".into(), "Active".into(), "Retired".into())]);
        assert_eq!(d.column_changes, vec![0, 1, 1], "Name, Price, Status");
    }

    #[test]
    fn options_case_whitespace_ignored_columns() {
        let a = t(&[&["ID", "City", "Updated"], &["1", "New  York", "2025-01-01"]]);
        let b = t(&[&["ID", "City", "Updated"], &["1", "new york", "2026-02-02"]]);
        let strict = compare(&a, &b, &opts("ID")).unwrap();
        assert_eq!(strict.changed[0].cells.len(), 2);
        let relaxed = compare(&a, &b, &Options { key: vec!["ID".into()], ignore_case: true, ignore_whitespace: true, ignore_columns: vec!["Updated".into()], ..Default::default() }).unwrap();
        assert_eq!(relaxed.unchanged, 1);
    }

    #[test]
    fn composite_keys_duplicates_and_empty_keys() {
        let a = t(&[&["Site", "Unit", "Hours"], &["A", "1", "5"], &["B", "1", "6"], &["A", "1", "7"], &["", "", "9"]]);
        let b = t(&[&["Site", "Unit", "Hours"], &["A", "1", "5"], &["B", "1", "8"]]);
        let d = compare(&a, &b, &Options { key: vec!["Site".into(), "Unit".into()], ..Default::default() }).unwrap();
        assert_eq!(d.duplicates, vec![("A | 1".to_string(), 2, 1)]);
        assert_eq!(d.no_key, (1, 0));
        assert_eq!(d.changed.len(), 1, "B|1 hours changed");
        assert_eq!(d.unchanged, 1);
    }

    #[test]
    fn numeric_keys_match_across_formats_but_keep_leading_zeros() {
        let a = t(&[&["Code", "v"], &["1001", "x"], &["007", "y"]]);
        let b = t(&[&["Code", "v"], &["1001.0", "x"], &["7", "y"]]);
        let d = compare(&a, &b, &opts("Code")).unwrap();
        assert_eq!(d.unchanged, 1, "1001 == 1001.0");
        assert_eq!((d.added.len(), d.removed.len()), (1, 1), "007 and 7 are different codes");
    }

    #[test]
    fn columns_only_in_one_file() {
        let a = t(&[&["ID", "Old"], &["1", "x"]]);
        let b = t(&[&["ID", "New"], &["1", "y"]]);
        let d = compare(&a, &b, &opts("ID")).unwrap();
        assert_eq!((d.only_old_columns.clone(), d.only_new_columns.clone()), (vec!["Old".to_string()], vec!["New".to_string()]));
        assert_eq!(d.unchanged, 1);
    }

    #[test]
    fn errors_are_explained() {
        let a = t(&[&["ID"], &["1"]]);
        let b = t(&[&["Other"], &["1"]]);
        assert!(compare(&a, &b, &opts("ID")).unwrap_err().contains("isn't in the new file"));
        assert!(compare(&a, &a, &Options::default()).unwrap_err().contains("key column"));
    }
}
