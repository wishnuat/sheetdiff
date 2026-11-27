import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open, save } from "@tauri-apps/plugin-dialog";
import { EXTENSIONS, FileView, fmt, Kind, Options, Page, Setup, Side, Summary } from "./types";
import "./App.css";

const PAGE = 100;
const DEFAULT_OPTS: Options = { key: [], ignoreCase: false, ignoreWhitespace: true, tolerance: 0, ignoreColumns: [] };

export default function App() {
  const [files, setFiles] = useState<Record<Side, FileView | null>>({ old: null, new: null });
  const [loading, setLoading] = useState<Side | null>(null);
  const [errors, setErrors] = useState<Record<Side, string>>({ old: "", new: "" });
  const [setup, setSetup] = useState<Setup | null>(null);
  const [opts, setOpts] = useState<Options>(DEFAULT_OPTS);
  const [summary, setSummary] = useState<Summary | null>(null);
  const [comparing, setComparing] = useState(false);
  const [cmpError, setCmpError] = useState("");
  const [hover, setHover] = useState<Side | null>(null);
  const [toast, setToast] = useState<{ text: string; path?: string } | null>(null);
  const zones = useRef<Record<Side, HTMLDivElement | null>>({ old: null, new: null });

  const load = useCallback(async (side: Side, path: string, sheet?: string, headerRow?: number) => {
    setLoading(side);
    setErrors((e) => ({ ...e, [side]: "" }));
    setSummary(null);
    try {
      const v = await invoke<FileView>("open_file", { side, path, sheet: sheet ?? null, headerRow: headerRow ?? null });
      setFiles((f) => ({ ...f, [side]: v }));
    } catch (err) {
      setErrors((e) => ({ ...e, [side]: String(err) }));
    } finally {
      setLoading(null);
    }
  }, []);

  // drag & drop from Explorer: the side is decided by where the file is dropped
  useEffect(() => {
    const sideAt = (x: number, y: number): Side | null => {
      for (const s of ["old", "new"] as Side[]) {
        const r = zones.current[s]?.getBoundingClientRect();
        if (r && x >= r.left && x <= r.right && y >= r.top && y <= r.bottom) return s;
      }
      return x < window.innerWidth / 2 ? "old" : "new";
    };
    const un = getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload as { type: string; paths?: string[]; position?: { x: number; y: number } };
      const dpr = window.devicePixelRatio || 1;
      const at = p.position ? sideAt(p.position.x / dpr, p.position.y / dpr) : null;
      if (p.type === "over" || p.type === "enter") setHover(at);
      else if (p.type === "leave") setHover(null);
      else if (p.type === "drop") {
        setHover(null);
        const paths = (p.paths ?? []).filter((x) => EXTENSIONS.includes(x.split(".").pop()?.toLowerCase() ?? ""));
        if (paths.length >= 2) { load("old", paths[0]).then(() => load("new", paths[1])); }
        else if (paths.length === 1 && at) load(at, paths[0]);
        else if (p.paths?.length) setToast({ text: "Drop an Excel, ODS or CSV file." });
      }
    });
    return () => { un.then((f) => f()); };
  }, [load]);

  // once both files are loaded: suggest a key and the options
  useEffect(() => {
    if (!files.old || !files.new) { setSetup(null); return; }
    invoke<Setup>("suggest").then((s) => {
      setSetup(s);
      setOpts((o) => {
        const valid = o.key.filter((k) => s.candidates.some((c) => c.column === k));
        return { ...o, key: valid.length ? valid : s.candidates.length ? [s.candidates[0].column] : [], ignoreColumns: o.ignoreColumns.filter((c) => s.candidates.some((x) => x.column === c)) };
      });
    }).catch(() => setSetup(null));
  }, [files.old?.path, files.old?.sheet, files.old?.headerRow, files.new?.path, files.new?.sheet, files.new?.headerRow]);

  const browse = async (side: Side) => {
    const p = await open({ title: side === "old" ? "Open the OLD version" : "Open the NEW version", filters: [{ name: "Spreadsheets", extensions: EXTENSIONS }] });
    if (typeof p === "string") load(side, p);
  };

  const swap = async () => {
    const { old: o, new: n } = files;
    if (!o && !n) return;
    if (n) await load("old", n.path, n.sheet, n.headerRow); else await invoke("clear_file", { side: "old" });
    if (o) await load("new", o.path, o.sheet, o.headerRow); else await invoke("clear_file", { side: "new" });
    if (!n) setFiles((f) => ({ ...f, old: null }));
    if (!o) setFiles((f) => ({ ...f, new: null }));
  };

  const clear = async (side: Side) => {
    await invoke("clear_file", { side });
    setFiles((f) => ({ ...f, [side]: null }));
    setSummary(null);
  };

  const setHeader = async (side: Side, row: number) => {
    const v = await invoke<FileView>("set_header_row", { side, row });
    setFiles((f) => ({ ...f, [side]: v }));
    setSummary(null);
  };

  const run = async () => {
    setComparing(true); setCmpError("");
    try { setSummary(await invoke<Summary>("compare", { options: opts })); }
    catch (e) { setCmpError(String(e)); }
    finally { setComparing(false); }
  };

  const exportReport = async () => {
    const base = (files.new?.name ?? "report").replace(/\.[^.]+$/, "");
    const path = await save({ title: "Save the comparison report", defaultPath: `${base} - changes.xlsx`, filters: [{ name: "Excel", extensions: ["xlsx"] }] });
    if (!path) return;
    try { await invoke("export_report", { path }); setToast({ text: "Report saved", path }); }
    catch (e) { setToast({ text: `Export failed: ${e}` }); }
  };

  useEffect(() => {
    if (!toast) return;
    const id = setTimeout(() => setToast(null), toast.path ? 7000 : 3500);
    return () => clearTimeout(id);
  }, [toast]);

  const ready = !!files.old && !!files.new && opts.key.length > 0;

  return (
    <div className="app">
      <header className="top">
        <div className="brand"><span className="logo" />Sheetdiff</div>
        <span className="tagline muted">What changed between two versions of a spreadsheet: matched by ID, not by row number</span>
      </header>

      <main className="main">
        <section className="files">
          {(["old", "new"] as Side[]).map((side, i) => (
            <div key={side} className="filecol">
              <FileZone side={side} file={files[side]} loading={loading === side} error={errors[side]} hover={hover === side}
                setRef={(el) => (zones.current[side] = el)} onBrowse={() => browse(side)} onClear={() => clear(side)}
                onSheet={(s) => files[side] && load(side, files[side]!.path, s)} onHeader={(r) => setHeader(side, r)} />
              {i === 0 && <button className="swap" title="Swap old and new" onClick={swap} aria-label="Swap old and new">⇄</button>}
            </div>
          ))}
        </section>

        {setup && files.old && files.new && (
          <SetupPanel setup={setup} opts={opts} setOpts={(o) => { setOpts(o); setSummary(null); }} onRun={run} ready={ready} running={comparing} error={cmpError} />
        )}

        {comparing && <div className="busy"><div className="spinner" />Comparing…</div>}
        {summary && !comparing && <Results s={summary} onExport={exportReport} />}

        {!files.old && !files.new && <Intro />}
      </main>

      {toast && (
        <div className="toast" role="status">
          {toast.text}
          {toast.path && <button className="link light" onClick={() => invoke("open_path", { path: toast.path })}>Open</button>}
        </div>
      )}
    </div>
  );
}

function Intro() {
  return (
    <section className="intro">
      <div><b>1</b> Drop the old and the new version of a file (xlsx, xls, ods or csv).</div>
      <div><b>2</b> Check the key column. Sheetdiff suggests the column that uniquely identifies each row.</div>
      <div><b>3</b> See every added, removed and changed row, and export a colour-coded report.</div>
      <p className="muted small">Rows are matched by their key, so sorting, inserting or deleting rows never shows up as a "change". Your files never leave this PC.</p>
    </section>
  );
}

function FileZone({ side, file, loading, error, hover, setRef, onBrowse, onClear, onSheet, onHeader }: {
  side: Side; file: FileView | null; loading: boolean; error: string; hover: boolean; setRef: (el: HTMLDivElement | null) => void;
  onBrowse: () => void; onClear: () => void; onSheet: (s: string) => void; onHeader: (r: number) => void;
}) {
  const [showPreview, setShowPreview] = useState(false);
  const label = side === "old" ? "Old version" : "New version";
  return (
    <div ref={setRef} className={`zone ${file ? "filled" : ""} ${hover ? "hover" : ""} side-${side}`}>
      <div className="zonehead">
        <span className={`sidetag ${side}`}>{label}</span>
        {file && <button className="link" onClick={onClear}>Remove</button>}
      </div>
      {loading ? (
        <div className="zonebody center"><div className="spinner" /><span className="muted">Reading…</span></div>
      ) : !file ? (
        <div className="zonebody center" onClick={onBrowse} role="button" tabIndex={0} onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && onBrowse()}>
          <div className="dropicon">⤓</div>
          <b>Drop a file here</b>
          <span className="muted small">or <span className="link">browse</span> · xlsx, xls, ods, csv</span>
          {error && <div className="err small">{error}</div>}
        </div>
      ) : (
        <div className="zonebody">
          <div className="fname" title={file.path}>{file.name}</div>
          <div className="meta">
            {file.sheets.length > 1 ? (
              <label>Sheet
                <select value={file.sheet} onChange={(e) => onSheet(e.target.value)}>
                  {file.sheets.map((s) => <option key={s.name} value={s.name}>{s.name} ({fmt(s.rows)} rows)</option>)}
                </select>
              </label>
            ) : <span className="muted">{file.sheet === "CSV" ? "CSV file" : `Sheet: ${file.sheet}`}</span>}
            <span><b>{fmt(file.rows)}</b> rows · {file.headers.length} columns</span>
          </div>
          <div className="headerline">
            <span className="muted small">Header row {file.headerRow + 1}: </span>
            <span className="hdrs small" title={file.headers.join(" · ")}>{file.headers.slice(0, 6).join(" · ")}{file.headers.length > 6 ? " …" : ""}</span>
            <button className="link small" onClick={() => setShowPreview(!showPreview)}>{showPreview ? "Done" : "Change"}</button>
          </div>
          {showPreview && (
            <div className="preview">
              <p className="muted small">Click the row that holds the column names:</p>
              <table><tbody>
                {file.preview.map((r, i) => (
                  <tr key={i} className={i === file.headerRow ? "hdr" : ""} onClick={() => { onHeader(i); setShowPreview(false); }}>
                    <td className="rn">{i + 1}</td>
                    {r.slice(0, 8).map((c, j) => <td key={j}>{c}</td>)}
                  </tr>
                ))}
              </tbody></table>
            </div>
          )}
          {error && <div className="err small">{error}</div>}
        </div>
      )}
    </div>
  );
}

function SetupPanel({ setup, opts, setOpts, onRun, ready, running, error }: {
  setup: Setup; opts: Options; setOpts: (o: Options) => void; onRun: () => void; ready: boolean; running: boolean; error: string;
}) {
  const [showOpts, setShowOpts] = useState(false);
  const toggleKey = (c: string) => setOpts({ ...opts, key: opts.key.includes(c) ? opts.key.filter((k) => k !== c) : [...opts.key, c], ignoreColumns: opts.ignoreColumns.filter((x) => x !== c) });
  const toggleIgnore = (c: string) => setOpts({ ...opts, ignoreColumns: opts.ignoreColumns.includes(c) ? opts.ignoreColumns.filter((x) => x !== c) : [...opts.ignoreColumns, c] });
  const keyInfo = setup.candidates.filter((c) => opts.key.includes(c.column));
  const weakKey = opts.key.length === 1 && keyInfo[0] && keyInfo[0].uniqueness < 0.999;
  const top = setup.candidates.slice(0, 8);
  const rest = setup.candidates.slice(8);

  if (setup.paired === 0) {
    return <section className="panel warnpanel">These two sheets have no column names in common. Check the header row of each file, or that you picked the right sheets.</section>;
  }
  return (
    <section className="panel setup">
      <div className="setuprow">
        <div className="keycol">
          <h3>Match rows by</h3>
          <p className="muted small">The column that identifies each row (an ID, code or serial number). Pick several to combine them.</p>
          <div className="chips">
            {top.map((c) => (
              <button key={c.column} className={`kchip ${opts.key.includes(c.column) ? "on" : ""}`} onClick={() => toggleKey(c.column)} title={`${Math.round(c.uniqueness * 100)} % unique`}>
                <span>{c.column}</span><small className={c.uniqueness >= 0.999 ? "ok" : "meh"}>{Math.round(c.uniqueness * 100)}% unique</small>
              </button>
            ))}
            {rest.length > 0 && (
              <select className="more" value="" onChange={(e) => e.target.value && toggleKey(e.target.value)}>
                <option value="">More columns…</option>
                {rest.map((c) => <option key={c.column} value={c.column}>{c.column} ({Math.round(c.uniqueness * 100)}% unique)</option>)}
              </select>
            )}
          </div>
          {weakKey && <p className="warn small">⚠ "{opts.key[0]}" repeats in some rows. Duplicates will be reported; consider adding a second key column.</p>}
          {opts.key.length > 1 && <p className="muted small">Combined key: <b>{opts.key.join(" + ")}</b></p>}
        </div>
        <div className="runcol">
          <button className="primary big" disabled={!ready || running} onClick={onRun}>{running ? "Comparing…" : "Compare"}</button>
          <button className="link small" onClick={() => setShowOpts(!showOpts)}>{showOpts ? "Hide options" : "Options"}{(opts.ignoreCase || opts.tolerance > 0 || opts.ignoreColumns.length > 0 || !opts.ignoreWhitespace) ? " •" : ""}</button>
        </div>
      </div>
      {showOpts && (
        <div className="opts">
          <label><input type="checkbox" checked={opts.ignoreCase} onChange={(e) => setOpts({ ...opts, ignoreCase: e.target.checked })} /> Ignore upper/lower case</label>
          <label><input type="checkbox" checked={opts.ignoreWhitespace} onChange={(e) => setOpts({ ...opts, ignoreWhitespace: e.target.checked })} /> Ignore extra spaces</label>
          <label>Numbers within <input type="number" min={0} step="any" value={opts.tolerance} onChange={(e) => setOpts({ ...opts, tolerance: Math.max(0, Number(e.target.value) || 0) })} /> count as equal</label>
          <div className="ignore">
            <span className="muted small">Don't compare these columns:</span>
            <div className="chips">
              {setup.candidates.filter((c) => !opts.key.includes(c.column)).map((c) => (
                <button key={c.column} className={`ichip ${opts.ignoreColumns.includes(c.column) ? "on" : ""}`} onClick={() => toggleIgnore(c.column)}>{c.column}</button>
              ))}
            </div>
          </div>
        </div>
      )}
      {(setup.onlyOld.length > 0 || setup.onlyNew.length > 0) && (
        <div className="colsdiff small">
          {setup.onlyNew.length > 0 && <span><span className="tag add">New columns</span> {setup.onlyNew.join(", ")}</span>}
          {setup.onlyOld.length > 0 && <span><span className="tag rem">Removed columns</span> {setup.onlyOld.join(", ")}</span>}
        </div>
      )}
      {error && <div className="err">{error}</div>}
    </section>
  );
}

function Results({ s, onExport }: { s: Summary; onExport: () => void }) {
  const [kind, setKind] = useState<Kind>(s.changed ? "changed" : s.added ? "added" : s.removed ? "removed" : "changed");
  const [query, setQuery] = useState("");
  const [column, setColumn] = useState<string | null>(null);
  const [offset, setOffset] = useState(0);
  const [page, setPage] = useState<Page | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => { setOffset(0); }, [kind, query, column]);
  useEffect(() => {
    let alive = true;
    setBusy(true);
    const id = setTimeout(() => {
      invoke<Page>("page", { kind, offset, limit: PAGE, query, column: kind === "changed" ? column : null })
        .then((p) => alive && setPage(p))
        .finally(() => alive && setBusy(false));
    }, query ? 180 : 0);
    return () => { alive = false; clearTimeout(id); };
  }, [kind, offset, query, column]);

  const percol = s.columns.map((c, i) => ({ c, n: s.columnChanges[i] })).filter((x) => x.n > 0).sort((a, b) => b.n - a.n);
  const identical = s.changed + s.added + s.removed === 0;

  return (
    <section className="results">
      <div className="cards">
        <Card label="Changed" n={s.changed} cls="chg" on={kind === "changed"} onClick={() => setKind("changed")} />
        <Card label="Added" n={s.added} cls="add" on={kind === "added"} onClick={() => setKind("added")} />
        <Card label="Removed" n={s.removed} cls="rem" on={kind === "removed"} onClick={() => setKind("removed")} />
        <div className="card plain"><span className="muted">Unchanged</span><b>{fmt(s.unchanged)}</b></div>
        <div className="cardmeta muted small">
          <div>{fmt(s.rowsOld)} → {fmt(s.rowsNew)} rows</div>
          <div>matched by <b>{s.keyColumns.join(" + ")}</b></div>
          <div>{s.millis < 1000 ? `${s.millis} ms` : `${(s.millis / 1000).toFixed(1)} s`}</div>
        </div>
        <button className="primary" onClick={onExport}>Export report (.xlsx)</button>
      </div>

      {(s.duplicates.length > 0 || s.noKey[0] + s.noKey[1] > 0) && (
        <div className="warnbar small">
          {s.duplicates.length > 0 && <span>⚠ {fmt(s.duplicates.length)} key{s.duplicates.length > 1 ? "s appear" : " appears"} more than once (e.g. <b>{s.duplicates[0][0]}</b>: {s.duplicates[0][1]}× old, {s.duplicates[0][2]}× new). Only the first row of each was compared.</span>}
          {s.noKey[0] + s.noKey[1] > 0 && <span>⚠ {fmt(s.noKey[0] + s.noKey[1])} rows have an empty key and were skipped.</span>}
        </div>
      )}

      {identical ? (
        <div className="same"><div className="bigcheck">✓</div><h2>No differences</h2><p className="muted">Every row matched by {s.keyColumns.join(" + ")} has the same values{s.onlyNewColumns.length || s.onlyOldColumns.length ? " in the columns both files share" : ""}.</p></div>
      ) : (
        <div className="body">
          {kind === "changed" && percol.length > 0 && (
            <aside className="percol">
              <h4>Changes by column</h4>
              <button className={`pc ${column === null ? "on" : ""}`} onClick={() => setColumn(null)}><span>All columns</span><b>{fmt(s.changed)}</b></button>
              {percol.map((x) => (
                <button key={x.c} className={`pc ${column === x.c ? "on" : ""}`} onClick={() => setColumn(column === x.c ? null : x.c)}>
                  <span title={x.c}>{x.c}</span><b>{fmt(x.n)}</b>
                  <i style={{ width: `${(x.n / percol[0].n) * 100}%` }} />
                </button>
              ))}
            </aside>
          )}
          <div className="list">
            <div className="listbar">
              <input className="search" placeholder={`Search ${kind} rows…`} value={query} onChange={(e) => setQuery(e.target.value)} />
              {column && kind === "changed" && <span className="filterchip">{column} <button onClick={() => setColumn(null)} aria-label="Clear column filter">×</button></span>}
              <div className="spacer" />
              {page && <Pager total={page.total} offset={offset} setOffset={setOffset} />}
            </div>
            <div className={`rows ${busy ? "dim" : ""}`}>
              {page && page.total === 0 && <div className="empty muted">{query ? `Nothing matches "${query}".` : `No ${kind} rows.`}</div>}
              {page && kind === "changed" && page.rows.map((r, i) => (
                <div key={offset + i} className="chrow">
                  <div className="ckey" title={r.key}>{r.key}</div>
                  <div className="cells">
                    {r.cells.map((c) => (
                      <span key={c.column} className={`cell ${column === c.column ? "focus" : ""}`}>
                        <span className="cn">{c.column}</span>
                        <s className="ov">{c.old || "(empty)"}</s>
                        <span className="arr">→</span>
                        <b className="nv">{c.new || "(empty)"}</b>
                      </span>
                    ))}
                  </div>
                </div>
              ))}
              {page && kind !== "changed" && page.total > 0 && (
                <div className="tablewrap">
                  <table className={`grid ${kind}`}>
                    <thead><tr>{page.headers.map((h) => <th key={h}>{h}</th>)}</tr></thead>
                    <tbody>{page.rows.map((r, i) => <tr key={offset + i}>{r.values.map((v, j) => <td key={j} title={v}>{v}</td>)}</tr>)}</tbody>
                  </table>
                </div>
              )}
            </div>
          </div>
        </div>
      )}
    </section>
  );
}

function Card({ label, n, cls, on, onClick }: { label: string; n: number; cls: string; on: boolean; onClick: () => void }) {
  return (
    <button className={`card ${cls} ${on ? "on" : ""}`} onClick={onClick} disabled={n === 0 && !on}>
      <span>{label}</span><b>{fmt(n)}</b>
    </button>
  );
}

function Pager({ total, offset, setOffset }: { total: number; offset: number; setOffset: (n: number) => void }) {
  if (total <= PAGE) return <span className="muted small">{fmt(total)} row{total === 1 ? "" : "s"}</span>;
  return (
    <span className="pager small">
      <button disabled={offset === 0} onClick={() => setOffset(Math.max(0, offset - PAGE))} aria-label="Previous page">‹</button>
      {fmt(offset + 1)}–{fmt(Math.min(total, offset + PAGE))} of {fmt(total)}
      <button disabled={offset + PAGE >= total} onClick={() => setOffset(offset + PAGE)} aria-label="Next page">›</button>
    </span>
  );
}
