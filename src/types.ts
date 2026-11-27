export type Side = "old" | "new";

export interface SheetInfo {
  name: string;
  rows: number;
  cols: number;
}

export interface FileView {
  path: string;
  name: string;
  sheets: SheetInfo[];
  sheet: string;
  headers: string[];
  rows: number;
  headerRow: number;
  preview: string[][];
}

export interface KeyCandidate {
  column: string;
  uniqueness: number;
  empty: number;
  score: number;
}

export interface Setup {
  candidates: KeyCandidate[];
  paired: number;
  onlyOld: string[];
  onlyNew: string[];
}

export interface Options {
  key: string[];
  ignoreCase: boolean;
  ignoreWhitespace: boolean;
  tolerance: number;
  ignoreColumns: string[];
}

export interface Summary {
  columns: string[];
  keyColumns: string[];
  onlyOldColumns: string[];
  onlyNewColumns: string[];
  changed: number;
  added: number;
  removed: number;
  unchanged: number;
  rowsOld: number;
  rowsNew: number;
  noKey: [number, number];
  duplicates: [string, number, number][];
  columnChanges: number[];
  millis: number;
}

export interface CellOut {
  column: string;
  old: string;
  new: string;
}

export interface RowOut {
  key: string;
  cells: CellOut[];
  values: string[];
}

export interface Page {
  total: number;
  headers: string[];
  rows: RowOut[];
}

export type Kind = "changed" | "added" | "removed";

export const EXTENSIONS = ["xlsx", "xlsm", "xlsb", "xls", "ods", "csv", "tsv", "txt"];
export const fmt = (n: number) => n.toLocaleString();
