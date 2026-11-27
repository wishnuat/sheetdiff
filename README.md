# Sheetdiff

[![CI](https://github.com/wishnuat/sheetdiff/actions/workflows/ci.yml/badge.svg)](https://github.com/wishnuat/sheetdiff/actions/workflows/ci.yml)

**"What changed in the new version of this spreadsheet?" Drop two files and see every added, removed and changed
row, cell by cell. Rows are matched by their ID column, never by row number.**

![Sheetdiff tutorial: drop two files, confirm the key, browse the changes, export a report](docs/sheetdiff-demo.gif)

[Watch the tutorial in full quality (MP4)](docs/sheetdiff-demo.mp4). It was recorded headlessly from the real UI
with a mocked backend and fictional data; see `demo-video/`.

Every week someone sends "the latest" price list, inventory, device list or roster. Finding what changed is a chore:
- **Excel's Spreadsheet Compare** only ships with Office Professional Plus / Enterprise, and it compares cells **by
  position**. Insert or sort one row and everything below it shows up as "changed"
- **VLOOKUP/XLOOKUP sessions** take an hour and break on stray spaces, upper/lower case and number formats
- **Online diff tools** mean uploading confidential files

Sheetdiff matches rows by a key (SKU, ID, serial number…), compares only what's really different, and runs
entirely on your PC.

## Features

- **Opens xlsx, xlsm, xlsb, xls, ods and csv/tsv** (`,` `;` tab or `|` delimiters and UTF-8/UTF-16/Windows-1252 are
  auto-detected). You can compare a CSV against an Excel file
- **Drag & drop** two files, or browse. Multi-sheet workbooks get a sheet picker that defaults to the sheet with the
  same name in the other file
- **Finds the header row** even under title rows ("PRODUCT CATALOGUE · NOVEMBER"), with a one-click override
- **Suggests the key column**: the column that is unique in both files, preferring ID-like names. Each candidate
  shows its uniqueness %. Several columns can be combined into one key (e.g. *Site + Unit*)
- **Forgiving comparison**: `1`, `1.0`, `1,234.50` and `1.234,5` are compared as numbers, columns are paired by name
  even when their order differs, and options cover ignoring case, ignoring extra spaces, a numeric tolerance and
  skipping columns
- **Results**: Changed / Added / Removed / Unchanged counts. Changed rows show `Column: old → new` chips. A
  "changes by column" list (e.g. *Price changed in 132 rows*) filters the view when clicked. Search and paging stay
  smooth at 100k rows
- **Honest warnings**: duplicate keys and rows with an empty key are reported, never silently merged
- **Excel report export**: a Summary sheet, Changed rows with the changed cells highlighted (the old value is in
  each cell's note), Added rows in green, and Removed rows struck through in red

## Performance

100,000 rows × 30 columns, 1,000 changed rows: **1.55 s** to compare (release build, i7-1265U). Results go to the UI
100 rows at a time, so the window never has to render the whole table.

## How it works

```
React UI ── open_file(side, path, sheet?, headerRow?) · suggest · compare(options) · page(kind, offset, query, column) · export_report
Rust
  reader   calamine (Excel/ODS, dates as ISO) + an RFC 4180 CSV parser with delimiter/encoding sniffing
  table    header-row detection, unique column names, column pairing by normalised name, key candidates
  diff     pure: key → row index for both files → added / removed / changed (cell level), duplicates, per-column stats
  export   rust_xlsxwriter: highlighted cells with notes, freeze panes, autofilter
```

Matching rules worth knowing:
- Keys are normalised the same way as values, so `1001` and `1001.0` are the same key. Codes with a leading zero
  stay text, so `007` and `7` are different
- With duplicate keys, the first row of each key is compared and the duplicates are reported

## Development

```bash
npm install
npm run tauri dev
npm run tauri build                     # installer → src-tauri/target/release/bundle/nsis/

cd src-tauri
cargo test                              # unit tests + real .xlsx/.csv round trips (write → read → diff → export → read back)
cargo test --release --test roundtrip big_tables -- --nocapture   # 100k × 30 timing
```

`preview/` serves the real UI with the Tauri APIs mocked (fictional data), for screenshots and the demo video.

## Roadmap

- [ ] Compare more than two versions (a timeline of changes)
- [ ] Fuzzy key matching (typos in IDs)
- [ ] Export as a "changes only" CSV
- [ ] Command-line mode for scheduled comparisons

## License

MIT
