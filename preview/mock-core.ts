// Browser-only stand-in for @tauri-apps/api/core. Fictional product-catalogue data.
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

const HEADERS = ["SKU", "Product", "Category", "Price", "Stock", "Supplier", "Status"];
const CATS = ["Fasteners", "Tools", "Electrical", "Plumbing", "Safety"];
const SUP = ["Acme Supply", "Northwind", "Contoso Parts", "Fabrikam"];
const NAMES = ["Hex bolt M8", "Wing nut M6", "Cordless drill 18V", "Cable tie 200mm", "PVC elbow 1in", "Safety goggles", "Work gloves L", "Spirit level 60cm", "Wall plug 6mm", "Circuit breaker 16A", "Pipe wrench 14in", "Hard hat"];
const rnd = (i: number, n: number) => ((i * 2654435761) >>> 0) % n;
const row = (i: number) => [`SKU-${String(10000 + i)}`, `${NAMES[rnd(i, NAMES.length)]}`, CATS[rnd(i + 3, CATS.length)], (2 + rnd(i, 900) / 10).toFixed(2), String(rnd(i + 7, 500)), SUP[rnd(i + 1, SUP.length)], "Active"];

const CHANGE_COLS = [["Price", 132], ["Stock", 61], ["Status", 14], ["Supplier", 7]] as const;
const changed = Array.from({ length: 214 }, (_, k) => {
  const i = k * 9 + 3;
  const r = row(i);
  const cells = [] as { column: string; old: string; new: string }[];
  if (k % 3 !== 2) cells.push({ column: "Price", old: r[3], new: (Number(r[3]) * 1.08).toFixed(2) });
  if (k % 4 === 1) cells.push({ column: "Stock", old: r[4], new: String(Math.max(0, Number(r[4]) - 40)) });
  if (k % 15 === 0) cells.push({ column: "Status", old: "Active", new: "Discontinued" });
  if (k % 30 === 7) cells.push({ column: "Supplier", old: r[5], new: SUP[(SUP.indexOf(r[5]) + 1) % SUP.length] });
  if (!cells.length) cells.push({ column: "Stock", old: r[4], new: String(Number(r[4]) + 25) });
  return { key: r[0], cells, values: [] as string[] };
});
const added = Array.from({ length: 37 }, (_, k) => row(3000 + k));
const removed = Array.from({ length: 12 }, (_, k) => { const r = row(2400 + k * 13); r[6] = "Active"; return r; });

const file = (side: string) => side === "old"
  ? { path: "C:\\Users\\alex\\Documents\\Catalogue October.xlsx", name: "Catalogue October.xlsx", sheets: [{ name: "Products", rows: 2214, cols: 7 }, { name: "Notes", rows: 4, cols: 2 }], sheet: "Products", headers: HEADERS, rows: 2209, headerRow: 2, preview: [["PRODUCT CATALOGUE · OCTOBER 2026"], [], HEADERS, row(1), row(2), row(3)] }
  : { path: "C:\\Users\\alex\\Downloads\\Catalogue November (final).xlsx", name: "Catalogue November (final).xlsx", sheets: [{ name: "Products", rows: 2239, cols: 8 }], sheet: "Products", headers: [...HEADERS, "Barcode"], rows: 2234, headerRow: 2, preview: [["PRODUCT CATALOGUE · NOVEMBER 2026"], [], [...HEADERS, "Barcode"], row(1), row(2), row(3)] };

export async function invoke(cmd: string, args?: any): Promise<any> {
  switch (cmd) {
    case "open_file": await sleep(450); return file(args.side);
    case "set_header_row": return { ...file(args.side), headerRow: args.row };
    case "clear_file": return;
    case "suggest": return {
      candidates: [
        { column: "SKU", uniqueness: 1, empty: 0, score: 1.18 },
        { column: "Product", uniqueness: 0.42, empty: 0, score: 0.42 },
        { column: "Price", uniqueness: 0.31, empty: 0, score: 0.31 },
        { column: "Stock", uniqueness: 0.2, empty: 0, score: 0.2 },
        { column: "Supplier", uniqueness: 0.002, empty: 0, score: 0.0 },
        { column: "Category", uniqueness: 0.002, empty: 0, score: 0.0 },
        { column: "Status", uniqueness: 0.001, empty: 0, score: 0.0 },
      ], paired: 7, onlyOld: [], onlyNew: ["Barcode"],
    };
    case "compare": await sleep(700); return {
      columns: HEADERS.slice(1), keyColumns: ["SKU"], onlyOldColumns: [], onlyNewColumns: ["Barcode"],
      changed: changed.length, added: added.length, removed: removed.length, unchanged: 1983, rowsOld: 2209, rowsNew: 2234,
      noKey: [0, 0], duplicates: [["SKU-10482", 2, 1]], columnChanges: [0, 0, 132, 61, 7, 14], millis: 38,
    };
    case "page": {
      const q = (args.query || "").toLowerCase();
      if (args.kind === "changed") {
        let list = changed.filter((r) => !args.column || r.cells.some((c) => c.column === args.column));
        if (q) list = list.filter((r) => r.key.toLowerCase().includes(q) || r.cells.some((c) => (c.old + c.new).toLowerCase().includes(q)));
        return { total: list.length, headers: [], rows: list.slice(args.offset, args.offset + args.limit) };
      }
      const src = args.kind === "added" ? added : removed;
      const list = q ? src.filter((r) => r.join(" ").toLowerCase().includes(q)) : src;
      return { total: list.length, headers: args.kind === "added" ? [...HEADERS, "Barcode"] : HEADERS, rows: list.slice(args.offset, args.offset + args.limit).map((v) => ({ key: v[0], cells: [], values: args.kind === "added" ? [...v, "8991234" + v[0].slice(4)] : v })) };
    }
    case "export_report": await sleep(300); return;
    default: return;
  }
}
void CHANGE_COLS;
