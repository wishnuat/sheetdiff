# Sheetdiff: Product Plan

> "What changed in the new version of this spreadsheet?" Drop two files and see which rows were added, removed or
> changed, and which cells changed, matched by an ID column rather than by row position.

## Problem

People receive the "latest" version of a spreadsheet every week: price lists, inventories, device lists, rosters,
exports from systems. Finding what changed is painful:
- **Excel's Spreadsheet Compare** only ships with Office Professional Plus / 365 Enterprise and compares **cell by
  cell by position**. Insert or sort one row and *everything* below it shows as changed
- Manual VLOOKUP/XLOOKUP sessions take an hour and break on whitespace, case and number formats
- Online diff tools mean uploading confidential files

## Who it's for

Office workers, finance, admins, data people, anyone comparing two versions of a table (xlsx, xls, csv).

## Principles

1. **Match rows by key, not position.** Sorting, inserting and deleting rows never cause false changes
2. **Smart defaults.** Header row, key column and column pairing are detected automatically, and you can override
   each one
3. **Forgiving comparison.** `1`, `1.0` and `" 1 "` are equal, and options ignore case, whitespace and selected
   columns
4. **Local only.** Nothing leaves the PC
5. **Shareable result.** Export a colour-coded Excel report

## MVP scope

| # | Capability | Acceptance criteria |
|---|---|---|
| 1 | Open files | Drag & drop or browse: xlsx, xlsm, xlsb, xls, ods, csv/tsv (delimiter and UTF-8/16 auto-detected). Multi-sheet files show a sheet picker, defaulting to the same sheet name as the other file |
| 2 | Header detection | First row within the top 30 that is mostly text. Title rows above it are skipped. Can be overridden |
| 3 | Key detection | Suggests the column (in both files) with unique, non-empty values, preferring names like ID/code/IMEI/SKU/no. Composite keys (2+ columns) are supported. Uniqueness is shown per candidate |
| 4 | Column pairing | By normalised header name. Columns only in old/new are listed as removed/added columns |
| 5 | Compare | Added, removed and changed rows, plus changed cells (old → new) and an unchanged count. Duplicate keys are reported, never silently merged. 100k × 30 compares in < 2 s |
| 6 | Options | Ignore case, ignore whitespace, numeric tolerance, ignore chosen columns |
| 7 | Results UI | Summary cards; tabs Changed / Added / Removed; changed cells highlighted with old → new; search; paged table (no lag on 100k rows); per-column change counts ("Price changed in 312 rows") |
| 8 | Export | `.xlsx` report with Summary, Changed (old/new cells coloured), Added and Removed sheets |

### Non-goals (MVP)
Merging or editing files, comparing formulas or formatting, more than two files, fuzzy matching of keys.

## Architecture

```
React UI ── inspect(path) · load(side, path, sheet, headerRow) · compare(opts) · page(kind, offset, query) · export(path)
Rust
  reader   calamine (Excel/ODS) + CSV reader (delimiter/encoding sniffing) → Table { headers, rows: Vec<Vec<String>> }
  detect   header row, key candidates (uniqueness), column pairing
  diff     pure: key index → added / removed / changed (cell-level), duplicates, per-column stats
  export   rust_xlsxwriter with formats
```

## Risks

| Risk | Mitigation |
|---|---|
| Numbers formatted differently (1 vs 1.0, 1,000 vs 1000) | Normalised comparison: trim, parse numbers (both decimal separators), tolerance |
| Dates as Excel serials vs text | Excel dates are read as ISO dates via calamine's date handling |
| Duplicate keys | Reported with counts; the first occurrence is compared and the others listed |
| Big files | Streaming CSV, results paged to the UI, never the whole table at once |

## Milestones
1. Reader + detection + diff engine (unit + fixture tests)
2. Commands + UI (open → configure → results) + export
3. Review, README, CI, demo video, release
