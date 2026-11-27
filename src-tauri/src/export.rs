//! Colour-coded Excel report: Summary, Changed, Added, Removed.

use crate::diff::Diff;
use crate::table::Table;
use rust_xlsxwriter::{Color, Format, FormatBorder, Note, Workbook};
use std::path::Path;

pub struct Names<'a> {
    pub old_file: &'a str,
    pub new_file: &'a str,
}

pub fn write(path: &Path, a: &Table, b: &Table, d: &Diff, n: &Names) -> Result<(), String> {
    let e = |x: rust_xlsxwriter::XlsxError| x.to_string();
    let mut wb = Workbook::new();
    let head = Format::new().set_bold().set_background_color(Color::RGB(0x1F2937)).set_font_color(Color::White).set_border_bottom(FormatBorder::Thin);
    let changed = Format::new().set_background_color(Color::RGB(0xFEF08A)).set_bold();
    let added = Format::new().set_background_color(Color::RGB(0xDCFCE7));
    let removed = Format::new().set_background_color(Color::RGB(0xFEE2E2)).set_font_strikethrough();
    let bold = Format::new().set_bold();
    let title = Format::new().set_bold().set_font_size(16);

    // ---- Summary
    {
        let ws = wb.add_worksheet().set_name("Summary").map_err(e)?;
        ws.write_string_with_format(0, 0, "Sheetdiff report", &title).map_err(e)?;
        let rows: Vec<(&str, String)> = vec![
            ("Old file", n.old_file.to_string()),
            ("New file", n.new_file.to_string()),
            ("Matched by", d.key_columns.join(" + ")),
            ("Rows in old / new", format!("{} / {}", d.rows_old, d.rows_new)),
            ("Changed rows", d.changed.len().to_string()),
            ("Added rows", d.added.len().to_string()),
            ("Removed rows", d.removed.len().to_string()),
            ("Unchanged rows", d.unchanged.to_string()),
            ("Columns only in old", d.only_old_columns.join(", ")),
            ("Columns only in new", d.only_new_columns.join(", ")),
            ("Duplicate keys", d.duplicates.len().to_string()),
        ];
        for (i, (k, v)) in rows.iter().enumerate() {
            ws.write_string_with_format(i as u32 + 2, 0, *k, &bold).map_err(e)?;
            ws.write_string(i as u32 + 2, 1, v).map_err(e)?;
        }
        let r0 = rows.len() as u32 + 4;
        ws.write_string_with_format(r0, 0, "Changes per column", &bold).map_err(e)?;
        let mut per: Vec<(usize, &String)> = d.column_changes.iter().copied().zip(d.columns.iter()).filter(|(c, _)| *c > 0).collect();
        per.sort_by(|x, y| y.0.cmp(&x.0));
        for (i, (c, name)) in per.iter().enumerate() {
            ws.write_string(r0 + 1 + i as u32, 0, name.as_str()).map_err(e)?;
            ws.write_number(r0 + 1 + i as u32, 1, *c as f64).map_err(e)?;
        }
        ws.set_column_width(0, 24).map_err(e)?;
        ws.set_column_width(1, 60).map_err(e)?;
    }

    // ---- Changed: key + every compared column (new values); changed cells highlighted, old value in a note
    {
        let ws = wb.add_worksheet().set_name("Changed").map_err(e)?;
        let mut col = 0u16;
        for k in &d.key_columns {
            ws.write_string_with_format(0, col, k, &head).map_err(e)?;
            col += 1;
        }
        let first_data = col;
        for c in &d.columns {
            ws.write_string_with_format(0, col, c, &head).map_err(e)?;
            col += 1;
        }
        let key_idx_b: Vec<usize> = d.key_columns.iter().filter_map(|k| b.headers.iter().position(|h| crate::table::norm_header(h) == crate::table::norm_header(k))).collect();
        for (r, ch) in d.changed.iter().enumerate() {
            let row = r as u32 + 1;
            let brow = &b.rows[ch.b];
            for (i, ki) in key_idx_b.iter().enumerate() {
                ws.write_string_with_format(row, i as u16, &brow[*ki], &bold).map_err(e)?;
            }
            for (ci, (_, j)) in d.pairs.iter().enumerate() {
                let cc = first_data + ci as u16;
                if let Some(cell) = ch.cells.iter().find(|c| c.col == ci) {
                    ws.write_string_with_format(row, cc, &cell.new, &changed).map_err(e)?;
                    ws.insert_note(row, cc, &Note::new(format!("Was: {}", if cell.old.is_empty() { "(empty)" } else { &cell.old })).set_author("Sheetdiff")).map_err(e)?;
                } else {
                    ws.write_string(row, cc, &brow[*j]).map_err(e)?;
                }
            }
        }
        ws.set_freeze_panes(1, first_data).map_err(e)?;
        if !d.changed.is_empty() {
            ws.autofilter(0, 0, d.changed.len() as u32, col.saturating_sub(1)).map_err(e)?;
        }
    }

    // ---- Added / Removed: full rows from the file they exist in
    for (name, t, idx, fmt) in [("Added", b, &d.added, &added), ("Removed", a, &d.removed, &removed)] {
        let ws = wb.add_worksheet().set_name(name).map_err(e)?;
        for (c, h) in t.headers.iter().enumerate() {
            ws.write_string_with_format(0, c as u16, h, &head).map_err(e)?;
        }
        for (r, i) in idx.iter().enumerate() {
            for (c, v) in t.rows[*i].iter().enumerate() {
                ws.write_string_with_format(r as u32 + 1, c as u16, v, fmt).map_err(e)?;
            }
        }
        ws.set_freeze_panes(1, 0).map_err(e)?;
    }

    wb.save(path).map_err(e)
}
