//! Real files end to end: write two .xlsx files, read them, compare, export the report, read the report back.

use calamine::{open_workbook_auto, Reader};
use rust_xlsxwriter::Workbook;
use sheetdiff_lib::{diff, export, reader, table};
use std::path::{Path, PathBuf};

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sheetdiff-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A sheet with a title row, a blank row, then the header (like real exported reports).
fn xlsx(path: &Path, header: &[&str], rows: &[Vec<&str>], numeric_col: Option<usize>) {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet().set_name("Devices").unwrap();
    ws.write_string(0, 0, "DEVICE LIST - NOVEMBER").unwrap();
    for (c, h) in header.iter().enumerate() {
        ws.write_string(2, c as u16, *h).unwrap();
    }
    for (r, row) in rows.iter().enumerate() {
        for (c, v) in row.iter().enumerate() {
            if Some(c) == numeric_col {
                ws.write_number(r as u32 + 3, c as u16, v.parse::<f64>().unwrap()).unwrap();
            } else {
                ws.write_string(r as u32 + 3, c as u16, *v).unwrap();
            }
        }
    }
    wb.save(path).unwrap();
}

#[test]
fn excel_to_report_and_back() {
    let d = dir("rt");
    let (old, new, report) = (d.join("old.xlsx"), d.join("new.xlsx"), d.join("report.xlsx"));
    xlsx(&old, &["IMEI", "Unit", "Site", "Price"], &[
        vec!["356938035643809", "DT-101", "Pit A", "100"],
        vec!["356938035643817", "DT-102", "Pit B", "120"],
        vec!["356938035643825", "DT-103", "Pit A", "90"],
    ], Some(3));
    // new: reordered, one site changed, one price written as text with a thousands separator… same value
    xlsx(&new, &["Unit", "IMEI", "Site", "Price"], &[
        vec!["DT-103", "356938035643825", "Pit A", "90"],
        vec!["DT-101", "356938035643809", "Workshop", "100"],
        vec!["DT-104", "356938035643833", "Pit C", "1,250"],
    ], None);

    let load = |p: &Path| {
        let sheets = reader::sheets(p).unwrap();
        assert_eq!(sheets[0].name, "Devices");
        table::build(reader::read_raw(p, "Devices").unwrap(), None)
    };
    let (a, b) = (load(&old), load(&new));
    assert_eq!(a.header_row, 2, "title row skipped");
    let cands = table::key_candidates(&a, &b);
    assert_eq!(cands[0].column, "IMEI", "IMEI suggested as key");

    let res = diff::compare(&a, &b, &diff::Options { key: vec!["IMEI".into()], ..Default::default() }).unwrap();
    assert_eq!((res.changed.len(), res.added.len(), res.removed.len(), res.unchanged), (1, 1, 1, 1));
    assert_eq!(res.changed[0].cells.len(), 1);
    assert_eq!(res.changed[0].cells[0].new, "Workshop");

    export::write(&report, &a, &b, &res, &export::Names { old_file: "old.xlsx", new_file: "new.xlsx" }).unwrap();
    let mut wb = open_workbook_auto(&report).unwrap();
    assert_eq!(wb.sheet_names(), ["Summary", "Changed", "Added", "Removed"]);
    let changed = wb.worksheet_range("Changed").unwrap();
    let rows: Vec<Vec<String>> = changed.rows().map(|r| r.iter().map(reader::cell).collect()).collect();
    assert_eq!(rows[0][0], "IMEI");
    assert_eq!(rows[1][0], "356938035643809");
    assert!(rows[1].contains(&"Workshop".to_string()));
    let added = wb.worksheet_range("Added").unwrap();
    assert_eq!(reader::cell(added.get((1, 0)).unwrap()), "DT-104");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn csv_against_xlsx() {
    let d = dir("mixed");
    let (old, new) = (d.join("old.csv"), d.join("new.xlsx"));
    std::fs::write(&old, "\u{feff}Code;Name;Qty\n001;Bolt;10\n002;Nut;5\n").unwrap();
    xlsx(&new, &["Code", "Name", "Qty"], &[vec!["001", "Bolt", "12"], vec!["002", "Nut", "5"]], Some(2));
    let a = table::build(reader::read_raw(&old, "CSV").unwrap(), None);
    let b = table::build(reader::read_raw(&new, "Devices").unwrap(), None);
    let res = diff::compare(&a, &b, &diff::Options { key: vec!["Code".into()], ..Default::default() }).unwrap();
    assert_eq!((res.changed.len(), res.unchanged), (1, 1), "Qty 10 → 12, and CSV '5' equals Excel number 5");
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn big_tables_are_fast() {
    let rows = 100_000;
    let mk = |bump: Option<usize>| {
        let mut raw = vec![(0..30).map(|c| format!("Col{c}")).collect::<Vec<_>>()];
        for r in 0..rows {
            raw.push((0..30).map(|c| if c == 0 { r.to_string() } else if c == 5 && bump.is_some_and(|b| r % b == 0) { format!("changed{r}") } else { format!("v{r}-{c}") }).collect());
        }
        table::build(raw, Some(0))
    };
    let (a, b) = (mk(None), mk(Some(100)));
    let t0 = std::time::Instant::now();
    let res = diff::compare(&a, &b, &diff::Options { key: vec!["Col0".into()], ..Default::default() }).unwrap();
    let ms = t0.elapsed().as_millis();
    assert_eq!(res.changed.len(), 1000);
    eprintln!("100k x 30 compared in {ms} ms");
    assert!(ms < 6000, "took {ms} ms (debug build); release is several times faster");
}
