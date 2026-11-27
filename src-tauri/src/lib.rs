pub mod diff;
pub mod export;
pub mod reader;
pub mod table;

use diff::{Diff, Options};
use reader::SheetInfo;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Mutex;
use table::{KeyCandidate, Table};
use tauri::State;

struct Loaded {
    path: PathBuf,
    sheets: Vec<SheetInfo>,
    sheet: String,
    raw: Vec<Vec<String>>,
    table: Table,
}

#[derive(Default)]
struct AppState {
    old: Mutex<Option<Loaded>>,
    new: Mutex<Option<Loaded>>,
    diff: Mutex<Option<Diff>>,
}

impl AppState {
    fn side(&self, side: &str) -> Result<&Mutex<Option<Loaded>>, String> {
        match side {
            "old" => Ok(&self.old),
            "new" => Ok(&self.new),
            _ => Err("unknown side".into()),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileView {
    path: String,
    name: String,
    sheets: Vec<SheetInfo>,
    sheet: String,
    headers: Vec<String>,
    rows: usize,
    header_row: usize,
    /// first rows of the sheet as read (for the header-row picker)
    preview: Vec<Vec<String>>,
}

fn view(l: &Loaded) -> FileView {
    FileView {
        path: l.path.to_string_lossy().into_owned(),
        name: l.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        sheets: l.sheets.clone(),
        sheet: l.sheet.clone(),
        headers: l.table.headers.clone(),
        rows: l.table.rows.len(),
        header_row: l.table.header_row,
        preview: l.raw.iter().take(8).map(|r| r.iter().take(12).cloned().collect()).collect(),
    }
}

#[tauri::command]
async fn open_file(side: String, path: String, sheet: Option<String>, header_row: Option<usize>, state: State<'_, AppState>) -> Result<FileView, String> {
    // default sheet: same name as the other file's sheet, else the biggest one
    let other_sheet = {
        let other = if side == "old" { &state.new } else { &state.old };
        other.lock().unwrap().as_ref().map(|l| l.sheet.clone())
    };
    let p = PathBuf::from(&path);
    let loaded = tauri::async_runtime::spawn_blocking(move || -> Result<Loaded, String> {
        let sheets = reader::sheets(&p)?;
        if sheets.is_empty() {
            return Err("This file has no sheets with data.".into());
        }
        let chosen = sheet
            .filter(|s| sheets.iter().any(|x| &x.name == s))
            .or_else(|| other_sheet.filter(|s| sheets.iter().any(|x| &x.name == s)))
            .unwrap_or_else(|| sheets.iter().max_by_key(|s| s.rows * s.cols.max(1)).unwrap().name.clone());
        let raw = reader::read_raw(&p, &chosen)?;
        let table = table::build(raw.clone(), header_row);
        Ok(Loaded { path: p, sheets, sheet: chosen, raw, table })
    })
    .await
    .map_err(|e| e.to_string())??;
    let v = view(&loaded);
    *state.side(&side)?.lock().unwrap() = Some(loaded);
    *state.diff.lock().unwrap() = None;
    Ok(v)
}

#[tauri::command]
fn set_header_row(side: String, row: usize, state: State<'_, AppState>) -> Result<FileView, String> {
    let mut g = state.side(&side)?.lock().unwrap();
    let l = g.as_mut().ok_or("No file loaded")?;
    l.table = table::build(l.raw.clone(), Some(row));
    *state.diff.lock().unwrap() = None;
    Ok(view(l))
}

#[tauri::command]
fn clear_file(side: String, state: State<'_, AppState>) -> Result<(), String> {
    *state.side(&side)?.lock().unwrap() = None;
    *state.diff.lock().unwrap() = None;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Setup {
    candidates: Vec<KeyCandidate>,
    paired: usize,
    only_old: Vec<String>,
    only_new: Vec<String>,
}

#[tauri::command]
fn suggest(state: State<'_, AppState>) -> Result<Setup, String> {
    let a = state.old.lock().unwrap();
    let b = state.new.lock().unwrap();
    let (a, b) = (&a.as_ref().ok_or("Open the old file")?.table, &b.as_ref().ok_or("Open the new file")?.table);
    let pairs = table::pair_columns(a, b);
    Ok(Setup {
        candidates: table::key_candidates(a, b),
        paired: pairs.len(),
        only_old: a.headers.iter().enumerate().filter(|(i, _)| !pairs.iter().any(|p| p.0 == *i)).map(|(_, h)| h.clone()).collect(),
        only_new: b.headers.iter().enumerate().filter(|(j, _)| !pairs.iter().any(|p| p.1 == *j)).map(|(_, h)| h.clone()).collect(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    columns: Vec<String>,
    key_columns: Vec<String>,
    only_old_columns: Vec<String>,
    only_new_columns: Vec<String>,
    changed: usize,
    added: usize,
    removed: usize,
    unchanged: usize,
    rows_old: usize,
    rows_new: usize,
    no_key: (usize, usize),
    duplicates: Vec<(String, usize, usize)>,
    column_changes: Vec<usize>,
    millis: u64,
}

#[tauri::command]
async fn compare(options: Options, state: State<'_, AppState>) -> Result<Summary, String> {
    let t0 = std::time::Instant::now();
    let (a, b) = {
        let a = state.old.lock().unwrap();
        let b = state.new.lock().unwrap();
        (a.as_ref().ok_or("Open the old file")?.table.clone(), b.as_ref().ok_or("Open the new file")?.table.clone())
    };
    let d = tauri::async_runtime::spawn_blocking(move || diff::compare(&a, &b, &options)).await.map_err(|e| e.to_string())??;
    let s = Summary {
        columns: d.columns.clone(),
        key_columns: d.key_columns.clone(),
        only_old_columns: d.only_old_columns.clone(),
        only_new_columns: d.only_new_columns.clone(),
        changed: d.changed.len(),
        added: d.added.len(),
        removed: d.removed.len(),
        unchanged: d.unchanged,
        rows_old: d.rows_old,
        rows_new: d.rows_new,
        no_key: d.no_key,
        duplicates: d.duplicates.iter().take(200).cloned().collect(),
        column_changes: d.column_changes.clone(),
        millis: t0.elapsed().as_millis() as u64,
    };
    *state.diff.lock().unwrap() = Some(d);
    Ok(s)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CellOut {
    column: String,
    old: String,
    new: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RowOut {
    key: String,
    cells: Vec<CellOut>,
    values: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    total: usize,
    headers: Vec<String>,
    rows: Vec<RowOut>,
}

/// One page of results. `kind`: changed | added | removed. `column` filters changed rows to one column.
#[tauri::command]
fn page(kind: String, offset: usize, limit: usize, query: String, column: Option<String>, state: State<'_, AppState>) -> Result<Page, String> {
    let d = state.diff.lock().unwrap();
    let d = d.as_ref().ok_or("Compare first")?;
    let a = state.old.lock().unwrap();
    let b = state.new.lock().unwrap();
    let (a, b) = (&a.as_ref().ok_or("no old file")?.table, &b.as_ref().ok_or("no new file")?.table);
    let q = query.trim().to_lowercase();
    let hit = |vals: &[String]| q.is_empty() || vals.iter().any(|v| v.to_lowercase().contains(&q));
    let key_in = |t: &Table, r: &[String]| -> String {
        d.key_columns.iter().filter_map(|k| t.headers.iter().position(|h| table::norm_header(h) == table::norm_header(k))).map(|i| r[i].clone()).collect::<Vec<_>>().join(" | ")
    };
    let col_idx = column.as_ref().and_then(|c| d.columns.iter().position(|x| x == c));
    let limit = limit.clamp(1, 500);
    match kind.as_str() {
        "changed" => {
            let matches: Vec<&diff::RowChange> = d
                .changed
                .iter()
                .filter(|r| col_idx.is_none_or(|ci| r.cells.iter().any(|c| c.col == ci)))
                .filter(|r| q.is_empty() || r.key.to_lowercase().contains(&q) || r.cells.iter().any(|c| c.old.to_lowercase().contains(&q) || c.new.to_lowercase().contains(&q)) || hit(&b.rows[r.b]))
                .collect();
            Ok(Page {
                total: matches.len(),
                headers: vec![],
                rows: matches
                    .iter()
                    .skip(offset)
                    .take(limit)
                    .map(|r| RowOut {
                        key: key_in(b, &b.rows[r.b]),
                        cells: r.cells.iter().map(|c| CellOut { column: d.columns[c.col].clone(), old: c.old.clone(), new: c.new.clone() }).collect(),
                        values: vec![],
                    })
                    .collect(),
            })
        }
        "added" | "removed" => {
            let (t, idx) = if kind == "added" { (b, &d.added) } else { (a, &d.removed) };
            let matches: Vec<usize> = idx.iter().copied().filter(|i| hit(&t.rows[*i])).collect();
            Ok(Page {
                total: matches.len(),
                headers: t.headers.clone(),
                rows: matches.iter().skip(offset).take(limit).map(|i| RowOut { key: key_in(t, &t.rows[*i]), cells: vec![], values: t.rows[*i].clone() }).collect(),
            })
        }
        _ => Err("unknown kind".into()),
    }
}

#[tauri::command]
async fn export_report(path: String, state: State<'_, AppState>) -> Result<(), String> {
    let d = state.diff.lock().unwrap().clone().ok_or("Compare first")?;
    let (a, b, na, nb) = {
        let a = state.old.lock().unwrap();
        let b = state.new.lock().unwrap();
        let (a, b) = (a.as_ref().ok_or("no old file")?, b.as_ref().ok_or("no new file")?);
        (a.table.clone(), b.table.clone(), a.path.to_string_lossy().into_owned(), b.path.to_string_lossy().into_owned())
    };
    tauri::async_runtime::spawn_blocking(move || export::write(&PathBuf::from(path), &a, &b, &d, &export::Names { old_file: &na, new_file: &nb }))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn open_path(path: String) -> Result<(), String> {
    tauri_plugin_opener::open_path(path, None::<&str>).map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![open_file, set_header_row, clear_file, suggest, compare, page, export_report, open_path])
        .run(tauri::generate_context!())
        .expect("error while running Sheetdiff");
}
