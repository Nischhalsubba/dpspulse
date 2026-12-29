import React from "react";
import { createRoot } from "react-dom/client";
import { ThemeProvider, library } from "@openuidev/dashboard-library";
import { Renderer } from "@openuidev/react-lang";
import { openuiLibrary, ThemeProvider as UITheme, createTheme } from "@openuidev/react-ui";
import "@openuidev/react-ui/styles/index.css";
import "./host.css";
import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/inter/700.css";
import "@fontsource/inter/800.css";
import WASM_B64 from "./wasm-base64.js";
import ICONS from "./icons.js";

/* DPSPULSE — NW Hub clone, OpenUI-only components (approved OpenUI design).
   Host chrome = rectangular segmented controls / 8px actions on OpenUI
   ThemeProvider tokens (enterprise navy/indigo/teal/amber), top Live/Past
   segmented + always-visible Open Past Log + corner Settings menu, left
   tree Overview > Combat > Advanced, breadcrumbs. No pills/tab soup.
   Every chart,
   table, KPI, card, accordion below is OpenUI Lang rendered by
   dashboard-library / react-ui. State lives in React; Lang is generated
   per view from the detailed snapshot (CLONE-SCHEMA.md), defensively. */


// OpenUI dashboard/react-ui inject component CSS into runtime <style> tags.
// In the Tauri exe those tags are CSP-blocked (Tauri adds a nonce to
// style-src, which nullifies 'unsafe-inline' for style elements) — cards
// rendered unstyled while external app.css + inline style attrs worked.
// Mirror any blocked style tag into a constructable stylesheet (not
// CSP-gated) and keep it in sync as libraries append rules.
(function mirrorBlockedStyles() {
  if (typeof document === "undefined" || !("adoptedStyleSheets" in document) ||
      typeof CSSStyleSheet === "undefined") return;
  const mirrored = new WeakMap();
  const sync = tag => {
    try {
      const text = tag.textContent || "";
      if (text.trim().length < 10) return;
      let rules = -1;
      try { rules = tag.sheet ? tag.sheet.cssRules.length : -1; } catch { rules = 0; }
      if (rules > 0) return; // tag applied normally (web) — no mirror needed
      let sheet = mirrored.get(tag);
      if (!sheet) {
        sheet = new CSSStyleSheet();
        mirrored.set(tag, sheet);
        document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
        new MutationObserver(() => sync(tag))
          .observe(tag, { childList: true, characterData: true, subtree: true });
      }
      if (sheet.__dpsText !== text) { sheet.__dpsText = text; sheet.replaceSync(text); }
    } catch {}
  };
  const scan = () => document.querySelectorAll("style").forEach(sync);
  scan();
  new MutationObserver(scan).observe(document.documentElement,
    { childList: true, subtree: true });
  // goober writes on a microtask + libraries may append later; cheap re-scans
  [0, 50, 250, 1000, 3000].forEach(t => setTimeout(scan, t));
})();

const params = new URLSearchParams(location.search);
const initialLiveUrl = params.get("live") || (typeof window !== "undefined" ? window.__DPSPULSE_LIVE__ : null);

// ---------- Tauri native bridge (absent on web: behavior identical) ----------
// Native shell contract (snake_case commands, all return value optional —
// a bootstrap-shaped object, a bare live-url/folder string, or null for
// success-with-no-info; picker cancel = false or { cancelled: true }.
// Every field below is read defensively under its common aliases):
//   bootstrap()                    -> { live_url, log_folder, past_paused,
//                                       overlay, startup_mode, web_sync_url,
//                                       past_file, status, ... }
//   open_past_log()                -> native picker; chosen file is WATCHED,
//                                       fresh Past snapshots arrive over the
//                                       live socket (m.past), like companion
//   choose_log_folder()            -> native folder picker (watched folder)
//   set_past_paused({ paused })    -> pause/resume Past Log live updates
//   set_overlay({ enabled })       -> always-on-top overlay on/off
//   open_web_sync()                -> open dpspulse.vercel.app/?live=… in browser
//   set_startup_mode({ mode })     -> "live" | "existing" | "last-fight"
//                                     (companion StartMode::as_str values)
const isTauri = typeof window !== "undefined" &&
  (!!window.__TAURI__ || !!window.__TAURI_INTERNALS__);
const tauriInvoke = (cmd, args) => {
  const t = typeof window !== "undefined" ? window.__TAURI__ : null;
  const invoke = (t && t.core && t.core.invoke) || (t && t.invoke) ||
    (typeof window !== "undefined" && window.__TAURI_INTERNALS__ &&
      window.__TAURI_INTERNALS__.invoke) || null;
  if (!invoke) return Promise.reject(new Error("Tauri bridge unavailable"));
  return invoke(cmd, args || {});
};
// Normalize a native return (bootstrap / any command) into known fields.
// Unknown/absent fields stay undefined so callers only apply what arrived.
function tauriInfoOf(res) {
  if (res == null || res === false) return { cancelled: res === false };
  if (typeof res === "string")
    return /^(wss?|https?):\/\//.test(res) ? { liveUrl: res } : { logFolder: res };
  if (typeof res !== "object") return {};
  const o = { ...res, ...(res.settings && typeof res.settings === "object" ? res.settings : {}),
    ...(res.config && typeof res.config === "object" ? res.config : {}) };
  const pick = (...keys) => { for (const k of keys) if (o[k] !== undefined && o[k] !== null) return o[k]; };
  const bool = v => v === undefined ? undefined : !!v;
  const live = pick("live_url", "liveUrl", "live", "ws_url", "wsUrl", "url");
  const web = pick("web_sync_url", "webSyncUrl", "web_url", "webUrl");
  return {
    cancelled: bool(pick("cancelled", "canceled")),
    liveUrl: live && /^wss?:\/\//.test(String(live)) ? live : undefined,
    logFolder: pick("log_folder", "logFolder", "folder", "log_dir", "logDir"),
    pastFile: pick("past_file", "pastFile", "file", "path"),
    pastPaused: bool(pick("past_paused", "pastPaused", "paused")),
    overlay: bool(pick("overlay", "overlay_enabled", "overlayEnabled", "show_overlay", "showOverlay")),
    startupMode: pick("startup_mode", "startupMode", "start_mode", "startMode", "mode"),
    webSyncUrl: web || (live && /^https?:\/\//.test(String(live)) ? live : undefined),
    status: pick("status", "message"),
    error: pick("error", "source_error"),
    transport: pick("transport"),
    scanStatus: pick("scan_status", "scanStatus"),
    autoFound: bool(pick("auto_found", "autoFound")),
    snapshot: pick("snapshot"),
  };
}
const STARTUP_MODES = [
  ["live", "Live from now — starts at 0, only new combat counts"],
  ["existing", "Parse existing + continue live — old log in Past, new in Live"],
  ["last-fight", "Last fight only + live — final fight of old log in Past"],
];
// OpenUI dashboard-library tokens (installed defaultThemes, indigo-led):
// series1 indigo drives area/bar/donut/segmented/leaderboard + hover tooltips.
const themeBase = { radius: "18px", radiusMd: "14px", radiusSm: "10px",
  spaceXs: "8px", spaceSm: "12px", spaceMd: "16px", spaceLg: "20px", spaceXl: "24px", space2xl: "36px" };
const lightTheme = { ...themeBase, page: "#f5f5f7", surface: "#ffffff",
  surfaceSubtle: "rgba(94,92,230,0.05)", border: "rgba(0,0,0,0.08)", borderStrong: "rgba(0,0,0,0.14)",
  ink: "#1d1d1f", inkSecondary: "rgba(29,29,31,0.72)", inkMuted: "rgba(29,29,31,0.56)", grid: "rgba(0,0,0,0.06)",
  accent: "#5e5ce6", accentInk: "#ffffff",
  series1: "#5e5ce6", series2: "#30b0c7", series3: "#ff9f0a", series4: "#ff375f",
  series5: "#0a84ff", series6: "#ff6b35", series7: "#bf5af2", series8: "#32ade6",
  good: "#047857", goodMark: "#0d9488", warning: "#b45309", info: "#0284c7",
  areaWash: "0.14", areaDot: "0.45",
  shadow: "0 1px 2px rgba(0,0,0,0.03), 0 8px 24px -12px rgba(0,0,0,0.08)",
  shadowPop: "0 8px 24px -10px rgba(0,0,0,0.16)" };
const darkTheme = { ...themeBase, page: "#0b1220", surface: "#111a2e",
  surfaceSubtle: "rgba(129,140,248,0.08)", border: "rgba(148,163,184,0.16)", borderStrong: "rgba(148,163,184,0.28)",
  ink: "#f1f5f9", inkSecondary: "rgba(241,245,249,0.82)", inkMuted: "rgba(241,245,249,0.70)",
  grid: "rgba(148,163,184,0.12)", accent: "#818cf8", accentInk: "#0b1220",
  series1: "#818cf8", series2: "#2dd4bf", series3: "#fbbf24", series4: "#fb7185",
  series5: "#38bdf8", series6: "#fb923c", series7: "#a78bfa", series8: "#22d3ee",
  areaWash: "0.06", areaDot: "0.16",
  shadow: "0 4px 14px -6px rgba(0,0,0,0.5)",
  shadowPop: "0 12px 32px -10px rgba(0,0,0,0.65)" };
const uiLight = createTheme({ background: "#f5f5f7", foreground: "#ffffff",
  textNeutralPrimary: "#1d1d1f", interactiveAccentDefault: "#5e5ce6",
  interactiveAccentHover: "#4a48c4", textAccentPrimary: "#ffffff",
  borderDefault: "rgba(0,0,0,0.10)", radiusM: "12px" });
const uiDark = createTheme({ background: "#0b1220", foreground: "#111a2e",
  textNeutralPrimary: "#f1f5f9", interactiveAccentDefault: "#818cf8",
  interactiveAccentHover: "#a5b4fc", textAccentPrimary: "#0b1220",
  borderDefault: "rgba(148,163,184,0.22)", radiusM: "10px" });
// Host chrome follows the same tokens + Inter scale (12/13/14/16/20/28).
// Animated number: eases from previous value (live ticks + first build-in).
function AnimatedNumber({ value, format }) {
  const [shown, setShown] = React.useState(0);
  const prev = React.useRef(0);
  React.useEffect(() => {
    const from = prev.current, to = Number.isFinite(+value) ? +value : 0;
    if (from === to) { setShown(to); return; }
    let raf; const t0 = performance.now(), dur = from === 0 ? 400 : 320;
    const tick = t => {
      const k = Math.min(1, (t - t0) / dur), e = 1 - Math.pow(1 - k, 3);
      setShown(from + (to - from) * e);
      if (k < 1) raf = requestAnimationFrame(tick); else prev.current = to;
    };
    raf = requestAnimationFrame(tick);
    return () => { cancelAnimationFrame(raf); prev.current = to; };
  }, [value]);
  return <span className="dps-num">{format ? format(shown) : Math.round(shown).toLocaleString("en-US")}</span>;
}

// ---------- defensive data helpers ----------
const A = a => (Array.isArray(a) ? a : []);
const O = o => (o && typeof o === "object" ? o : {});
const n = v => (Number.isFinite(+v) ? +v : 0);
const s = v => (v == null ? "" : String(v));
const sum = (a, f) => A(a).reduce((t, x) => t + n(f ? f(x) : x), 0);
const pkey = p => s(p.name) + "|" + s(p.handle);
const div = (a, b) => (b > 0 ? a / b : 0);

// ---------- formats: 5.1B · 13,548 · 67m 41s · 46.4% ----------
const fmtC = v => {
  const a = Math.abs(n(v));
  if (a >= 1e9) return (v / 1e9).toFixed(1) + "B";
  if (a >= 1e6) return (v / 1e6).toFixed(1) + "M";
  if (a >= 1e3) return (v / 1e3).toFixed(1) + "K";
  return String(Math.round(n(v)));
};
const fmtN = v => Math.round(n(v)).toLocaleString("en-US");
const fmtDur = sec => { // 67m 41s (total minutes, NW Hub style)
  sec = Math.max(0, Math.round(n(sec)));
  return Math.floor(sec / 60) + "m " + String(sec % 60).padStart(2, "0") + "s";
};
const fmtClock = sec => Math.floor(n(sec) / 60) + ":" + String(Math.floor(n(sec) % 60)).padStart(2, "0");
const fmtPct = rate => (100 * n(rate)).toFixed(1) + "%";        // rate 0..1
const fmtShare = (v, total) => (total > 0 ? (100 * v / total).toFixed(1) : "0.0") + "%";
// NW Hub-style icons: wiki-sourced power/class art embedded offline, initials fallback
const normIcon = v => s(v).toLowerCase().replace(/[^a-z0-9]/g, "").replace(/rank\d+$/, "");
const powerIconSrc = name => ICONS.powers[normIcon(name)] || null;
const classIconSrc = cls => ICONS.classes[s(cls)] || null;
const CAT_COLOR = {"At-Wills":"#0284c7","Encounters":"#4f46e5","Dailies":"#b45309","Artifacts":"#ea580c","Mount":"#9333ea","Belt":"#db2777","Pet":"#15803d","Proc":"#64748b","DoT":"#0f766e","Unknown":"#64748b"};
function PowerIcon({name, category, pet, size}) {
  const src = powerIconSrc(name); const sz = size || 28;
  if (src) return <img src={src} alt="" loading="lazy" decoding="async" title={name} width={sz} height={sz}
    style={{width:sz,height:sz,borderRadius:6,objectFit:"cover",flex:"0 0 auto",border:"1px solid rgba(0,0,0,.12)"}} />;
  const initials = s(name).split(/\s+/).filter(Boolean).slice(0,2).map(w=>w[0]).join("").toUpperCase() || "?";
  return <span title={name} style={{width:sz,height:sz,borderRadius:6,flex:"0 0 auto",display:"inline-flex",
    alignItems:"center",justifyContent:"center",fontSize:Math.max(9,sz*0.36),fontWeight:700,color:"#fff",
    background:CAT_COLOR[catKey(category)]||"#94a3b8"}}>{pet?"🐾":initials}</span>;
}
function ClassIcon({cls, size}) {
  const src = classIconSrc(cls); const sz = size || 24;
  if (src) return <img src={src} alt="" loading="lazy" decoding="async" title={cls} width={sz} height={sz}
    style={{width:sz,height:sz,borderRadius:"50%",objectFit:"cover",flex:"0 0 auto",border:"1px solid rgba(0,0,0,.12)"}} />;
  return <span title={cls} style={{width:sz,height:sz,borderRadius:"50%",flex:"0 0 auto",display:"inline-flex",
    alignItems:"center",justifyContent:"center",fontSize:11,fontWeight:700,color:"#fff",background:"#111"}}>{s(cls)[0]||"?"}</span>;
}

// ---------- OpenUI Lang builders (dashboard-library) ----------
const q = v => JSON.stringify(s(v));
const arr = a => "[" + a.join(", ") + "]";
const strs = a => arr(A(a).map(q));
const nums = a => arr(A(a).map(v => Math.round(n(v) * 1000) / 1000));
const FC = '{type: "compact", decimals: 1}';   // 5.1B
const FN = '{type: "number", decimals: 0}';    // 13,548
const FP = '{type: "percent", decimals: 1}';   // value already in % -> 46.4%
const FD = '"duration"';                        // 67m 41s
const FM = '{type: "multiplier", decimals: 2}';

const col = (label, values, kind, fmt, total) =>
  "Column(" + q(label) + ", " + (kind === "number" || kind === "bar" || kind === "progress" ? nums(values) : strs(values)) +
  ", " + (kind ? q(kind) : "null") + ", " + (fmt || "null") +
  (total ? ", null, null, " + q(total) : "") + ")";
// cols: [{label, values, kind, fmt, total}] — placeholder row when empty
function tbl(cols, pageSize, totals) {
  const rows = cols.length ? A(cols[0].values).length : 0;
  const cs = cols.map(c => {
    let vals = A(c.values);
    if (!rows) vals = [c.kind === "number" || c.kind === "bar" ? 0 : "—"];
    return col(c.label, vals, c.kind, c.fmt, c.total);
  });
  return "Table(" + arr(cs) + ", " + (pageSize || Math.max(rows, 1)) + ", " + (totals ? "true" : "false") + ")";
}
const kpi = (label, value, fmt, hint) =>
  "Kpi(" + q(label) + ", " + (typeof value === "string" ? q(value) : Math.round(n(value) * 1000) / 1000) +
  ", " + (fmt || "null") + (hint ? ", null, null, " + q(hint) : "") + ")";
const kpis = items => "Kpis(" + arr(items) + ")";
const card = (title, content, width, subtitle) =>
  "Card(" + q(title) + ", " + arr(content) + ", " + q(width || "full") + (subtitle ? ", " + q(subtitle) : "") + ")";
const row = cards => "Row(" + arr(cards) + ")";
const section = (title, rows, desc) =>
  "Section(" + q(title) + ", " + arr(rows) + (desc ? ", " + q(desc) : "") + ")";
const dash = sections => "root = Dashboard(" + arr(sections) + ")";
const series = (name, values) => "Series(" + q(name) + ", " + nums(values) + ")";
const timeSeries = (labels, sers, type) =>
  "TimeSeries(" + strs(labels) + ", " + arr(sers) + ", " + q(type || "area") + ", " + FC + ")";
const bars = (labels, sers, orientation, stacked) =>
  "Bars(" + strs(A(labels).length ? labels : ["—"]) + ", " +
  arr(A(labels).length ? sers : [series("—", [0])]) + ", " + FC + ", " + q(orientation || "horizontal") +
  (stacked ? ", true" : "") + ")";
const donut = (labels, values, center) =>
  "Donut(" + strs(A(labels).length ? labels : ["—"]) + ", " + nums(A(labels).length ? values : [0]) +
  ", " + FC + (center ? ", " + q(center) : "") + ")";
const segBar = (labels, values) =>
  "SegmentedBar(" + strs(A(labels).length ? labels : ["—"]) + ", " + nums(A(labels).length ? values : [0]) + ", " + FC + ")";
const leaderboard = (labels, values) =>
  "Leaderboard(" + strs(A(labels).length ? labels : ["—"]) + ", " + nums(A(labels).length ? values : [0]) + ", " + FC + ")";
const keyVals = pairs =>
  "KeyValues(" + arr(pairs.map(p =>
    "KeyValue(" + q(p[0]) + ", " + (typeof p[1] === "string" ? q(p[1]) : Math.round(n(p[1]) * 1000) / 1000) +
    (p[2] ? ", " + p[2] : "") + ")")) + ")";
const heatmap = (rowsL, colsL, values) =>
  "Heatmap(" + strs(A(rowsL).length ? rowsL : ["—"]) + ", " + strs(colsL) + ", " +
  nums(A(rowsL).length ? values : A(colsL).map(() => 0)) + ", " + FN + ", true, null, \"count\")";
const smallMultiples = (labels, sers, columns) =>
  "SmallMultiples(" + strs(labels) + ", " +
  arr(A(sers).length ? sers : [series("—", A(labels).map(() => 0))]) +
  ", \"area\", " + FC + ", " + (columns || 2) + ")";

// react-ui Lang (accordions / tags / callouts)
const uiTable = cols => { // cols: [{label, values, numeric}]
  const empty = !cols.length || !A(cols[0].values).length;
  return "Table(" + arr(cols.map(c =>
    "Col(" + q(c.label) + ", " + (c.numeric ? nums(empty ? [0] : c.values) : strs(empty ? ["—"] : c.values)) +
    (c.numeric ? ", \"number\"" : "") + ")")) + ")";
};
const accordionLang = items => // items: [{id, title, contentExpr}]
  "root = Stack([acc])\nacc = Accordion(" + arr(items.map((it, i) => "it" + i)) + ")\n" +
  items.map((it, i) => "it" + i + " = AccordionItem(" + q(it.id) + ", " + q(it.title) + ", [" + it.content + "])").join("\n");
const tagLang = (title, tags) =>
  "root = Stack([t, tg])\nt = TextContent(" + q(title) + ", \"large-heavy\")\ntg = TagBlock(" + strs(tags) + ")";

// ---------- categories ----------
const ROT_CATS = ["At-Wills", "Encounters", "Dailies", "Artifacts", "Mount", "Belt", "DoT", "Proc", "Pet", "Unknown"];
function catKey(c) {
  const x = s(c).toLowerCase();
  if (/at.?will/.test(x)) return "At-Wills";
  if (x.includes("encounter")) return "Encounters";
  if (x.includes("daily") || x.includes("dailies")) return "Dailies";
  if (x.includes("artifact")) return "Artifacts";
  if (x.includes("mount")) return "Mount";
  if (x.includes("belt")) return "Belt";
  if (x.includes("dot") || x.includes("over time")) return "DoT";
  if (x.includes("pet") || x.includes("companion") || x.includes("summon")) return "Pet";
  if (x.includes("proc")) return "Proc";
  if (x.includes("unknown")) return "Unknown";
  return s(c) || "Unknown";
}
const encLabel = e =>
  "#" + n(e.id) + " " + (s(e.name) || "Encounter") + (n(e.extra) ? " +" + n(e.extra) : "") +
  (s(e.class).toLowerCase() === "boss" ? " 🔥" : "");
const isBoss = e => s(e.class).toLowerCase() === "boss";
const outcomeLabel = e => ({ KillDetected: "✅ Kill (detected)", WipeDetected: "💀 Wipe (detected)",
  Kill: "✅ Kill", Wipe: "💀 Wipe" }[s(e.outcome)] || "");
// Approx debuff windows (port of core debuff_windows_approx): debuffs are
// NOT in the log; 5s buckets whose avg multiplier >= 1.25x overall mean,
// adjacent merged. Always labelled approx in UI.
function debuffWindowsApprox(acts, opts) {
  const o = opts || {};
  const buckets = new Map(); let td = 0, tb = 0; const mults = [];
  A(acts).forEach(a => { if (a.base > 0) { const i = Math.floor(a.t_rel / 5);
    const b = buckets.get(i) || [0, 0]; b[0] += a.damage; b[1] += a.base; buckets.set(i, b);
    td += a.damage; tb += a.base; mults.push(a.damage / a.base); } });
  if (!tb) return [];
  // Baseline: weighted mean (default) or p10 = 10th-percentile cast
  // multiplier (NW Hub-style low baseline; debuffs still not in log).
  let baseline = td / tb;
  if (o.baseline === "p10" && mults.length) {
    const sorted = [...mults].sort((a, b) => a - b);
    baseline = sorted[Math.min(sorted.length - 1, Math.floor(0.10 * sorted.length))];
  }
  const th = (o.threshold || 1.25) * baseline;
  const hot = [...buckets.entries()].filter(([, b]) => b[1] > 0 && b[0] / b[1] >= th)
    .map(([i]) => i).sort((a, b) => a - b);
  const out = [];
  hot.forEach(i => { const st = i * 5, last = out[out.length - 1];
    if (last && Math.abs(st - last[1]) < 1e-9) last[1] = st + 5; else out.push([st, st + 5]); });
  return out;
}
const inWindow = (t, wins) => wins.some(([a, b]) => t >= a && t <= b);
function nearestWindowOffset(t, wins) {
  let best = null;
  wins.forEach(([a, b]) => { const off = t >= a && t <= b ? 0 : t < a ? t - a : t - b;
    if (Math.abs(off) <= 15 && (best === null || Math.abs(off) < Math.abs(best))) best = off; });
  return best;
}
const lsGet = (k, d) => { try { const v = localStorage.getItem("dpspulse-" + k);
  return v === null ? d : JSON.parse(v); } catch { return d; } };
const lsSet = (k, v) => { try { localStorage.setItem("dpspulse-" + k, JSON.stringify(v)); } catch {} };

// downsample a per-bucket series to <= maxPts points (average), with time labels
function downsample(values, bucketS, maxPts, startS) {
  const vals = A(values).map(n);
  if (!vals.length) return { labels: ["0:00"], values: [0] };
  const stride = Math.max(1, Math.ceil(vals.length / (maxPts || 160)));
  const labels = [], out = [];
  for (let i = 0; i < vals.length; i += stride) {
    const chunk = vals.slice(i, i + stride);
    out.push(sum(chunk) / chunk.length);
    labels.push(fmtClock(n(startS) + i * n(bucketS || 5)));
  }
  return { labels, values: out };
}

// ---------- snapshot normalization (detail v2, or live v1 fallback) ----------
function normPlayer(p, detail) {
  p = O(p);
  const powers = detail ? A(p.powers) : A(p.top_powers).map(t => ({ name: t.name, damage: t.damage, category: "Unknown", pet: false, hits: 0 }));
  return {
    name: s(p.name) || "—", handle: s(p.handle).replace(/^@+/,""), class: s(p.class) || "?",
    damage: n(p.damage), dps: n(p.dps), combat_dps: n(p.combat_dps),
    duration_s: n(p.duration_s) || div(n(p.damage), n(p.dps)),
    in_combat_s: n(p.in_combat_s) || div(n(p.damage), n(p.combat_dps)),
    hits: n(p.hits), crit_rate: n(p.crit_rate), ca_rate: n(p.ca_rate),
    avg_mult: n(p.avg_mult), max_hit: n(p.max_hit), max_hit_power: s(p.max_hit_power),
    healing: n(p.healing), incoming: n(p.incoming), shielded: n(p.shielded),
    deaths: n(p.deaths), kills: n(p.kills), encounters: n(p.encounters),
    powers: powers.map(w => ({
      name: s(w.name) || "—", category: s(w.category) || "Unknown", pet: !!w.pet,
      damage: n(w.damage), hits: n(w.hits), crit_rate: n(w.crit_rate), ca_rate: n(w.ca_rate),
      avg: n(w.avg) || div(n(w.damage), n(w.hits)), max: n(w.max), base: n(w.base),
    })),
    healing_powers: A(p.healing_powers).map(w => ({ name: s(w.name), amount: n(w.amount), hits: n(w.hits), max: n(w.max) })),
    taken_by_source: A(p.taken_by_source).map(w => ({ source: s(w.source), power: s(w.power), hits: n(w.hits), damage: n(w.damage), max: n(w.max) })),
    taken_by_type: A(p.taken_by_type).map(w => ({ type: s(w.type), hits: n(w.hits), damage: n(w.damage), max: n(w.max) })),
    shielding_powers: A(p.shielding_powers).map(w => ({ name: s(w.name), amount: n(w.amount), hits: n(w.hits), max: n(w.max) })),
    death_log: A(p.death_log).map(d => ({ t_rel: n(d.t_rel), encounter: s(d.encounter), killer: s(d.killer) })),
    timeline: A(p.timeline).map(n),
    activations: A(p.activations).map(a => ({
      t_rel: n(a.t_rel), power: s(a.power), category: s(a.category) || "Unknown",
      damage: n(a.damage), base: n(a.base), crit: !!a.crit, flank: !!a.flank, deflected: !!a.deflected,
      hits: n(a.hits), dot: !!a.dot, cast: !!a.cast, resource: n(a.resource),
    })),
    incoming_timeline: A(p.incoming_timeline).map(n),
    raw_hits: A(p.raw_hits).map(h => ({ t_rel: n(h.t_rel), power: s(h.power), target: s(h.target),
      damage: n(h.damage), base: n(h.base), crit: !!h.crit, flank: !!h.flank, deflected: !!h.deflected })),
    heal_events: A(p.heal_events).map(e => ({ t_rel: n(e.t_rel), power: s(e.power), amount: n(e.amount) })),
    shield_events: A(p.shield_events).map(e => ({ t_rel: n(e.t_rel), power: s(e.power), amount: n(e.amount) })),
    taken_events: A(p.taken_events).map(e => ({ t_rel: n(e.t_rel), source: s(e.source),
      power: s(e.power), type: s(e.type), amount: n(e.amount) })),
    cast_markers: n(p.cast_markers),
    rescope_exact: p.rescope_exact !== false,
    dropped_events: O(p.dropped_events),
  };
}
function normalize(snap) {
  snap = O(snap);
  const d = O(snap.detail);
  const hasDetail = A(d.players).length > 0;
  const players = (hasDetail ? A(d.players) : A(snap.players)).map(p => normPlayer(p, hasDetail));
  let encounters = A(hasDetail ? d.encounters : snap.encounters).map(e => ({
    id: n(e.id), name: s(e.name), extra: n(e.extra), class: s(e.class) || "—",
    outcome: s(e.outcome), player_deaths: n(e.player_deaths), boss_killed: !!e.boss_killed,
    targets: A(e.targets).map(t => ({ name: s(t.name), internal: s(t.internal),
      damage: n(t.damage), hits: n(t.hits), boss: !!t.boss })),
    start_rel: n(e.start_rel), duration_s: n(e.duration_s), damage: n(e.damage), dps: n(e.dps),
    players: A(e.players).map(p => ({
      name: s(p.name), damage: n(p.damage), hits: n(p.hits), crits: n(p.crits), flanks: n(p.flanks),
      healing: n(p.healing), deaths: n(p.deaths),
      powers: A(p.powers).map(w => ({
        name: s(w.name), category: s(w.category) || "Unknown", pet: !!w.pet, damage: n(w.damage),
        hits: n(w.hits), crit_rate: n(w.crit_rate), ca_rate: n(w.ca_rate),
        avg: n(w.avg) || div(n(w.damage), n(w.hits)), max: n(w.max), base: n(w.base),
      })),
    })),
  }));
  if (!encounters.length && snap.encounter && n(snap.encounter.count)) {
    const e = O(snap.encounter);
    encounters = [{ id: n(e.id), name: s(e.name), extra: 0, class: s(e.state) || "live", start_rel: 0,
      duration_s: n(e.elapsed_s), damage: sum(players, p => p.damage), dps: 0, players: [] }];
  }
  return {
    hasDetail, players, encounters,
    pets: A(d.pets).map(p => ({ owner: s(p.owner), name: s(p.name), damage: n(p.damage), hits: n(p.hits),
      crit_rate: n(p.crit_rate), ca_rate: n(p.ca_rate), duration_s: n(p.duration_s), max_hit: n(p.max_hit),
      powers: A(p.powers).map(w => ({ name: s(w.name), category: s(w.category) || "Pet", pet: true,
        damage: n(w.damage), hits: n(w.hits), crit_rate: n(w.crit_rate), ca_rate: n(w.ca_rate),
        avg: n(w.avg) || div(n(w.damage), n(w.hits)), max: n(w.max), base: n(w.base) })) })),
    entities: O(d.entities),
    span_s: n(d.span_s), combat_time_s: n(d.combat_time_s) || n(snap.combat_time_s),
    idle_s: n(d.idle_s), bucket_s: n(d.bucket_s) || 5,
    types: O(d.types), flags: O(d.flags),
    dropped_samples: A(d.dropped_samples).map(s),
    unknown_powers: A(d.unknown_powers).map(u => ({ name: s(u.name), hits: n(u.hits) })),
    pet_attribution: A(d.pet_attribution).map(u => ({ owner: s(u.owner), pet: s(u.pet), damage: n(u.damage), hits: n(u.hits) })),
    evidence: A(d.evidence).map(e => ({ metric: s(e.metric), state: s(e.state), why: s(e.why) })),
    verification: O(d.verification),
    parse_health: O(snap.parse_health),
    encounter: O(snap.encounter),
  };
}

// rescope a detail player to one encounter (focus) and/or drop pet powers
function scopedPlayer(base, enc, petsIncluded) {
  let p;
  if (enc) {
    const ep = A(enc.players).find(x => x.name === base.name);
    const powers = ep ? ep.powers : [];
    const maxP = [...powers].sort((a, b) => b.damage - a.damage)[0] || {};
    p = { ...base, damage: ep ? ep.damage : 0, hits: ep ? ep.hits : 0,
      crit_rate: ep ? div(ep.crits, ep.hits) : 0, ca_rate: ep ? div(ep.flanks, ep.hits) : 0,
      duration_s: enc.duration_s, in_combat_s: enc.duration_s,
      healing: ep ? ep.healing : 0, deaths: ep ? ep.deaths : 0, encounters: ep ? 1 : 0,
      max_hit: Math.max(0, ...powers.map(w => w.max), 0), max_hit_power: s(maxP.name),
      powers,
      death_log: base.death_log.filter(dl => dl.encounter === s(enc.id) || dl.encounter === encLabel(enc) ||
        (dl.encounter && enc.name && (enc.name.startsWith(dl.encounter) || dl.encounter.startsWith(enc.name)))),
      activations: base.activations.filter(a => a.t_rel >= enc.start_rel && a.t_rel <= enc.start_rel + enc.duration_s),
      raw_hits: A(base.raw_hits).filter(h => h.t_rel >= enc.start_rel && h.t_rel <= enc.start_rel + enc.duration_s),
      _focus: enc };
    { const acts = p.activations.filter(a => a.base > 0);
      if (acts.length) p.avg_mult = sum(acts, a => a.damage) / sum(acts, a => a.base); }
    // Exact focus rescope of healing/taken/shielding from timestamped
    // events (older snapshots without events keep whole-parse rows).
    { const inW = e => e.t_rel >= enc.start_rel && e.t_rel <= enc.start_rel + enc.duration_s;
      const aggAmt = evs => { const m = new Map();
        evs.filter(inW).forEach(e => { const r = m.get(e.power) ||
          { name: e.power, amount: 0, hits: 0, max: 0 };
          r.amount += e.amount; r.hits++; r.max = Math.max(r.max, e.amount); m.set(e.power, r); });
        return [...m.values()]; };
      if (A(base.heal_events).length) { p.healing_powers = aggAmt(base.heal_events);
        p.healing = sum(p.healing_powers, w => w.amount); }
      if (A(base.shield_events).length) { p.shielding_powers = aggAmt(base.shield_events);
        p.shielded = sum(p.shielding_powers, w => w.amount); }
      if (A(base.taken_events).length) {
        const bySrc = new Map(), byType = new Map();
        base.taken_events.filter(inW).forEach(e => {
          const k = e.source + "|" + e.power;
          const r = bySrc.get(k) || { source: e.source, power: e.power, hits: 0, damage: 0, max: 0 };
          r.hits++; r.damage += e.amount; r.max = Math.max(r.max, e.amount); bySrc.set(k, r);
          const t = byType.get(e.type) || { type: e.type, hits: 0, damage: 0, max: 0 };
          t.hits++; t.damage += e.amount; t.max = Math.max(t.max, e.amount); byType.set(e.type, t);
        });
        p.taken_by_source = [...bySrc.values()]; p.taken_by_type = [...byType.values()];
        p.incoming = sum(p.taken_by_source, w => w.damage);
      }
      p._breakdownWholeParse = !(A(base.heal_events).length || A(base.taken_events).length);
    }
    p.dps = div(p.damage, p.duration_s); p.combat_dps = p.dps;
  } else p = { ...base, _focus: null };
  if (!petsIncluded && p.powers.some(w => w.pet)) {
    const powers = p.powers.filter(w => !w.pet);
    const hits = sum(powers, w => w.hits);
    p = { ...p, powers, damage: sum(powers, w => w.damage), hits: hits || p.hits,
      crit_rate: hits ? sum(powers, w => w.crit_rate * w.hits) / hits : p.crit_rate,
      ca_rate: hits ? sum(powers, w => w.ca_rate * w.hits) / hits : p.ca_rate,
      activations: p.activations.filter(a => catKey(a.category) !== "Pet") };
    p.dps = div(p.damage, p.duration_s); p.combat_dps = div(p.damage, p.in_combat_s || p.duration_s);
  }
  return p;
}
const catTotals = powers => {
  const m = new Map();
  A(powers).forEach(w => { const k = catKey(w.category); m.set(k, (m.get(k) || 0) + w.damage); });
  return [...m.entries()].map(([cat, damage]) => ({ cat, damage })).sort((a, b) => b.damage - a.damage);
};

// ---------- download / copy ----------
function download(name, text, type) {
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([text], { type: type || "text/plain" }));
  a.download = name; document.body.appendChild(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(a.href), 2000);
}
const csvCell = v => '"' + s(v).replace(/"/g, '""') + '"';
const toCsv = rows => rows.map(r => r.map(csvCell).join(",")).join("\n");

// Worker: WASM parse off main thread, chunked progress, terminate = cancel. (unchanged)
const workerSrc = `
let ex = null;
async function init(b64) {
  const bin = atob(b64); const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  const { instance } = await WebAssembly.instantiate(bytes, {});
  ex = instance.exports;
}
onmessage = async (ev) => {
  const { type, b64, buf } = ev.data;
  try {
    if (type === "init") { await init(b64); postMessage({ type: "ready" }); return; }
    if (type === "parse") {
      if (!ex) await init(b64);
      ex.nw_reset();
      const data = new Uint8Array(buf); const CH = 1 << 20;
      for (let off = 0; off < data.length; off += CH) {
        const chunk = data.subarray(off, Math.min(off + CH, data.length));
        const ptr = ex.nw_alloc(chunk.length);
        new Uint8Array(ex.memory.buffer, ptr, chunk.length).set(chunk);
        ex.nw_feed(ptr, chunk.length);
        ex.nw_free(ptr, chunk.length);
        postMessage({ type: "progress", pct: Math.round(100 * Math.min(off + CH, data.length) / data.length) });
      }
      ex.nw_finish();
      const ptr = ex.nw_snapshot_ptr(), len = ex.nw_snapshot_len();
      const snap = JSON.parse(new TextDecoder().decode(new Uint8Array(ex.memory.buffer, ptr, len)));
      postMessage({ type: "done", snap });
    }
  } catch (err) { postMessage({ type: "error", message: String(err && err.message || err) }); }
};
`;

const CORE_TABS = ["Overview", "Timeline & Powers", "Damage Out", "Deaths"];
const EXTRA_TABS = ["Healing", "Damage Taken", "Shielding", "Timing", "Positioning", "Other"];

// Alive graph (NW Hub interaction parity, OpenUI tokens): crosshair +
// tooltip, legend toggle, drag-to-zoom window, click point -> pick time
// (encounter filter), animated draw-in. Series values are bucket DPS.
const CHART_COLORS = ["#5e5ce6", "#30b0c7", "#ff9f0a", "#ff375f", "#0a84ff", "#bf5af2"];
function AliveChart({ title, subtitle, seriesList, bucketS, startS, onPickTime, dark, height }) {
  const [hidden, setHidden] = React.useState({});
  const [hover, setHover] = React.useState(null); // index
  const [win, setWin] = React.useState(null);     // [i0,i1] zoom window
  const [drag, setDrag] = React.useState(null);   // [x0,x1] px fractions
  const ref = React.useRef(null);
  const all = seriesList.map((sr, i) => ({ ...sr, color: sr.color || CHART_COLORS[i % CHART_COLORS.length] }));
  const vis = all.filter(sr => !hidden[sr.name]);
  const len = Math.max(2, ...all.map(sr => sr.values.length));
  const i0 = win ? win[0] : 0, i1 = win ? win[1] : len - 1;
  const max = Math.max(1, ...vis.flatMap(sr => sr.values.slice(i0, i1 + 1)));
  const W = 1000, H = height || 260, PL = 8, PR = 8, PT = 14, PB = 26;
  const X = i => PL + (W - PL - PR) * (i - i0) / Math.max(1, i1 - i0);
  const Y = v => PT + (H - PT - PB) * (1 - v / max);
  const path = sr => sr.values.slice(i0, i1 + 1)
    .map((v, k) => (k ? "L" : "M") + X(i0 + k).toFixed(1) + " " + Y(v).toFixed(1)).join(" ");
  const fracOf = e => { const r = ref.current.getBoundingClientRect();
    return Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)); };
  const idxOf = f => Math.round(i0 + f * (i1 - i0));
  const tOf = i => (startS || 0) + i * (bucketS || 5);
  return (
    <div className="dps-card dps-chart" style={{ border: "1px solid " + (dark ? "rgba(148,163,184,.18)" : "rgba(0,0,0,.08)"),
      borderRadius: 18, background: dark ? "#111a2e" : "#fff", padding: "18px 20px 10px", margin: "16px 32px 0" }}>
      <div style={{ display: "flex", gap: 10, alignItems: "baseline", flexWrap: "wrap" }}>
        <span style={{ fontWeight: 700, fontSize: 16, letterSpacing: "-0.01em" }}>{title}</span>
        {subtitle && <span style={{ fontSize: 12, color: dark ? "rgba(245,245,247,.6)" : "rgba(29,29,31,.55)" }}>{subtitle}</span>}
        <span style={{ flex: 1 }} />
        {all.map(sr => (
          <button key={sr.name} className="dps-legend" aria-pressed={!hidden[sr.name]}
            title={(hidden[sr.name] ? "Show " : "Hide ") + sr.name}
            onClick={() => setHidden(h => ({ ...h, [sr.name]: !h[sr.name] }))}
            style={{ opacity: hidden[sr.name] ? 0.35 : 1 }}>
            <span style={{ background: sr.color }} />{sr.name}
          </button>))}
        {win && <button className="dps-legend" title="Reset zoom" onClick={() => setWin(null)}>Reset zoom</button>}
      </div>
      <div ref={ref} role="img" aria-label={title + ". Hover for values, drag to zoom, click to filter to that fight."}
        style={{ position: "relative", cursor: "crosshair", touchAction: "none", userSelect: "none" }}
        onPointerMove={e => { const f = fracOf(e); setHover(idxOf(f));
          if (drag) setDrag([drag[0], f]); }}
        onPointerLeave={() => { setHover(null); setDrag(null); }}
        onPointerDown={e => setDrag([fracOf(e), fracOf(e)])}
        onPointerUp={e => { const f = fracOf(e);
          if (drag && Math.abs(f - drag[0]) > 0.04) {
            const a = idxOf(Math.min(drag[0], f)), b = idxOf(Math.max(drag[0], f));
            if (b - a >= 2) setWin([a, b]);
          } else if (onPickTime) onPickTime(tOf(idxOf(f)));
          setDrag(null); }}>
        <svg viewBox={"0 0 " + W + " " + H} style={{ width: "100%", display: "block" }} preserveAspectRatio="none">
          {[0.25, 0.5, 0.75, 1].map(g => (
            <g key={g}><line x1={PL} x2={W - PR} y1={Y(max * g)} y2={Y(max * g)}
              stroke={dark ? "rgba(148,163,184,.14)" : "rgba(0,0,0,.06)"} />
            <text x={PL + 2} y={Y(max * g) - 4} fontSize="11"
              fill={dark ? "rgba(245,245,247,.55)" : "rgba(29,29,31,.5)"}>{fmtC(max * g)}</text></g>))}
          {vis.map(sr => (
            <g key={sr.name}>
              <path d={path(sr) + " L" + X(i1) + " " + Y(0) + " L" + X(i0) + " " + Y(0) + " Z"}
                fill={sr.color} opacity="0.10" className="dps-chart-area" />
              <path d={path(sr)} fill="none" stroke={sr.color} strokeWidth="2.4"
                strokeLinejoin="round" strokeLinecap="round" className="dps-chart-line" vectorEffect="non-scaling-stroke" />
            </g>))}
          {hover !== null && hover >= i0 && hover <= i1 && (
            <g><line x1={X(hover)} x2={X(hover)} y1={PT} y2={H - PB}
              stroke={dark ? "rgba(245,245,247,.45)" : "rgba(29,29,31,.35)"} strokeDasharray="3 3" />
            {vis.map(sr => <circle key={sr.name} cx={X(hover)} cy={Y(sr.values[hover] || 0)} r="4.5"
              fill={sr.color} stroke="#fff" strokeWidth="2" />)}</g>)}
          {drag && Math.abs(drag[1] - drag[0]) > 0.01 && (
            <rect x={Math.min(drag[0], drag[1]) * W} width={Math.abs(drag[1] - drag[0]) * W}
              y={PT} height={H - PT - PB} fill="rgba(94,92,230,.14)" />)}
          {[0, 0.25, 0.5, 0.75, 1].map(f => (
            <text key={f} x={PL + (W - PL - PR) * f} y={H - 6} fontSize="11" textAnchor={f === 0 ? "start" : f === 1 ? "end" : "middle"}
              fill={dark ? "rgba(245,245,247,.55)" : "rgba(29,29,31,.5)"}>
              {fmtClock(tOf(Math.round(i0 + f * (i1 - i0))))}</text>))}
        </svg>
        {hover !== null && hover >= i0 && hover <= i1 && (
          <div className="dps-chart-tip" style={{ left: "calc(" + (100 * (hover - i0) / Math.max(1, i1 - i0)) + "% )" }}>
            <b>{fmtClock(tOf(hover))}</b>
            {vis.map(sr => <span key={sr.name}><i style={{ background: sr.color }} />{sr.name} {fmtC(sr.values[hover] || 0)}</span>)}
            {onPickTime && <em>click = filter to this fight · drag = zoom</em>}
          </div>)}
      </div>
    </div>);
}

function App() {
  // Live vs History session modes (native parity): live companion stream
  // and uploaded-file parse are kept separately; switching loses neither.
  const [liveSnap, setLiveSnap] = React.useState(null);
  const [historySnap, setHistorySnap] = React.useState(null);
  // Full-detail snapshot (per-event arrays) is lazy: light 1Hz stream
  // for Home/Players/Encounters, detail only in detail views (5s).
  const [detailSnap, setDetailSnap] = React.useState(null); // {session, snap}
  const wsRef = React.useRef(null);
  // Tauri IPC transport state (exe NEVER uses WebSocket): fingerprint
  // delta poll + Past/detail fetch tracking + detail subscription.
  const ipcRef = React.useRef({ fp: "", curHist: -1, curGen: -1, sentHist: -2,
    sentGen: -2, parsing: false, lastPastAt: 0, detailAt: 0, detailKey: "", fails: 0 });
  const detailSubRef = React.useRef({ need: false, session: "history" });
  const [showRows, setShowRows] = React.useState(50);
  // liveUrl is state: web seeds it from ?live=/window.__DPSPULSE_LIVE__,
  // the Tauri shell supplies it async via invoke("bootstrap").
  const [liveUrl, setLiveUrl] = React.useState(initialLiveUrl);
  const [sessionMode, setSessionMode] = React.useState(initialLiveUrl ? "live" : "history");
  // Data-aware fallback: an empty snapshot object is truthy and used to
  // hide real data in the other session (0/0 regression 2026-12-29).
  const snapHasData = sn => A(O(O(sn).detail).players).length > 0 ||
    A(O(O(sn).detail).encounters).length > 0;
  const primarySnap = sessionMode === "live" ? liveSnap : historySnap;
  const secondarySnap = sessionMode === "live" ? historySnap : liveSnap;
  const lightSnap = snapHasData(primarySnap) ? primarySnap
    : (snapHasData(secondarySnap) ? secondarySnap : (primarySnap || secondarySnap));
  const [wantDetail, setWantDetail] = React.useState(false);
  const snap = (wantDetail && detailSnap && detailSnap.session === sessionMode)
    ? detailSnap.snap : lightSnap;
  const [fileName, setFileName] = React.useState("");
  const cachedTauri = null; // auto-scan every launch — folder never remembered
  const [status, setStatus] = React.useState(initialLiveUrl ? "Connecting live…"
    : isTauri ? "Scanning for your Neverwinter log folder…"
      : "Drop a combat log to parse it locally.");
  // Tauri-only native settings (never rendered / read on web).
  const [tauriInfo, setTauriInfo] = React.useState(() =>
    ({ logFolder: "", pastPaused: false, overlay: false, startupMode: "existing", webSyncUrl: "",
       ...(cachedTauri || {}) }));
  const [pct, setPct] = React.useState(null);
  const [drag, setDrag] = React.useState(false);
  const [mode, setMode] = React.useState(() => lsGet("mode", "light")); // native default light; choice persists
  const [tab, setTab] = React.useState("dashboard");         // dashboard | players | encounters | diagnostics
  const [fewer, setFewer] = React.useState(() => lsGet("fewer2", true));
  const [moreTabs, setMoreTabs] = React.useState(false); // +4 more expansion (native)
  const [leftNav, setLeftNav] = React.useState(() => lsGet("leftNav", true));
  const [navOpen, setNavOpen] = React.useState({ Overview: true, Combat: true, Advanced: false });
  const [rail, setRail] = React.useState(false); // icon-rail sidebar
  const [view, setView] = React.useState("party");           // party | compare | player | rotation | pet
  const [petKey, setPetKey] = React.useState(null);
  const [splitPets, setSplitPets] = React.useState(false);
  const [sort, setSort] = React.useState({ key: "damage", dir: -1 });
  const [compareSel, setCompareSel] = React.useState([]);
  const [detailKey, setDetailKey] = React.useState(null);
  const [playerTab, setPlayerTab] = React.useState("Overview");
  const [petsIncluded, setPetsIncluded] = React.useState(true);
  const [comparePets, setComparePets] = React.useState(true);
  const [playerFocus, setPlayerFocus] = React.useState(null);
  const [compareFocus, setCompareFocus] = React.useState(null);
  const [showNonBoss, setShowNonBoss] = React.useState(false);
  const [encFilter, setEncFilter] = React.useState([]);      // encounter ids filtering party
  const [encChecked, setEncChecked] = React.useState([]);
  const [encClass, setEncClass] = React.useState("All");
  const [encSort, setEncSort] = React.useState("id");
  const [segMode, setSegMode] = React.useState("encounter"); // encounter|boss|1m|5m|15m|session — 24h breakdown
  const [compareSub, setCompareSub] = React.useState("DPS Timeline");
  const [compareActCat, setCompareActCat] = React.useState("All");
  const [compareActPower, setCompareActPower] = React.useState("All");
  const [dmgCat, setDmgCat] = React.useState("All");
  const [takenMode, setTakenMode] = React.useState("source");
  const [tlCats, setTlCats] = React.useState(["All"]);
  const [tlMode, setTlMode] = React.useState("dps"); // dps | buff (CA/Crit cast rate)
  const [timingEnc, setTimingEnc] = React.useState(false);
  const [rotCats, setRotCats] = React.useState(() => lsGet("rotCats2", [])); // NW Hub: SHOW chips all off by default
  const [rotShowDebuff, setRotShowDebuff] = React.useState(() => lsGet("rotDebuff", true));
  const [debuffBaseline, setDebuffBaseline] = React.useState(() => lsGet("debuffBaseline", "p10"));
  const [debuffScope, setDebuffScope] = React.useState(() => lsGet("debuffScope", "party")); // party|player|power|target
  const [debuffThreshold, setDebuffThreshold] = React.useState(() => lsGet("debuffThreshold", 1.25));
  const [debuffPower, setDebuffPower] = React.useState("");
  const [debuffTarget, setDebuffTarget] = React.useState("");
  const [caMult, setCaMult] = React.useState(() => lsGet("caMult", 1.15));
  const [assumedCd, setAssumedCd] = React.useState(() => lsGet("assumedCd", 12));
  const [combinedLabel, setCombinedLabel] = React.useState("");
  const debuffOpts = { baseline: debuffBaseline, threshold: debuffThreshold };
  const [rotSettings, setRotSettings] = React.useState(false);
  const [rotHover, setRotHover] = React.useState(null);
  const [zoom, setZoom] = React.useState(100);
  const [rotStart, setRotStart] = React.useState(0);
  const [copied, setCopied] = React.useState("");
  const [mobQuery, setMobQuery] = React.useState("");
  const [encGroup, setEncGroup] = React.useState("class"); // class | mob
  const [expandedEnc, setExpandedEnc] = React.useState(null);
  const [drillPower, setDrillPower] = React.useState(null);
  const [tlChip, setTlChip] = React.useState("All");
  const [compareActSort, setCompareActSort] = React.useState("time");
  const [helpId, setHelpId] = React.useState(null);   // ? help popup id
  const [tourStep, setTourStep] = React.useState(null); // guided tour overlay step | null
  const [settingsOpen, setSettingsOpen] = React.useState(false); // corner Settings menu
  const [sessionsOpen, setSessionsOpen] = React.useState(false); // live sessions list
  const [textSize, setTextSize] = React.useState(() => lsGet("textSize", "A")); // A | A+ | A++
  const tourAutoRef = React.useRef(false);
  // tauriInfo (log folder) is session-only: auto-scan finds it each launch.
  React.useEffect(() => { lsSet("mode", mode); }, [mode]);
  React.useEffect(() => { lsSet("fewer2", fewer); }, [fewer]);
  React.useEffect(() => { lsSet("leftNav", leftNav); }, [leftNav]);
  React.useEffect(() => { lsSet("textSize", textSize); }, [textSize]);
  React.useEffect(() => { lsSet("rotCats2", rotCats); }, [rotCats]);
  React.useEffect(() => { lsSet("rotDebuff", rotShowDebuff); }, [rotShowDebuff]);
  React.useEffect(() => { lsSet("debuffBaseline", debuffBaseline); }, [debuffBaseline]);
  React.useEffect(() => { lsSet("debuffScope", debuffScope); }, [debuffScope]);
  React.useEffect(() => { lsSet("debuffThreshold", debuffThreshold); }, [debuffThreshold]);
  React.useEffect(() => { lsSet("caMult", caMult); }, [caMult]);
  React.useEffect(() => { lsSet("assumedCd", assumedCd); }, [assumedCd]);
  React.useEffect(() => { // Ctrl+1..6 sections (Alt+1..6 fallback: Chrome reserves Ctrl+digit for tabs)
    const go = [() => { setTab("dashboard"); setView("party"); },
      () => { setTab("players"); setView("party"); },
      () => setTab("encounters"),
      () => { setTab("players"); setView("compare"); },
      () => { setTab("players"); setView("rotation"); },
      () => { setMoreTabs(true); setTab("diagnostics"); }];
    const onKey = e => {
      if (e.key === "Escape") { setSettingsOpen(false); setSessionsOpen(false); setHelpId(null); setTourStep(null); lsSet("tourSeen", true); return; }
      if ((e.ctrlKey || e.altKey) && !e.metaKey && /^[1-6]$/.test(e.key)) {
        e.preventDefault(); go[+e.key - 1]();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
  const workerRef = React.useRef(null);
  const fileRef = React.useRef(null);
  const pastUploadedRef = React.useRef(false); // user-uploaded Past Log wins over companion sync
  const [pastStatus, setPastStatus] = React.useState("");
  const [nativeParse, setNativeParse] = React.useState(null);
  const [errorBanner, setErrorBanner] = React.useState(""); // never silent-fail // {pct,file,lines} background Past Log parse
  const dark = mode === "dark";

  const resetViews = () => {
    setTab("dashboard"); setView("party"); setCompareSel([]); setDetailKey(null);
    setEncFilter([]); setEncChecked([]); setPlayerFocus(null); setCompareFocus(null);
    setPlayerTab("Overview"); setDmgCat("All"); setZoom(100); setRotStart(0);
  };

  const parseBuffer = React.useCallback((buf, name) => {
    setStatus("Parsing " + name + " in your browser (WASM worker)…");
    setPct(0);
    if (workerRef.current) workerRef.current.terminate();
    const w = new Worker(URL.createObjectURL(new Blob([workerSrc], { type: "text/javascript" })));
    workerRef.current = w;
    w.onmessage = ev => {
      const m = ev.data;
      if (m.type === "progress") setPct(m.pct);
      else if (m.type === "done") {
        pastUploadedRef.current = true;
        setHistorySnap(m.snap); setSessionMode("history"); setPct(null); setFileName(name); resetViews();
        setStatus("Done · " + name + " · " + m.snap.parse_health.parsed.toLocaleString() + " parsed, " +
          m.snap.parse_health.dropped + " dropped · parsed in your browser, file never leaves this device.");
      } else if (m.type === "error") { setPct(null); setStatus("Parse failed: " + m.message); }
    };
    w.onerror = e => { setPct(null); setStatus("Worker failed: " + e.message); };
    w.postMessage({ type: "parse", b64: WASM_B64, buf }, [buf]);
  }, []);

  const onFile = f => { if (f) f.arrayBuffer().then(buf => parseBuffer(buf, f.name)); };

  // ---------- Tauri native bridge actions (web: never called) ----------
  // One snapshot applier for BOTH transports: Tauri IPC (exe) and
  // WebSocket (web sync only). Identical payload shape.
  const applySnapshot = m => {
    if (!m || m.type !== "snapshot") return;
    // Seq guard: a stale Bootstrap snapshot (generated before/during a
    // Past parse, applied after a poll delivered final Past) must never
    // regress curHist/curGen/sent* — that deadlocked Past empty forever
    // (2026-12-29 regression). Snapshots carry monotonic seq.
    if (typeof m.seq === "number") {
      if (m.seq <= (ipcRef.current.lastSeq || 0)) return;
      ipcRef.current.lastSeq = m.seq;
    }
    ipcRef.current.gotData = true;
    if (m.fingerprint) ipcRef.current.fp = String(m.fingerprint);
    if (typeof m.history_lines === "number") ipcRef.current.curHist = m.history_lines;
    if (typeof m.past_generation === "number") ipcRef.current.curGen = m.past_generation;
    ipcRef.current.parsing = !!m.parse_active;
    if (m.source_error !== undefined) setErrorBanner(s(m.source_error));
    setLiveSnap(prev => (prev && prev.seq === m.seq && !m.past) ? prev : m);
    if (O(m.detail).events) setDetailSnap({ session: "live", snap: m });
    if (m.past && O(O(m.past).detail).events)
      setDetailSnap({ session: "history", snap: m.past });
    if (m.past && !pastUploadedRef.current) {
      setHistorySnap(m.past);
      ipcRef.current.sentHist = ipcRef.current.curHist;
      ipcRef.current.sentGen = ipcRef.current.curGen;
      ipcRef.current.lastPastAt = Date.now();
      if (m.past_file) setFileName(m.past_file);
    }
    if (m.past_status) setPastStatus(m.past_status);
    setNativeParse(m.parse_active ? { pct: n(m.parse_pct), file: s(m.parse_file), lines: n(m.parse_lines) } : null);
    if (typeof m.past_paused === "boolean")
      setTauriInfo(prev => prev.pastPaused === m.past_paused ? prev
        : { ...prev, pastPaused: m.past_paused });
    setStatus(isTauri ? "Live" : "Connected"); // detail lives in Settings/Diagnostics
  };
  const applyTauriInfo = (info, opts) => {
    if (!info || info.cancelled) return false;
    const patch = {};
    if (info.logFolder !== undefined) patch.logFolder = s(info.logFolder);
    if (info.pastPaused !== undefined) patch.pastPaused = !!info.pastPaused;
    if (info.overlay !== undefined) patch.overlay = !!info.overlay;
    if (info.startupMode !== undefined &&
        STARTUP_MODES.some(([v]) => v === s(info.startupMode)))
      patch.startupMode = s(info.startupMode);
    if (info.webSyncUrl && /^https?:\/\//.test(s(info.webSyncUrl)))
      patch.webSyncUrl = s(info.webSyncUrl);
    if (info.scanStatus) patch.scanStatus = s(info.scanStatus);
    if (Object.keys(patch).length) setTauriInfo(prev => ({ ...prev, ...patch }));
    // Exe transport is Tauri IPC only — a live_url must NEVER make the
    // exe open a WebSocket (that was the Live/Past-dead bug).
    if (!isTauri && info.liveUrl && /^(wss?):\/\//.test(s(info.liveUrl))) {
      setLiveUrl(s(info.liveUrl));
      if (!opts || opts.toLive !== false) setSessionMode("live");
    }
    if (info.snapshot) { // picker/bootstrap returns DATA immediately
      try { applySnapshot(typeof info.snapshot === "string"
        ? JSON.parse(info.snapshot) : info.snapshot); } catch {}
    }
    if (info.pastFile) setFileName(s(info.pastFile).split(/[\\/]/).pop());
    if (info.status) setStatus(s(info.status));
    if (info.error !== undefined) setErrorBanner(s(info.error));
    return true;
  };
  // Run one native command: optimistic local patch, apply whatever the
  // shell returns, revert + surface the error if it rejects.
  const tauriCall = (cmd, args, optimistic, doneMsg) => {
    const prev = tauriInfo;
    if (optimistic) setTauriInfo(p => ({ ...p, ...optimistic }));
    return tauriInvoke(cmd, args).then(res => {
      const info = tauriInfoOf(res);
      if (info.cancelled) { setTauriInfo(prev); return false; }
      applyTauriInfo(info, { toLive: false });
      if (cmd === "choose_log_folder")
        setSessionMode(tauriInfo.startupMode === "live" ? "live" : "history");
      if (doneMsg && !info.status) setStatus(doneMsg);
      return true;
    }).catch(e => {
      setTauriInfo(prev);
      setErrorBanner("Native app: " + cmd + " failed — " + s(e && e.message || e) +
        " · Try again, or Export diagnostics (Advanced) and share the file.");
      return false;
    });
  };
  // Open Past Log: native picker + watched file in Tauri (fresh Past
  // snapshots then arrive over the live socket), file input on web.
  const openPastLog = () => {
    if (!isTauri) { fileRef.current.click(); return; }
    setStatus("Choose a Past Log in the native picker… (app stays responsive; parsing runs in the background)");
    tauriInvoke("open_past_log").then(res => {
      const info = tauriInfoOf(res);
      if (info.cancelled) { setStatus("Open Past Log cancelled."); return; }
      pastUploadedRef.current = false; // watched natively: mirror IPC Past
      setHistorySnap(null); setDetailSnap(null); setErrorBanner("");
      setNativeParse({ pct: 0, file: "", lines: 0 }); // instant feedback, socket refines
      applyTauriInfo(info, { toLive: false });
      // Reset AFTER Bootstrap apply: its old/empty Past must not mark
      // sent or start the includePast throttle (empty Past for 5s bug).
      ipcRef.current.sentHist = -2; ipcRef.current.sentGen = -2; ipcRef.current.fp = "";
      setSessionMode("history");
      if (!info.status) setStatus("🕘 Past Log opened natively — watched, new lines update it live.");
    }).catch(e => { setNativeParse(null); setErrorBanner("Open Past Log failed — " +
      s(e && e.message || e) + " · Try again, or Export diagnostics (Advanced) and share the file."); });
  };
  const rescanLogFolder = () => tauriCall("rescan_log_folder", {},
    null, "Rescanned — auto-found log folder is recording live.");
  const chooseLogFolder = () => tauriCall("choose_log_folder", {},
    null, "Manual folder set for this session — /combatlog 1 auto-records live. Next launch auto-scans again.");
  const togglePastPaused = () => {
    const paused = !tauriInfo.pastPaused;
    tauriCall("set_past_paused", { paused, value: paused }, { pastPaused: paused },
      paused ? "Past Log updates paused (Live keeps recording; Resume catches up)."
             : "Past Log updates resumed — catching up every line.");
  };
  const setOverlay = enabled => tauriCall("set_overlay",
    { enabled, overlay: enabled, show: enabled }, { overlay: enabled },
    enabled ? "Overlay on — always-on-top mini window." : "Overlay off.");
  const openWebSync = () => tauriCall("open_web_sync", {},
    null, "Opened DPSPULSE Web Sync in your browser (Allow Local Network if asked).");
  const setStartupMode = mode => tauriCall("set_startup_mode",
    { mode, startupMode: mode, startup_mode: mode }, { startupMode: mode },
    "Startup mode: " + (STARTUP_MODES.find(([v]) => v === mode) || [])[1]);
  // Live sessions: Start new session anytime (even mid-fight) — the old
  // session stays in the list, nothing is deleted. Recording always
  // continues in the newest session; viewing an old one is read-only.
  const liveSessions = A(O(liveSnap).sessions);
  const sessionView = liveSnap && liveSnap.session_view !== undefined
    ? n(liveSnap.session_view) : Math.max(0, liveSessions.length - 1);
  const sessionRecording = liveSnap && liveSnap.session_recording !== undefined
    ? n(liveSnap.session_recording) : Math.max(0, liveSessions.length - 1);
  const viewingOldSession = liveSessions.length > 1 && sessionView !== sessionRecording;
  const startNewSession = () => {
    setSessionsOpen(false); setSessionMode("live"); resetViews();
    if (isTauri) tauriCall("start_new_session", {}, null,
      "New session started — old session kept in the Sessions list, nothing deleted.");
    else if (wsRef.current && wsRef.current.readyState === 1) {
      wsRef.current.send("session:new");
      setStatus("New session started — old session kept in the Sessions list, nothing deleted.");
    }
  };
  const viewSession = idx => {
    setSessionsOpen(false); setSessionMode("live");
    setEncFilter([]); setEncChecked([]); setPlayerFocus(null); setCompareFocus(null);
    if (isTauri) tauriCall("view_session", { index: idx }, null,
      idx === sessionRecording ? "Viewing the recording session."
        : "Viewing an old session — recording continues in the newest session.");
    else if (wsRef.current && wsRef.current.readyState === 1)
      wsRef.current.send(idx === sessionRecording ? "session:view:current" : "session:view:" + idx);
  };

  React.useEffect(() => { // Tauri: bootstrap supplies liveUrl + native settings
    if (!isTauri) return;
    let dead = false, timer = null, tries = 0;
    const attempt = () => {
      tries++;
      const invokeP = tauriInvoke("bootstrap");
      // Late success (after a timeout retry) still applies + clears any
      // stale "bootstrap failed" status — data may already be flowing
      // over the IPC snapshot poll.
      invokeP.then(res => {
        if (dead) return;
        const info = tauriInfoOf(res);
        applyTauriInfo(info);
        if (!ipcRef.current.gotData && !info.liveUrl && !initialLiveUrl)
          setStatus(info.status ? s(info.status)
            : "Native app ready — choose a log folder or Open Past Log to start.");
        else setStatus(prev => /bootstrap failed|native bridge slow/.test(prev)
          ? "● Live (native IPC)" : prev);
      }).catch(() => {});
      const timeout = new Promise((_, rej) =>
        setTimeout(() => rej(new Error("timed out after 3s")), 3000));
      Promise.race([invokeP, timeout]).then(() => {}).catch(e => {
        if (dead || ipcRef.current.gotData) return; // snapshots flowing: no stale banner
        if (tries < 4) {
          setStatus("Starting DPSPULSE — native bridge slow (" + s(e && e.message || e) +
            "), retrying " + tries + "/3… Remembered source is shown above; Open Past Log still works.");
          timer = setTimeout(attempt, 800 * tries);
        } else setStatus("Native app: bootstrap failed — " + s(e && e.message || e) +
          " · Open Past Log / Choose log folder in Settings still work. If this persists, restart DPSPULSE (End Task the old one first).");
      });
    };
    attempt();
    return () => { dead = true; clearTimeout(timer); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  React.useEffect(() => { // Tauri IPC snapshot poll + changed events (NO websocket in exe)
    if (!isTauri) return;
    let dead = false, busy = false, unlisten = null;
    const poll = () => {
      if (dead || busy) return; busy = true;
      const r = ipcRef.current, now = Date.now();
      const sub = detailSubRef.current;
      const detailKey = sub.need ? sub.session : "";
      const detailDue = sub.need && (detailKey !== r.detailKey || now - r.detailAt >= 5000);
      const detail = detailDue ? sub.session : "none";
      let includePast = r.sentHist !== r.curHist || r.sentGen !== r.curGen;
      if (includePast && r.parsing && now - r.lastPastAt < 5000 && r.sentHist >= 0)
        includePast = false; // light-first while parsing; progress rides light snapshot
      if (detail === "history" || detail === "past") includePast = true;
      tauriInvoke("snapshot", { detail: detail === "history" ? "past" : detail,
          includePast, since: r.fp })
        .then(res => { busy = false; if (dead) return; r.fails = 0;
          if (detailDue) { r.detailAt = Date.now(); r.detailKey = detailKey; }
          if (!res) return; // unchanged fingerprint: zero payload, no re-render
          applySnapshot(typeof res === "string" ? JSON.parse(res) : res);
        }).catch(e => { busy = false; if (dead) return; r.fails++;
          if (r.fails === 3) setErrorBanner("Native IPC snapshot failed — " +
            s(e && e.message || e) + " · Retrying automatically. Export diagnostics (Advanced) and share the file if this stays.");
        });
    };
    poll();
    const timer = setInterval(poll, 500);
    try { // instant update on data change; 500ms poll is the fallback
      const ev = window.__TAURI__ && window.__TAURI__.event;
      if (ev && ev.listen) ev.listen("dpspulse://changed", poll)
        .then(u => { unlisten = u; }).catch(() => {});
    } catch {}
    return () => { dead = true; clearInterval(timer); if (unlisten) unlisten(); };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  React.useEffect(() => {
    if (liveUrl && !isTauri) {
      let ws, timer, closed = false, tries = 0;
      const connect = () => {
        setStatus(tries ? "Reconnecting to DPSPULSE companion…" : "Connecting to DPSPULSE companion…");
        ws = new WebSocket(liveUrl); wsRef.current = ws;
        ws.onopen = () => { tries = 0; setErrorBanner(""); setStatus(isTauri
          ? "● Connected · Syncing live from the native app"
          : "● Connected · Syncing live — keep companion window open"); };
        ws.onmessage = e => { let m; try { m = JSON.parse(e.data); }
          catch (err) { setErrorBanner("Live data arrived unreadable (" + err.message + ") — Export diagnostics (Advanced) and share the file."); return; }
          applySnapshot(m); };
        ws.onerror = () => { try { ws.close(); } catch {} };
        ws.onclose = ev => { if (!closed) { tries++;
          setErrorBanner("Live connection lost (code " + (ev && ev.code || "?") + ") — retrying automatically (" + tries + ")… " +
            (isTauri ? "If this stays, End Task any old DPSPULSE and restart; then Export diagnostics (Advanced) and share the file."
                     : "Is companion.exe running? Allow Local Network if asked."));
          setStatus("○ Companion disconnected — retrying automatically…");
          timer = setTimeout(connect, Math.min(5000, 500 * tries)); } };
      };
      connect();
      return () => { closed = true; clearTimeout(timer); if (ws) ws.close(); };
    }
    if (params.get("demo")) { fetch("/snap.json").then(r=>r.json()).then(m=>{setHistorySnap(m);setSessionMode("history");setFileName("demo log");setStatus("Demo · real log snapshot");}); return; }
    const src = params.get("src");
    if (src) {
      setStatus("Fetching " + src + " …");
      fetch(src).then(r => r.arrayBuffer()).then(buf => parseBuffer(buf, src.split("/").pop()))
        .catch(e => setStatus("Fetch failed: " + e.message));
    }
    // liveUrl dep: Tauri bootstrap sets it async, then this connects.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [liveUrl]);

  // Guided tour is manual only (? Help) — never blocks first data view.
  React.useEffect(() => { // lazy full detail only where events are used
    const need = view === "player" || view === "compare" || view === "rotation"
      || view === "pet" || encFilter.length > 0;
    setWantDetail(need);
    detailSubRef.current = { need, session: sessionMode };
    const ws = wsRef.current;
    if (!isTauri && ws && ws.readyState === 1)
      ws.send(need ? "detail:" + (sessionMode === "live" ? "live" : "past") : "detail:none");
  }, [view, tab, sessionMode, encFilter, liveUrl]);
  const data = React.useMemo(() => (snap ? normalize(snap) : null), [snap]);
  const players = data ? data.players : [];
  const encounters = data ? data.encounters : [];
  const span = data ? (data.span_s || Math.max(0, ...encounters.map(e => e.start_rel + e.duration_s),
    ...players.map(p => p.timeline.length * data.bucket_s))) : 0;
  const lines = data ? n(data.parse_health.parsed) + n(data.parse_health.dropped) : 0;
  const shownName = fileName || (snap && snap.log_file ? s(snap.log_file).split(/[\\/]/).pop() : liveUrl ? "Live companion" : "");

  // ---------- host chrome (black pills, Inter) ----------
  const ink = dark ? "#f5f5f7" : "#1d1d1f", paper = dark ? "#0b1220" : "#f5f5f7";
  const surface = dark ? "#111a2e" : "#ffffff";
  const muted = dark ? "rgba(245,245,247,0.72)" : "rgba(60,60,67,0.62)";
  const line = dark ? "rgba(148,163,184,0.18)" : "rgba(60,60,67,0.12)";
  const accent = dark ? "#a5a3ff" : "#5e5ce6";
  const accentInk = dark ? "#0b1220" : "#ffffff";
  const amber = dark ? "#fbbf24" : "#f59e0b";
  const subtle = dark ? "rgba(165,163,255,0.12)" : "rgba(94,92,230,0.08)";
  const pill = (label, active, onClick, opts) => (
    <button key={(opts && opts.key) || label} className="dps-pill" onClick={onClick} disabled={opts && opts.disabled}
      title={(opts && opts.title) || label} aria-label={(opts && opts.title) || label}
      aria-pressed={opts && opts.pressed !== undefined ? opts.pressed : undefined}
      aria-expanded={opts && opts.expanded !== undefined ? opts.expanded : undefined}
      style={{ background: active ? accent : surface,
        color: active ? accentInk : ink,
        border: "1px solid " + (active ? accent : line), borderRadius: 10,
        padding: "7px 14px", cursor: opts && opts.disabled ? "default" : "pointer",
        opacity: opts && opts.disabled ? 0.45 : 1, fontFamily: "Inter, sans-serif", fontSize: 14,
        fontWeight: active ? 600 : 500, whiteSpace: "nowrap" }}>{label}</button>
  );
  const blackBtn = (label, onClick, opts) => (
    <button key={(opts && opts.key) || label} className="dps-pill" onClick={onClick} disabled={opts && opts.disabled}
      title={(opts && opts.title) || label} aria-label={(opts && opts.title) || label}
      style={{ background: accent, color: accentInk, border: "1px solid " + accent, borderRadius: 10,
        padding: "8px 18px", cursor: opts && opts.disabled ? "default" : "pointer",
        opacity: opts && opts.disabled ? 0.45 : 1, fontFamily: "Inter, sans-serif", fontSize: 14,
        fontWeight: 600 }}>{label}</button>
  );
  const bar = children => (
    <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center", margin: "16px 0 8px" }}>{children}</div>
  );
  const label13 = text => <span style={{ fontSize: 13, color: muted, fontWeight: 600, letterSpacing: "0.01em" }}>{text}</span>;
  const note = text => <div style={{ fontSize: 13, color: muted, margin: "10px 0", lineHeight: 1.65 }}>{text}</div>;
  // ? help: click toggles a small popup (title + plain-language body)
  const helpBtn = (id, title, body) => (
    <span key={"help-" + id} style={{ position: "relative", display: "inline-flex" }}>
      <button className="dps-pill" aria-label={"Help: " + title} title={"Help: " + title}
        onClick={() => setHelpId(helpId === id ? null : id)}
        style={{ width: 22, height: 22, borderRadius: "50%", border: "1px solid " + line,
          background: helpId === id ? accent : surface, color: helpId === id ? accentInk : muted,
          cursor: "pointer", fontFamily: "Inter, sans-serif", fontSize: 12, fontWeight: 700,
          lineHeight: 1, padding: 0 }}>?</button>
      {helpId === id && (
        <span className="dps-help-pop" role="tooltip" style={{ position: "absolute", top: 28, left: 0, zIndex: 60,
          width: 300, maxWidth: "80vw", background: surface, color: ink, border: "1px solid " + line,
          borderRadius: 12, padding: "16px", boxShadow: "0 8px 24px -10px rgba(0,0,0,.20)",
          fontSize: 13, lineHeight: 1.6, textAlign: "left", fontWeight: 400 }}>
          <b style={{ display: "block", fontSize: 14, marginBottom: 4 }}>{title}</b>{body}
          <button className="dps-pill" title="Close help" aria-label="Close help" onClick={() => setHelpId(null)}
            style={{ display: "block", marginTop: 10, background: accent, color: accentInk, border: "none",
              borderRadius: 8, padding: "5px 14px", cursor: "pointer", fontFamily: "Inter, sans-serif",
              fontSize: 12, fontWeight: 600 }}>Got it</button>
        </span>)}
    </span>
  );
  const emptyState = (icon, title, body, action) => (
    <div role="status" style={{ border: "1.5px dashed " + line, borderRadius: 16, padding: "24px",
      margin: "16px 0", textAlign: "center", background: surface }}>
      <div style={{ fontSize: 28 }}>{icon}</div>
      <div style={{ fontSize: 16, fontWeight: 700, marginTop: 6 }}>{title}</div>
      <div style={{ fontSize: 13, color: muted, margin: "6px auto 0", maxWidth: 520, lineHeight: 1.65 }}>{body}</div>
      {action && <div style={{ marginTop: 14, display: "flex", gap: 8, justifyContent: "center", flexWrap: "wrap" }}>{action}</div>}
    </div>
  );
  const skeleton = (label) => (
    <div role="status" aria-label={label || "Loading"} aria-busy="true"
      style={{ border: "1px solid " + line, borderRadius: 16, padding: 24, margin: "16px 0", background: surface }}>
      <div className="dps-skel" style={{ height: 20, width: "38%" }} />
      <div style={{ display: "flex", gap: 16, marginTop: 20, flexWrap: "wrap" }}>
        {[0, 1, 2, 3].map(i => <div key={i} className="dps-skel" style={{ height: 72, flex: "1 1 160px" }} />)}
      </div>
      <div className="dps-skel" style={{ height: 160, marginTop: 16 }} />
      <div style={{ fontSize: 13, color: muted, marginTop: 16 }}>{label || "Loading…"}</div>
    </div>);
  const progressBar = (pctVal, label) => (
    <div>
      <div className="dps-progress" role="progressbar" aria-label={label || "Parsing progress"}
        aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(pctVal)}>
        <div style={{ width: Math.max(0, Math.min(100, pctVal)) + "%" }} />
      </div>
      <div style={{ fontSize: 13, color: muted, marginTop: 8 }}>{label} {Math.round(pctVal)}%</div>
    </div>);
  // 3-step flow: 1 choose/upload -> 2 Live or Past Log -> 3 dashboard
  const flowSteps = active => {
    const steps = [
      ["1", "Choose / upload a log", "Pick a combat .log file, or start the companion for live."],
      ["2", "Live or Past Log", "🔴 Live = streaming now · 🕘 Past Log = a finished fight you upload."],
      ["3", "Dashboard", "Home overview first, then Players, Encounters, Compare, Rotation."],
    ];
    return (
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap", margin: "14px 0 4px" }} aria-label="How DPSPULSE works">
        {steps.map(([num, title, body], i) => (
          <div key={num} style={{ flex: "1 1 200px", display: "flex", gap: 10, alignItems: "flex-start",
            border: "1px solid " + (active === i + 1 ? accent : line), borderRadius: 12, padding: "12px 16px",
            background: active === i + 1 ? (dark ? "rgba(123,114,242,.12)" : "rgba(79,70,229,.06)") : surface,
            opacity: active > i + 1 ? 0.75 : 1 }}>
            <span style={{ width: 26, height: 26, flex: "0 0 26px", borderRadius: "50%", display: "inline-flex",
              alignItems: "center", justifyContent: "center", fontSize: 13, fontWeight: 700,
              background: active >= i + 1 ? accent : (dark ? "#26262e" : "#ececf1"),
              color: active >= i + 1 ? accentInk : muted }}>{active > i + 1 ? "✓" : num}</span>
            <span><b style={{ fontSize: 14, display: "block" }}>{title}</b>
              {active < 3 && <span style={{ fontSize: 12, color: muted, lineHeight: 1.55 }}>{body}</span>}</span>
          </div>))}
      </div>
    );
  };
  const toggleIn = (list, setList, v) => setList(list.includes(v) ? list.filter(x => x !== v) : [...list, v]);
  const copy = (text, what) => {
    const done = () => setCopied(what);
    const fallback = () => { // clipboard API blocked (permissions/insecure ctx)
      const ta = document.createElement("textarea");
      ta.value = text; ta.style.position = "fixed"; ta.style.opacity = "0";
      document.body.appendChild(ta); ta.select();
      try { document.execCommand("copy"); done(); } catch { setCopied(""); }
      ta.remove();
    };
    if (navigator.clipboard && navigator.clipboard.writeText)
      navigator.clipboard.writeText(text).then(done).catch(fallback);
    else fallback();
  };

  // NW Hub encounter scope: one selection drives party filter + player and
  // compare focus together, so drilling in never silently rescopes to whole log.
  const openEncounter = id => { setEncFilter([id]); setPlayerFocus(id); setCompareFocus(id);
    setCombinedLabel(""); setTab("players"); setView("party"); };
  const applyEncFilter = ids => { setEncFilter(ids);
    const f = ids.length === 1 ? ids[0] : null; setPlayerFocus(f); setCompareFocus(f);
    setTab("players"); setView("party"); };
  const clearEncFilter = () => { setEncFilter([]); setCombinedLabel("");
    setPlayerFocus(null); setCompareFocus(null); };
  const openPlayer = key => { setDetailKey(key); setView("player"); setTab("players"); setPlayerTab("Overview");
    if (encFilter.length === 1) { setPlayerFocus(encFilter[0]); setCompareFocus(encFilter[0]); }
    else if (encFilter.length > 1) { setPlayerFocus(null); setCompareFocus(null); }
    setDmgCat("All"); setDrillPower(null); };
  const openPet = pt => { setPetKey(pt.owner + "|" + pt.name); setView("pet"); setTab("players"); };
  // Focus chips set player+compare focus AND the party encounter filter
  // together (same scope openEncounter sets); "All" clears all three.
  const focusChips = focus => {
    const pick = id => { const v = focus === id ? null : id;
      setPlayerFocus(v); setCompareFocus(v); setEncFilter(v == null ? [] : [v]);
      if (v != null) setCombinedLabel(""); };
    return bar([
      label13("Focus"),
      pill("All", focus == null, () => clearEncFilter(), { key: "all" }),
      ...encounters.filter(isBoss).map(e =>
        pill("🔥 " + encLabel(e).replace(" 🔥", ""), focus === e.id, () => pick(e.id), { key: "b" + e.id })),
      pill(showNonBoss ? "Hide non-boss" : "Show " + encounters.filter(e => !isBoss(e)).length + " non-boss",
        showNonBoss, () => setShowNonBoss(!showNonBoss), { key: "nb" }),
      ...(showNonBoss ? encounters.filter(e => !isBoss(e)).map(e =>
        pill(encLabel(e), focus === e.id, () => pick(e.id), { key: "e" + e.id })) : []),
    ]);
  };

  // ---------- party rows (encounter-filtered / split pets / sorted) ----------
  function partyRows() {
    let rows;
    if (encFilter.length) {
      const byName = new Map();
      encounters.filter(e => encFilter.includes(e.id)).forEach(e => e.players.forEach(ep => {
        const base = players.find(p => p.name === ep.name) || {};
        const r = byName.get(ep.name) || { key: base.name ? pkey(base) : ep.name + "|", name: ep.name,
          handle: s(base.handle), class: s(base.class) || "?", damage: 0, hits: 0, crits: 0, flanks: 0, duration_s: 0 };
        r.damage += ep.damage; r.hits += ep.hits; r.crits += ep.crits; r.flanks += ep.flanks;
        r.duration_s += e.duration_s; byName.set(ep.name, r);
      }));
      rows = [...byName.values()].map(r => ({ ...r, dps: div(r.damage, r.duration_s),
        combat_dps: div(r.damage, r.duration_s), crit_rate: div(r.crits, r.hits), ca_rate: div(r.flanks, r.hits) }));
    } else {
      rows = players.map(p => ({ key: pkey(p), name: p.name, handle: p.handle, class: p.class,
        damage: p.damage, dps: p.dps, combat_dps: p.combat_dps, hits: p.hits, duration_s: p.duration_s,
        crit_rate: p.crit_rate, ca_rate: p.ca_rate }));
      if (splitPets && data.pets.length) {
        const petByOwner = new Map();
        data.pets.forEach(pt => petByOwner.set(pt.owner, [...(petByOwner.get(pt.owner) || []), pt]));
        rows = rows.map(r => {
          const mine = petByOwner.get(r.name) || [];
          if (!mine.length) return r;
          const dmg = r.damage - sum(mine, x => x.damage), hits = r.hits - sum(mine, x => x.hits);
          return { ...r, damage: dmg, hits, dps: div(dmg, r.duration_s),
            combat_dps: r.combat_dps ? r.combat_dps * div(dmg, r.damage) : div(dmg, r.duration_s) };
        });
        data.pets.forEach(pt => {
          const owner = players.find(p => p.name === pt.owner);
          rows.push({ key: "pet|" + pt.owner + "|" + pt.name, name: "🐾 " + pt.name, handle: pt.owner,
            class: "Pet", damage: pt.damage, hits: pt.hits, duration_s: pt.duration_s,
            dps: div(pt.damage, pt.duration_s), combat_dps: div(pt.damage, pt.duration_s),
            crit_rate: pt.crit_rate, ca_rate: pt.ca_rate, pet: true, ownerKey: owner ? pkey(owner) : null });
        });
      }
    }
    const k = sort.key;
    return rows.sort((a, b) => {
      const av = a[k], bv = b[k];
      const cmp = typeof av === "string" ? s(av).localeCompare(s(bv)) : n(av) - n(bv);
      return cmp * (sort.dir === 1 ? 1 : -1) || b.damage - a.damage;
    });
  }

  function partyLang() {
    const allRows = partyRows();
    const rows = allRows.slice(0, showRows);
    const total = sum(rows.filter(r => !r.pet), r => r.damage);
    const sections = [section("Party Overview", [row([card(
      encFilter.length ? "Players — filtered to " + encFilter.length + " encounter(s)" : "Players",
      [tbl([
        { label: "#", values: rows.map((r, i) => i + 1), kind: "number", fmt: FN },
        { label: "Player", values: rows.map(r => r.name + (r.handle ? "  " + (r.pet ? "→ " : "@") + r.handle : "")), kind: "primary" },
        { label: "Class", values: rows.map(r => r.class), kind: "chip" },
        { label: "Damage", values: rows.map(r => r.damage), kind: "bar", fmt: FC, total: "sum" },
        { label: "DPS", values: rows.map(r => r.dps), kind: "number", fmt: FC },
        { label: "Combat DPS", values: rows.map(r => r.combat_dps), kind: "number", fmt: FC },
        { label: "Hits", values: rows.map(r => r.hits), kind: "number", fmt: FN, total: "sum" },
        { label: "Duration", values: rows.map(r => fmtDur(r.duration_s)) },
      ], Math.max(rows.length, 1), true)],
      "full", (allRows.length > rows.length
        ? "Showing top " + rows.length + " of " + allRows.length + " players (Show more below) · " : "")
        + "DPS = damage / wall-clock (idle included) · Combat DPS = damage / sum of encounter durations active · party total " + fmtC(total))])],
      splitPets ? "Split Pets on — 🐾 companion rows shown separately, owners reduced" : "Pets folded into owner")];
    return dash(sections);
  }

  // ---------- small OpenUI dashboard (default view, v15 clean style) ----------
  function dashboardLang() {
    // Home rescopes with the encounter filter (openEncounter / checked
    // fights / segments): KPIs, leaderboard and share must never silently
    // fall back to whole-log numbers while a filter is active.
    const fEncs = encFilter.length
      ? encounters.filter(e => encFilter.includes(e.id)) : [];
    const filtered = fEncs.length > 0; // stale ids (new log) -> whole log
    const rows = filtered
      ? partyRows().filter(r => !r.pet).sort((a, b) => b.damage - a.damage)
      : [...players].sort((a, b) => b.damage - a.damage);
    const total = sum(rows, r => r.damage);
    const top = rows.slice(0, 5);
    const topDps = [...rows].sort((a, b) => b.combat_dps - a.combat_dps)[0] || {};
    // Filtered healing comes from the filtered encounters' own player rows
    // (partyRows carries damage only), summed per player across them.
    const healTop = filtered
      ? [...fEncs.reduce((m, e) => {
          e.players.forEach(ep => m.set(ep.name, (m.get(ep.name) || 0) + n(ep.healing)));
          return m;
        }, new Map()).entries()]
          .map(([name, healing]) => ({ name, healing }))
          .sort((a, b) => b.healing - a.healing)[0] || {}
      : [...players].sort((a, b) => b.healing - a.healing)[0] || {};
    const combatTime = filtered ? sum(fEncs, e => e.duration_s) : data.combat_time_s;
    const scope = filtered
      ? "filtered to " + fEncs.length + " encounter(s)" +
        (combinedLabel ? " · " + combinedLabel : "") + " — clear filter for whole log"
      : "";
    const partyTl = [];
    players.forEach(pl => A(pl.timeline).forEach((v, i) => { partyTl[i] = (partyTl[i] || 0) + n(v); }));
    if (filtered) { // keep only buckets overlapping a filtered encounter
      const bs = data.bucket_s || 5;
      for (let i = 0; i < partyTl.length; i++) {
        const t0 = i * bs, t1 = t0 + bs;
        if (!fEncs.some(e => t1 > e.start_rel && t0 < e.start_rel + e.duration_s))
          partyTl[i] = 0;
      }
    }
    const ds = downsample(partyTl, data.bucket_s || 5, 60, 0);
    const boss = (filtered ? fEncs : encounters).filter(isBoss);
    const bossAll = encounters.filter(isBoss);
    const recent = filtered ? [...fEncs].reverse().slice(0, 6)
      : [...encounters].slice(-6).reverse();
    const pwMap = new Map();
    const powerSrc = filtered
      ? fEncs.flatMap(e => e.players.flatMap(ep => ep.powers))
      : players.flatMap(pl => pl.powers);
    powerSrc.forEach(w => pwMap.set(w.name, (pwMap.get(w.name) || 0) + w.damage));
    const partyPowers = [...pwMap.entries()].map(([name, damage]) => ({ name, damage }))
      .sort((a, b) => b.damage - a.damage);
    const partyCats = catTotals(powerSrc);
    const tag = filtered ? " (filtered)" : "";
    return dash([
      section("", [kpis([
        kpi("Party damage" + tag, total, FC,
          (filtered ? fEncs.length : encounters.length) + " encounters · " + boss.length + " boss" +
          (filtered ? " · filtered" : "")),
        kpi("Combat time" + tag, combatTime, FD,
          filtered ? "sum of filtered encounter durations · of " + fmtDur(span) + " logged"
                   : "of " + fmtDur(span) + " logged"),
        kpi("Top Combat DPS" + tag, topDps.combat_dps || 0, FC,
          topDps.name ? topDps.name + " · " + topDps.class + (filtered ? " · filtered" : "") : "—"),
        kpi("Top healing" + tag, healTop.healing || 0, FC,
          (healTop.name || "—") + (filtered ? " · filtered" : "")),
      ])], filtered ? scope : undefined),
      section("Powers" + tag, [row([
        card("Top party powers" + tag, [bars(partyPowers.slice(0, 10).map(w => w.name), [series("Damage", partyPowers.slice(0, 10).map(w => w.damage))], "horizontal")], "two-thirds", "Hover a bar for exact damage · full attack breakdown in Players"),
        card("Damage by category" + tag, [donut(partyCats.map(c => c.cat), partyCats.map(c => c.damage), "Damage")], "third"),
      ])]),
      section("Encounters" + tag, [row([card(filtered ? "Filtered segments" : "Recent segments", [tbl([
        { label: "Encounter", values: recent.map(encLabel), kind: "primary" },
        { label: "Class", values: recent.map(e => e.class), kind: "badge" },
        { label: "Duration", values: recent.map(e => e.duration_s), kind: "number", fmt: FD },
        { label: "Damage", values: recent.map(e => e.damage), kind: "bar", fmt: FC },
      ], Math.max(recent.length, 1), false)], "full",
        filtered ? scope + " · click a fight in Encounters to change the filter"
                 : "Segment by Encounter / Boss / 1m / 5m / 15m / Session in Encounters tab")])]),
    ]);
  }
  const rotationLang = () => dash([rotationSection()]);

  // ---------- party rotation (lanes approximation) ----------
  function rotationSection() {
    const vis = span > 0 ? span / (zoom / 100) : 0;
    const start = Math.min(rotStart, Math.max(0, span - vis)), end = start + vis;
    const BINS = 60, binS = vis > 0 ? vis / BINS : 1;
    const lanes = players.map(p => {
      const acts = p.activations.filter(a => rotCatMatch(a) && a.t_rel >= start && a.t_rel < end);
      const bins = new Array(BINS).fill(0);
      acts.forEach(a => { const i = Math.min(BINS - 1, Math.floor((a.t_rel - start) / binS)); bins[i] += a.damage; });
      const top = [...acts].sort((a, b) => b.damage - a.damage)[0];
      return { p, acts, bins, damage: sum(acts, a => a.damage),
        ca: acts.filter(a => a.flank).length, crit: acts.filter(a => a.crit).length,
        defl: acts.filter(a => a.deflected).length, top: top ? top.power : "—" };
    }).filter(l => l.acts.length || zoom === 100);
    const labels = Array.from({ length: BINS }, (_, i) => fmtClock(start + i * binS));
    const totalActs = sum(lanes, l => l.acts.length);
    return section("Party Rotation", [
      kpis([kpi("Activations shown", totalActs, FN, fmtClock(start) + " – " + fmtClock(end) + " of " + fmtDur(span)),
        kpi("Zoom", zoom + "%", null, "window " + fmtDur(vis)),
        kpi("Categories", rotCats.length + " / " + ROT_CATS.length, null, rotCats.join(", ") || "none — 0 activations")]),
      row([card("Lane damage shape (binned)", [
        smallMultiples(labels, lanes.map(l => series(l.p.name, l.bins)), 2)],
        "full", "binned shape under the icon lanes above · " + fmtClock(start) + "–" + fmtClock(end))]),
      row([card("Lane summary", [tbl([
        { label: "Player", values: lanes.map(l => l.p.name), kind: "primary" },
        { label: "Activations", values: lanes.map(l => l.acts.length), kind: "number", fmt: FN, total: "sum" },
        { label: "Damage in window", values: lanes.map(l => l.damage), kind: "bar", fmt: FC, total: "sum" },
        { label: "🔵 CA casts", values: lanes.map(l => l.ca), kind: "number", fmt: FN },
        { label: "🟡 Crit casts", values: lanes.map(l => l.crit), kind: "number", fmt: FN },
        { label: "⚪ Deflected", values: lanes.map(l => l.defl), kind: "number", fmt: FN },
        { label: "⌖ Recorded casts", values: lanes.map(l => l.acts.filter(a => a.cast).length), kind: "number", fmt: FN, total: "sum" },
        { label: "Biggest cast", values: lanes.map(l => l.top) },
      ], Math.max(lanes.length, 1), true)], "full")]),
    ], "Legend: ⌖ indigo ring = recorded cast (resource-spend marker in log; no ring = grouped from hits) · 🔵 Combat Advantage ring · 🟡 Crit ring · ⚪ Deflected (pale) · 🟣 debuff glow (approx) · 🟩 debuff window band (approx — debuffs are not in the log) · bigger icon = more damage");
  }

  // ---------- compare ----------
  const comparePlayers = () => compareSel
    .map(k => players.find(p => pkey(p) === k)).filter(Boolean)
    .map(p => scopedPlayer(p, encounters.find(e => e.id === compareFocus) || null, comparePets));
  function compareLang() {
    const sel = comparePlayers();
    const enc = encounters.find(e => e.id === compareFocus) || null;
    const sections = [section("Compare Players", [
      row([card("Summary", [tbl([
        { label: "Player", values: sel.map(p => p.name + (p.handle ? "  @" + p.handle : "")), kind: "primary" },
        { label: "Class", values: sel.map(p => p.class), kind: "chip" },
        { label: "DPS", values: sel.map(p => p.dps), kind: "number", fmt: FC },
        { label: "Combat DPS", values: sel.map(p => p.combat_dps), kind: "number", fmt: FC },
        { label: "Total", values: sel.map(p => p.damage), kind: "bar", fmt: FC },
        { label: "Duration", values: sel.map(p => p.duration_s), kind: "number", fmt: FD },
        { label: "Crit", values: sel.map(p => 100 * p.crit_rate), kind: "number", fmt: FP },
        { label: "Flank (CA)", values: sel.map(p => 100 * p.ca_rate), kind: "number", fmt: FP },
        { label: "Avg Mult", values: sel.map(p => p.avg_mult), kind: "number", fmt: FM },
      ], Math.max(sel.length, 1), false)], "full",
        (enc ? "Focus: " + encLabel(enc) : "Whole log") + " · Pets " + (comparePets ? "included" : "excluded (approx)"))]),

    ])];
    if (compareSub === "DPS Timeline") {
      // AliveChart rendered by host below (crosshair/legend/zoom/click)
    } else if (compareSub === "Category Totals") {
      const cats = [...new Set(sel.flatMap(p => catTotals(p.powers).map(c => c.cat)))];
      sections.push(section("Category Totals", [row([card("Damage by category",
        [bars(cats.length ? cats : ["—"], sel.map(p => series(p.name,
          cats.map(c => (catTotals(p.powers).find(x => x.cat === c) || {}).damage || 0))), "horizontal", true)],
        "full")])]));
    } else if (compareSub === "Activations") {
      const acts = sel.flatMap(p => p.activations.map(a => ({ ...a, player: p.name })))
        .filter(a => compareActCat === "All" || catKey(a.category) === compareActCat ||
          (compareActCat === "DoT" && a.dot))
        .filter(a => compareActPower === "All" || a.power === compareActPower)
        .sort((a, b) => a.t_rel - b.t_rel);
      const shown = acts.slice(0, 200);
      sections.push(section("Activations", [
        kpis(sel.map(p => kpi(p.name + " casts",
          p.activations.filter(a => compareActCat === "All" || catKey(a.category) === compareActCat ||
            (compareActCat === "DoT" && a.dot)).length, FN))),
        row([card("Casts" + (acts.length > shown.length ? " (first " + shown.length + " of " + fmtN(acts.length) + ")" : ""),
          [tbl([
            { label: "Time", values: shown.map(a => fmtClock(a.t_rel)) },
            { label: "Player", values: shown.map(a => a.player), kind: "primary" },
            { label: "Power", values: shown.map(a => a.power) },
            { label: "Category", values: shown.map(a => catKey(a.category)), kind: "chip" },
            { label: "Damage", values: shown.map(a => a.damage), kind: "bar", fmt: FC, total: "sum" },
            { label: "Flags", values: shown.map(a => [a.flank ? "🔵 CA" : "", a.crit ? "🟡 Crit" : "", a.deflected ? "⚪ Deflected" : ""].filter(Boolean).join(" ") || "—") },
          ], Math.max(shown.length, 1), true)], "full")]),
      ]));
    } else if (compareSub === "Powers") {
      const totals = new Map();
      sel.forEach(p => p.powers.forEach(w => totals.set(w.name, (totals.get(w.name) || 0) + w.damage)));
      const top = [...totals.entries()].sort((a, b) => b[1] - a[1]).slice(0, 30).map(x => x[0]);
      sections.push(section("Powers", [row([card("Top powers by combined damage", [tbl([
        { label: "Power", values: top, kind: "primary" },
        ...sel.map(p => ({ label: p.name, values: top.map(name =>
          (p.powers.find(w => w.name === name) || {}).damage || 0), kind: "number", fmt: FC })),
        { label: "Combined", values: top.map(name => totals.get(name)), kind: "bar", fmt: FC, total: "sum" },
      ], Math.max(top.length, 1), true)], "full")])]));
    } else if (compareSub === "Per-Encounter") {
      sections.push(section("Per-Encounter", [row([card("Damage per encounter", [tbl([
        { label: "Encounter", values: encounters.map(encLabel), kind: "primary" },
        { label: "Class", values: encounters.map(e => e.class), kind: "badge" },
        { label: "Duration", values: encounters.map(e => e.duration_s), kind: "number", fmt: FD },
        ...sel.map(p => ({ label: p.name, values: encounters.map(e =>
          (e.players.find(x => x.name === p.name) || {}).damage || 0), kind: "number", fmt: FC, total: "sum" })),
      ], Math.max(encounters.length, 1), true)], "full")])]));
    }
    return dash(sections);
  }
  const compareCsv = () => toCsv([
    ["Player", "Handle", "Class", "Damage", "DPS", "CombatDPS", "Duration_s", "Hits", "Crit%", "Flank%", "AvgMult", "Deaths", "Healing"],
    ...comparePlayers().map(p => [p.name, p.handle, p.class, Math.round(p.damage), Math.round(p.dps),
      Math.round(p.combat_dps), Math.round(p.duration_s), p.hits, (100 * p.crit_rate).toFixed(1),
      (100 * p.ca_rate).toFixed(1), p.avg_mult.toFixed(2), p.deaths, Math.round(p.healing)]),
  ]);

  // ---------- player detail ----------
  const detailBase = () => players.find(p => pkey(p) === detailKey) || players[0] || null;
  function playerLang() {
    const base = detailBase();
    if (!base) return dash([section("Player", [kpis([kpi("Players", 0, FN, "no data yet")])])]);
    const enc = encounters.find(e => e.id === playerFocus) || null;
    const p = scopedPlayer(base, enc, petsIncluded);
    const tab = fewer && EXTRA_TABS.includes(playerTab) ? "Overview" : playerTab;
    const total = p.damage;
    const powersDesc = [...p.powers].sort((a, b) => b.damage - a.damage);
    const head = section(p.name + (p.handle ? "  @" + p.handle : "") + " · " + p.class, [
      kpis([kpi("Damage", p.damage, FC, fmtShare(p.damage, sum(players, x => x.damage)) + " of party"),
        kpi("DPS", p.dps, FC, "wall-clock, idle included"),
        kpi("Combat DPS", p.combat_dps, FC, "damage / encounter time"),
        kpi("Duration", p.duration_s, FD, "in-combat " + fmtDur(p.in_combat_s)),
        kpi("Hits", p.hits, FN), kpi("Deaths", p.deaths, FN, p.deaths ? "🔴 see Deaths tab" : "flawless")]),
    ], (enc ? "Focus: " + encLabel(enc) + " — all tabs rescoped" +
        (base.rescope_exact ? " (exact)" : " (approx past caps: raw " + n(base.dropped_events.raw_hits) +
          " / activations " + n(base.dropped_events.activations) + " / amount " + n(base.dropped_events.amount) + " dropped)") : "Whole log") +
      " · Pets " + (petsIncluded ? "included" : "excluded (approx: pet powers filtered)"));
    const S = [head];

    if (tab === "Overview") {
      const top8 = powersDesc.slice(0, 8);
      const cats = catTotals(p.powers);
      S.push(section("Overview", [
        kpis([kpi("Crit", 100 * p.crit_rate, FP), kpi("Combat Advantage", 100 * p.ca_rate, FP),
          kpi("Max hit", p.max_hit, FC, p.max_hit_power || "—"), kpi("Encounters", p.encounters, FN),
          kpi("Healing", p.healing, FC), kpi("Avg Mult", p.avg_mult, FM)]),
        row([
          card("Taken / shielded", [keyVals([
            ["Damage taken", p.incoming, FC], ["Shielded", p.shielded, FC],
            ["Healing done", p.healing, FC], ["Kills", p.kills, FN],
            ["Class", p.class], ["Handle", p.handle || "—"],
          ])], "full"),
        ]),
        row([card("Damage by category", [segBar(cats.map(c => c.cat), cats.map(c => c.damage))], "full")]),
      ]));
    } else if (tab === "Timeline & Powers") {
      const slice = enc
        ? p.timeline.slice(Math.floor(enc.start_rel / data.bucket_s), Math.ceil((enc.start_rel + enc.duration_s) / data.bucket_s))
        : p.timeline;
      const ds = downsample(slice, data.bucket_s, 160, enc ? enc.start_rel : 0);
      const acts = p.activations.filter(a =>
        tlChip === "Activated" ? (!a.dot && catKey(a.category) !== "Proc" && catKey(a.category) !== "Pet")
        : tlChip === "Class" ? ["At-Wills", "Encounters", "Dailies"].includes(catKey(a.category))
        : tlChip === "Procs" ? (catKey(a.category) === "Proc" || a.dot)
        : tlChip === "Pets" ? catKey(a.category) === "Pet" : true);
      const usage = new Map();
      acts.forEach(a => {
        const u = usage.get(a.power) || { power: a.power, cat: catKey(a.category), casts: 0, damage: 0 };
        u.casts++; u.damage += a.damage; usage.set(a.power, u);
      });
      const usageRows = [...usage.values()].sort((a, b) => b.casts - a.casts).slice(0, 30);
      // heatmap: top 15 powers x 5s buckets (bucket widened only when the
      // window would exceed 48 columns, and labelled with its true width)
      const heatPowers = [...usage.values()].sort((a, b) => b.damage - a.damage).slice(0, 15);
      const t0 = enc ? enc.start_rel : 0, t1 = enc ? enc.start_rel + enc.duration_s : Math.max(span, 1);
      const bucketW = Math.max(5, Math.ceil((t1 - t0) / 48 / 5) * 5);
      const W = Math.max(1, Math.ceil((t1 - t0) / bucketW));
      const heatVals = [];
      heatPowers.forEach(u => {
        for (let i = 0; i < W; i++) {
          const a0 = t0 + i * bucketW, a1 = a0 + bucketW;
          heatVals.push(acts.filter(a => a.power === u.power && a.t_rel >= a0 && a.t_rel < a1).length);
        }
      });
      const recent = [...acts].sort((a, b) => b.damage - a.damage).slice(0, 100);
      const buffDs = (() => { const W2 = 40, a0 = enc ? enc.start_rel : 0, a1 = enc ? enc.start_rel + enc.duration_s : Math.max(span, 1);
        const labels = [], ca = [], crit = [];
        for (let i = 0; i < W2; i++) { const lo = a0 + (a1 - a0) * i / W2, hi = a0 + (a1 - a0) * (i + 1) / W2;
          const inW = acts.filter(a => a.t_rel >= lo && a.t_rel < hi);
          labels.push(fmtClock(lo)); ca.push(inW.length ? 100 * inW.filter(a => a.flank).length / inW.length : 0);
          crit.push(inW.length ? 100 * inW.filter(a => a.crit).length / inW.length : 0); }
        return { labels, ca, crit }; })();
      S.push(section("Timeline & Powers", [
        kpis([kpi("Activations", acts.length, FN, tlChip + " casts shown · click power below for raw hits"),
          kpi("All activations", p.activations.length, FN), kpi("Hits (raw events)", p.hits, FN),
          kpi("Peak bucket DPS", Math.max(0, ...slice), FC, data.bucket_s + "s buckets")]),
        row([card("Rotation heatmap — top 15 powers × " + bucketW + "s buckets", [
          heatmap(heatPowers.map(u => u.power),
            Array.from({ length: W }, (_, i) => fmtClock(t0 + i * bucketW)), heatVals)],
          "full", "activations per " + bucketW + "s bucket" + (bucketW > 5 ? " (5s buckets widened to fit; focus an encounter for true 5s)" : "") + " · click a power below for raw hits")]),
      ]));
    } else if (tab === "Damage Out") {
      const cats = catTotals(p.powers);
      const rows = powersDesc.filter(w => dmgCat === "All" || catKey(w.category) === dmgCat);
      S.push(section("Damage Out — " + rows.length + " powers", [
        row([card("Category share (use chips above to filter)", [
          donut(cats.map(c => c.cat), cats.map(c => c.damage), "Damage")], "half"),
          card("Totals", [keyVals([["Damage", total, FC], ["Hits", p.hits, FN],
            ["Crit", 100 * p.crit_rate, FP], ["CA", 100 * p.ca_rate, FP],
            ["Max hit", p.max_hit, FC], ["Max power", p.max_hit_power || "—"]])], "half")]),
        row([card("Damage Out — all powers", [tbl([
          { label: "Power", values: rows.map(w => (w.pet ? "🐾 " : "") + w.name), kind: "primary" },
          { label: "Category", values: rows.map(w => catKey(w.category)), kind: "chip" },
          { label: "Hits", values: rows.map(w => w.hits), kind: "number", fmt: FN, total: "sum" },
          { label: "Damage", values: rows.map(w => w.damage), kind: "bar", fmt: FC, total: "sum" },
          { label: "%", values: rows.map(w => total ? 100 * w.damage / total : 0), kind: "number", fmt: FP, total: "sum" },
          { label: "Avg", values: rows.map(w => w.avg), kind: "number", fmt: FC },
          { label: "Max", values: rows.map(w => w.max), kind: "number", fmt: FC },
          { label: "Crit", values: rows.map(w => 100 * w.crit_rate), kind: "number", fmt: FP },
          { label: "CA", values: rows.map(w => 100 * w.ca_rate), kind: "number", fmt: FP },
        ], Math.max(rows.length, 1), true)], "full", "NW Hub Damage Out columns · icons + Base in attack breakdown above")]),
      ]));
    } else if (tab === "Healing") {
      const rows = [...p.healing_powers].sort((a, b) => b.amount - a.amount);
      S.push(section("Healing", [
        kpis([kpi("Healing done", p.healing, FC), kpi("HPS (wall)", div(p.healing, p.duration_s), FC),
          kpi("Healing powers", rows.length, FN), kpi("Deaths", p.deaths, FN)]),
        row([card("Top healing powers", [bars(rows.slice(0, 10).map(w => w.name),
          [series("Healing", rows.slice(0, 10).map(w => w.amount))], "horizontal")], "full",
          enc ? p._breakdownWholeParse ? "⚠ Focus: per-power healing whole-parse (older snapshot)" : "Focus-rescoped exactly from timestamped heal events" : "")]),
        row([card("Healing powers", [tbl([
          { label: "Power", values: rows.map(w => w.name), kind: "primary" },
          { label: "Amount", values: rows.map(w => w.amount), kind: "bar", fmt: FC, total: "sum" },
          { label: "%", values: rows.map(w => p.healing ? 100 * w.amount / p.healing : 0), kind: "number", fmt: FP, total: "sum" },
          { label: "Hits", values: rows.map(w => w.hits), kind: "number", fmt: FN, total: "sum" },
          { label: "Max", values: rows.map(w => w.max), kind: "number", fmt: FC },
        ], Math.max(rows.length, 1), true)], "full")]),
      ]));
    } else if (tab === "Damage Taken") {
      const bySrc = [...p.taken_by_source].sort((a, b) => b.damage - a.damage);
      const byType = [...p.taken_by_type].sort((a, b) => b.damage - a.damage);
      const srcAgg = new Map();
      bySrc.forEach(w => srcAgg.set(w.source, (srcAgg.get(w.source) || 0) + w.damage));
      const srcTop = [...srcAgg.entries()].sort((a, b) => b[1] - a[1]).slice(0, 10);
      S.push(section("Damage Taken", [
        kpis([kpi("Damage taken", p.incoming, FC), kpi("Shielded", p.shielded, FC),
          kpi("Shielded share", p.incoming ? 100 * p.shielded / p.incoming : 0, FP, "of taken (approx)"),
          kpi("Deaths", p.deaths, FN)]),
        row([card("Top sources", [bars(srcTop.map(x => x[0]), [series("Taken", srcTop.map(x => x[1]))], "horizontal")], "full",
          enc ? p._breakdownWholeParse ? "⚠ Focus: taken breakdown whole-parse (older snapshot)" : "Focus-rescoped exactly from timestamped taken events" : "")]),
        row([card(takenMode === "source" ? "By source" : "By type", [takenMode === "source" ? tbl([
          { label: "Source", values: bySrc.map(w => w.source), kind: "primary" },
          { label: "Power", values: bySrc.map(w => w.power) },
          { label: "Hits", values: bySrc.map(w => w.hits), kind: "number", fmt: FN, total: "sum" },
          { label: "Damage", values: bySrc.map(w => w.damage), kind: "bar", fmt: FC, total: "sum" },
          { label: "%", values: bySrc.map(w => p.incoming ? 100 * w.damage / p.incoming : 0), kind: "number", fmt: FP },
          { label: "Max", values: bySrc.map(w => w.max), kind: "number", fmt: FC },
        ], Math.max(bySrc.length, 1), true) : tbl([
          { label: "Type", values: byType.map(w => w.type), kind: "primary" },
          { label: "Hits", values: byType.map(w => w.hits), kind: "number", fmt: FN, total: "sum" },
          { label: "Damage", values: byType.map(w => w.damage), kind: "bar", fmt: FC, total: "sum" },
          { label: "%", values: byType.map(w => p.incoming ? 100 * w.damage / p.incoming : 0), kind: "number", fmt: FP, total: "sum" },
          { label: "Max", values: byType.map(w => w.max), kind: "number", fmt: FC },
        ], Math.max(byType.length, 1), true)], "full")]),
      ]));
    } else if (tab === "Shielding") {
      const rows = [...p.shielding_powers].sort((a, b) => b.amount - a.amount);
      S.push(section("Shielding", [
        kpis([kpi("Shielded", p.shielded, FC), kpi("Damage taken", p.incoming, FC),
          kpi("Shielded share", p.incoming ? 100 * p.shielded / p.incoming : 0, FP, "approx"),
          kpi("Shield powers", rows.length, FN)]),
        row([card("Top shielding powers", [bars(rows.slice(0, 10).map(w => w.name),
          [series("Shielded", rows.slice(0, 10).map(w => w.amount))], "horizontal")], "full",
          enc ? (p._breakdownWholeParse ? "⚠ Focus: shielding whole-parse (older snapshot)" : "Focus-rescoped exactly from timestamped shield events") : "")]),
        row([card("Shielding powers", [tbl([
          { label: "Power", values: rows.map(w => w.name), kind: "primary" },
          { label: "Amount", values: rows.map(w => w.amount), kind: "bar", fmt: FC, total: "sum" },
          { label: "%", values: rows.map(w => p.shielded ? 100 * w.amount / p.shielded : 0), kind: "number", fmt: FP, total: "sum" },
          { label: "Hits", values: rows.map(w => w.hits), kind: "number", fmt: FN, total: "sum" },
          { label: "Max", values: rows.map(w => w.max), kind: "number", fmt: FC },
        ], Math.max(rows.length, 1), true)], "full")]),
      ]));
    } else if (tab === "Timing") {
      // Port of native timing_rows_windowed: approx debuff windows from
      // party multipliers, ±15s nearest-window offset, potential re-priced
      // at best in-window multiplier. Approx — debuffs not in log.
      const wins = debuffWindowsApprox(players.flatMap(pl => pl.activations), debuffOpts);
      const actsAll = p.activations.filter(a => timingEnc || catKey(a.category) !== "Encounters");
      const byPower = new Map();
      actsAll.forEach(a => { byPower.set(a.power, [...(byPower.get(a.power) || []), a]); });
      const rows = [...byPower.entries()].map(([power, list]) => {
        const acts = [...list].sort((a, b) => a.t_rel - b.t_rel);
        let dmg = 0, base = 0, best = 0, bestIn = 0, offSum = 0, offN = 0, inWin = 0;
        acts.forEach(a => { dmg += a.damage; base += a.base;
          if (a.base > 0) best = Math.max(best, a.damage / a.base);
          const off = nearestWindowOffset(a.t_rel, wins);
          if (off !== null) { offSum += off; offN++;
            if (off === 0) { inWin++; if (a.base > 0) bestIn = Math.max(bestIn, a.damage / a.base); } } });
        const price = bestIn > 0 ? bestIn : best;
        const potential = price > 0 ? base * price : dmg;
        return { power, cat: catKey(acts[0].category), casts: acts.length,
          interval: acts.length > 1 ? (acts[acts.length - 1].t_rel - acts[0].t_rel) / (acts.length - 1) : 0,
          mult: base > 0 ? dmg / base : 0, best: price,
          offset: offN ? offSum / offN : null, inWin,
          damage: dmg, potential, missed: Math.max(0, potential - dmg) };
      }).sort((a, b) => b.missed - a.missed);
      const actual = sum(rows, r => r.damage), potential = sum(rows, r => r.potential);
      S.push(section("Timing (approx ±15s windows)", [
        kpis([kpi("Efficiency", potential ? 100 * actual / potential : 0, FP, "actual / potential"),
          kpi("Actual", actual, FC), kpi("Potential", potential, FC),
          kpi("Missed", Math.max(0, potential - actual), FC),
          kpi("Casts scored", actsAll.length, FN, timingEnc ? "incl. Encounter powers" : "Encounter powers excluded"),
          kpi("Approx windows", wins.length, FN, "debuffs not in log")]),
        row([card("Per-power timing — sorted by missed", [tbl([
          { label: "Power", values: rows.map(r => r.power), kind: "primary" },
          { label: "Category", values: rows.map(r => r.cat), kind: "chip" },
          { label: "Time (avg interval)", values: rows.map(r => r.interval ? r.interval.toFixed(1) + "s" : "—") },
          { label: "Casts", values: rows.map(r => r.casts), kind: "number", fmt: FN, total: "sum" },
          { label: "Mult", values: rows.map(r => r.mult), kind: "number", fmt: FM },
          { label: "Best", values: rows.map(r => r.best), kind: "number", fmt: FM },
          { label: "Offset", values: rows.map(r => r.offset === null ? "—" : (r.offset > 0 ? "+" : "") + r.offset.toFixed(1) + "s") },
          { label: "In window", values: rows.map(r => r.casts ? 100 * r.inWin / r.casts : 0), kind: "number", fmt: FP },
          { label: "CD efficiency (approx)", values: rows.map(r => {
              const expected = assumedCd > 0 ? p.in_combat_s / assumedCd : 0;
              return expected ? Math.min(100, 100 * r.casts / expected) : 0; }), kind: "number", fmt: FP },
          { label: "Damage", values: rows.map(r => r.damage), kind: "bar", fmt: FC, total: "sum" },
          { label: "Potential", values: rows.map(r => r.potential), kind: "number", fmt: FC, total: "sum" },
          { label: "Missed", values: rows.map(r => r.missed), kind: "number", fmt: FC, total: "sum" },
        ], Math.max(rows.length, 1), true)], "full",
          "Offset = mean signed distance to nearest approx debuff window within ±15s (0 = inside). CD efficiency = casts vs in-combat/" +
          assumedCd + "s assumed cooldown (cooldowns not in log — edit in controls). Potential/missed approx, not NW Hub model.")]),
      ]));
    } else if (tab === "Positioning") {
      const caDamage = sum(p.powers, w => w.damage * w.ca_rate);
      const worst = [...p.powers].filter(w => w.hits > 20).sort((a, b) => a.ca_rate - b.ca_rate).slice(0, 40);
      S.push(section("Positioning — Combat Advantage", [
        kpis([kpi("CA rate", 100 * p.ca_rate, FP, "of counted hits"),
          kpi("Flank hits (approx)", p.ca_rate * p.hits, FN),
          kpi("CA damage (approx)", caDamage, FC, fmtShare(caDamage, total) + " of damage"),
          kpi("Non-CA damage (approx)", Math.max(0, total - caDamage), FC),
          kpi("Crit rate", 100 * p.crit_rate, FP),
          kpi("CA gain at " + caMult.toFixed(2) + "× (approx)",
            caMult > 1 ? caDamage * (1 - 1 / caMult) : 0, FC,
            "damage attributable to CA multiplier; edit in controls")]),
        row([card("CA vs non-CA damage (approx)", [
          donut(["With CA", "Without CA"], [caDamage, Math.max(0, total - caDamage)], "Damage")], "half"),
          card("Notes", [keyVals([["CA-eligible basis", "powers with CA data"],
            ["Pet powers", petsIncluded ? "included" : "excluded"],
            ["Avg Mult", p.avg_mult, FM], ["Class", p.class]])], "half")]),
        row([card("CA by power — lowest first (>20 hits, up to 40)", [tbl([
          { label: "Power", values: worst.map(w => (w.pet ? "🐾 " : "") + w.name), kind: "primary" },
          { label: "Damage", values: worst.map(w => w.damage), kind: "bar", fmt: FC },
          { label: "Hits", values: worst.map(w => w.hits), kind: "number", fmt: FN },
          { label: "CA", values: worst.map(w => 100 * w.ca_rate), kind: "number", fmt: FP },
          { label: "Crit", values: worst.map(w => 100 * w.crit_rate), kind: "number", fmt: FP },
        ], Math.max(worst.length, 1), false)], "full", "procs that cannot flank score low here — same caveat as NW Hub")]),
      ]));
    } else if (tab === "Other") {
      const cats = catTotals(p.powers);
      S.push(section("Other", [
        row([card("Misc", [keyVals([
          ["Class", p.class], ["Handle", p.handle || "—"], ["Kills", p.kills, FN],
          ["Encounters", p.encounters, FN], ["Avg Mult", p.avg_mult, FM],
          ["Max hit", p.max_hit, FC], ["Max hit power", p.max_hit_power || "—"],
          ["Healing", p.healing, FC], ["Damage taken", p.incoming, FC],
          ["Shielded", p.shielded, FC], ["Deaths", p.deaths, FN],
          ["Powers used", p.powers.length, FN],
          ["Pet powers", p.powers.filter(w => w.pet).length, FN],
          ["Activations", p.activations.length, FN],
          ["Raw hits in snapshot", A(p.raw_hits).length, FN],
          ["Top target (raw hits)", (() => { const m = new Map();
            A(p.raw_hits).forEach(h => m.set(h.target, (m.get(h.target) || 0) + h.damage));
            const t = [...m.entries()].sort((a, b) => b[1] - a[1])[0];
            return t ? t[0] + " · " + fmtC(t[1]) : "—"; })()],
        ])], "half"),
          card("Category totals", [tbl([
            { label: "Category", values: cats.map(c => c.cat), kind: "primary" },
            { label: "Damage", values: cats.map(c => c.damage), kind: "bar", fmt: FC, total: "sum" },
            { label: "%", values: cats.map(c => total ? 100 * c.damage / total : 0), kind: "number", fmt: FP, total: "sum" },
          ], Math.max(cats.length, 1), true)], "half")]),
      ]));
    } else if (tab === "Deaths") {
      const log = [...p.death_log].sort((a, b) => a.t_rel - b.t_rel);
      const perEnc = new Map();
      log.forEach(d => perEnc.set(d.encounter || "—", (perEnc.get(d.encounter || "—") || 0) + 1));
      S.push(section("🔴 Deaths — " + p.deaths, [
        kpis([kpi("Deaths", p.deaths, FN), kpi("Deaths / encounter", div(p.deaths, p.encounters), FM),
          kpi("First death", log.length ? fmtClock(log[0].t_rel) : "—", null),
          kpi("Last death", log.length ? fmtClock(log[log.length - 1].t_rel) : "—", null)]),
        row([card("Deaths by encounter", [bars([...perEnc.keys()],
          [series("Deaths", [...perEnc.values()])], "horizontal")], "half"),
          card("Cumulative deaths", [timeSeries(
            log.length ? log.map(d => fmtClock(d.t_rel)) : ["0:00"],
            [series("Deaths", log.length ? log.map((d, i) => i + 1) : [0])], "area")], "half",
            "each step = one death · killer in log below")]),
        row([card("Incoming damage timeline", [(() => {
          const inc = enc ? p.incoming_timeline.slice(Math.floor(enc.start_rel / data.bucket_s),
            Math.ceil((enc.start_rel + enc.duration_s) / data.bucket_s)) : p.incoming_timeline;
          const ds2 = downsample(inc, data.bucket_s, 160, enc ? enc.start_rel : 0);
          return timeSeries(ds2.labels, [series("Incoming DPS", ds2.values)], "area");
        })()], "full", p.incoming_timeline.length
          ? "damage taken per " + data.bucket_s + "s bucket · deaths at " + log.map(d => fmtClock(d.t_rel)).join(", ")
          : "incoming timeline not in this snapshot (older companion) — cumulative deaths above")]),
        row([card("Death log", [tbl([
          { label: "#", values: log.map((d, i) => i + 1), kind: "number", fmt: FN },
          { label: "Time", values: log.map(d => fmtClock(d.t_rel) + " (" + fmtDur(d.t_rel) + ")") },
          { label: "Encounter", values: log.map(d => { const e = encounters.find(x => String(x.id) === String(d.encounter));
              return e ? encLabel(e) + (outcomeLabel(e) ? " · " + outcomeLabel(e) : "") : (d.encounter || "—"); }), kind: "primary" },
          { label: "Killer", values: log.map(d => d.killer || "—") },
          { label: "Incoming 30s before (approx)", values: log.map(d => {
              const a = Math.max(0, Math.floor((d.t_rel - 30) / data.bucket_s));
              const b = Math.ceil(d.t_rel / data.bucket_s);
              return sum(p.incoming_timeline.slice(a, b)) * data.bucket_s; }), kind: "number", fmt: FC },
        ], Math.max(log.length, 1), false)], "full",
          log.length ? "" : "no death log in snapshot (live mode or flawless)")]),
      ]));
    }
    return dash(S);
  }
  const damageOutCsv = () => {
    const base = detailBase(); if (!base) return "";
    const p = scopedPlayer(base, encounters.find(e => e.id === playerFocus) || null, petsIncluded);
    const rows = [...p.powers].sort((a, b) => b.damage - a.damage)
      .filter(w => dmgCat === "All" || catKey(w.category) === dmgCat);
    return toCsv([["Power", "Category", "Pet", "Hits", "Damage", "%", "Avg", "Max", "Crit%", "CA%"],
      ...rows.map(w => [w.name, catKey(w.category), w.pet ? "yes" : "", w.hits, Math.round(w.damage),
        p.damage ? (100 * w.damage / p.damage).toFixed(1) : "0.0", Math.round(w.avg), Math.round(w.max),
        (100 * w.crit_rate).toFixed(1), (100 * w.ca_rate).toFixed(1)])]);
  };

  // ---------- encounters / 24h segmentation ----------
  // Segment modes over encounter aggregates (bounded memory, no raw events):
  // Encounter = each fight (5s idle gap) · Boss pull = boss fights only ·
  // 1m/5m/15m = time windows · Session = whole log. Idle gap shown per segment.
  function segments() {
    const sorted = [...encounters].sort((a, b) => a.start_rel - b.start_rel);
    const mk = (label, list) => {
      if (!list.length) return null;
      const start = Math.min(...list.map(e => e.start_rel));
      const end = Math.max(...list.map(e => e.start_rel + e.duration_s));
      const prev = sorted.filter(e => e.start_rel + e.duration_s <= start).pop();
      return { label, ids: list.map(e => e.id), list, start_rel: start,
        duration_s: list.reduce((a, e) => a + e.duration_s, 0),
        span_s: end - start, damage: list.reduce((a, e) => a + e.damage, 0),
        deaths: list.reduce((a, e) => a + sum(e.players, x => x.deaths), 0),
        idle_before_s: prev ? Math.max(0, start - (prev.start_rel + prev.duration_s)) : 0,
        boss: list.some(isBoss) };
    };
    if (segMode === "boss") return sorted.filter(isBoss).map(e => mk(encLabel(e), [e])).filter(Boolean);
    if (segMode === "session") { const g = mk("Whole session", sorted); return g ? [g] : []; }
    const win = { "1m": 60, "5m": 300, "15m": 900 }[segMode];
    if (win) {
      const buckets = new Map();
      sorted.forEach(e => { const k = Math.floor(e.start_rel / win);
        if (!buckets.has(k)) buckets.set(k, []); buckets.get(k).push(e); });
      return [...buckets.entries()].sort((a, b) => a[0] - b[0])
        .map(([k, list]) => mk(fmtClock(k * win) + "–" + fmtClock((k + 1) * win) + " · " + list.length + " fight(s)", list)).filter(Boolean);
    }
    return sorted.map(e => mk(encLabel(e), [e])).filter(Boolean);
  }
  function encountersLang() {
    let list = encounters.filter(e => encClass === "All" || s(e.class).toLowerCase() === encClass.toLowerCase());
    list = [...list].sort((a, b) => encSort === "damage" ? b.damage - a.damage
      : encSort === "duration" ? b.duration_s - a.duration_s
      : encSort === "dps" ? b.dps - a.dps : a.id - b.id);
    const cards = list.map(e => {
      const top = [...e.players].sort((a, b) => b.damage - a.damage)[0];
      return card(encLabel(e), [keyVals([
        ["Class", (isBoss(e) ? "🔥 " : "") + e.class + (outcomeLabel(e) ? " · " + outcomeLabel(e) : "")],
        ["Duration", e.duration_s, FD],
        ["Damage", e.damage, FC],
        ["DPS", e.dps || div(e.damage, e.duration_s), FC],
        ["Players", e.players.length, FN],
        ["Top damage", top ? top.name + " · " + fmtC(top.damage) : "—"],
        ["Deaths", sum(e.players, x => x.deaths), FN],
      ])], "third", "#" + e.id + (n(e.extra) ? " · +" + n(e.extra) + " more enemy types" : ""));
    });
    const rows = [];
    for (let i = 0; i < cards.length; i += 3) rows.push(row(cards.slice(i, i + 3)));
    const boss = encounters.filter(isBoss).length;
    const segs = segments();
    return dash([section("Encounters — " + encounters.length + " · Segments (" + segMode + ") — " + segs.length, [
      kpis([kpi("Encounters", encounters.length, FN, boss + " boss 🔥"),
        kpi("Combat time", data.combat_time_s, FD, "sum of encounter durations"),
        kpi("Log span", span, FD), kpi("Idle", data.idle_s, FD), kpi("Segments", segs.length, FN, segMode), kpi("Idle gaps", segs.filter(x => x.idle_before_s > 5).length, FN, "gaps >5s between fights")]),
      row([card("Segments — " + segMode, [tbl([
        { label: "Segment", values: segs.map(g => (g.boss ? "🔥 " : "") + g.label), kind: "primary" },
        { label: "Start", values: segs.map(g => fmtClock(g.start_rel)) },
        { label: "Combat", values: segs.map(g => g.duration_s), kind: "number", fmt: FD, total: "sum" },
        { label: "Span", values: segs.map(g => g.span_s), kind: "number", fmt: FD },
        { label: "Idle before", values: segs.map(g => g.idle_before_s), kind: "number", fmt: FD },
        { label: "Damage", values: segs.map(g => g.damage), kind: "bar", fmt: FC, total: "sum" },
        { label: "DPS", values: segs.map(g => div(g.damage, g.duration_s)), kind: "number", fmt: FC },
        { label: "Deaths", values: segs.map(g => g.deaths), kind: "number", fmt: FN, total: "sum" },
      ], Math.max(segs.length, 1), true)], "full", "click a segment pill above to filter the whole parser to it")]),
      row([
        card("Damage by encounter (top 15)", [bars(
          [...encounters].sort((a,b)=>b.damage-a.damage).slice(0,15).map(encLabel),
          [series("Damage", [...encounters].sort((a,b)=>b.damage-a.damage).slice(0,15).map(e=>e.damage))], "horizontal")], "two-thirds"),
        card("Encounter classes", [donut(["🔥 Boss","Medium","Trash","Other"],
          [boss, encounters.filter(e=>s(e.class).toLowerCase()==="medium").length,
           encounters.filter(e=>s(e.class).toLowerCase()==="trash").length,
           Math.max(0, encounters.length-boss-encounters.filter(e=>["medium","trash"].includes(s(e.class).toLowerCase())).length)], "Fights")], "third"),
      ]),
      ...(rows.length ? rows : [row([card("Encounters", [keyVals([["Encounters", 0, FN]])], "full",
        "no encounters in snapshot yet")])]),
    ], "Click an encounter below to filter the whole parser · checkboxes multi-select")]);
  }

  // ---------- diagnostics ----------
  function diagnosticsLang() {
    const boss = encounters.filter(isBoss).length;
    const med = encounters.filter(e => s(e.class).toLowerCase() === "medium").length;
    const trash = encounters.filter(e => s(e.class).toLowerCase() === "trash").length;
    return dash([section("Diagnostics", [
      kpis([kpi("Lines parsed", n(data.parse_health.parsed), FN),
        kpi("Dropped", n(data.parse_health.dropped), FN),
        kpi("Log span", span, FD), kpi("Combat time", data.combat_time_s, FD),
        kpi("Idle", data.idle_s, FD), kpi("Encounters", encounters.length, FN, boss + " boss")]),
      row([card("Parse stats", [keyVals([
        ["Raw lines (parsed + dropped)", lines, FN],
        ["Parsed", n(data.parse_health.parsed), FN],
        ["Dropped", n(data.parse_health.dropped), FN],
        ["Lines / sec", n(data.parse_health.lines_per_sec), FN],
        ["Players", players.length, FN], ["Pets (split rows)", data.pets.length, FN],
        ["Unknown powers", data.unknown_powers.length, FN],
        ["Detail snapshot", data.hasDetail ? "v2 (full)" : "v1 live (basic)"],
      ])], "half"),
        card("Encounter summary", [keyVals([
          ["Boss 🔥", boss, FN], ["Medium", med, FN], ["Trash", trash, FN],
          ["Other / live", encounters.length - boss - med - trash, FN],
          ["Combat time", data.combat_time_s, FD], ["Idle", data.idle_s, FD],
          ["Bucket size", data.bucket_s + "s"],
        ])], "half")]),
      row([
        card("Encounter class share", [segBar(["🔥 Boss", "Medium", "Trash", "Other"],
          [boss, med, trash, Math.max(0, encounters.length - boss - med - trash)])], "half"),
        card("Parse outcome", [donut(["Parsed", "Dropped"],
          [n(data.parse_health.parsed), n(data.parse_health.dropped)], "Lines")], "half"),
      ]),
      row([card("Why this number? — evidence states", [tbl([
        { label: "Metric", values: data.evidence.map(e => e.metric), kind: "primary" },
        { label: "Evidence", values: data.evidence.map(e => e.state), kind: "badge" },
        { label: "Why", values: data.evidence.map(e => e.why) },
      ], Math.max(data.evidence.length, 1), true)], "full",
        "Exact = recorded in the log · Derived = computed from recorded rows · Inferred = heuristic (not in log) · Partial = capped/unmapped · Unknown = not in log, never shown")]),
      row([card("Dual-engine verifier", [keyVals([
        ["Status", data.verification.ok ? "✓ shadow engine agrees" : "⚠ MISMATCH — see below"],
        ["Checks", n(data.verification.checks), FN],
        ["Mismatches", A(data.verification.mismatches).length, FN],
        ...A(data.verification.mismatches).map(m => ["Mismatch", s(m)]),
      ])], "full",
        "An independent shadow engine re-derives damage/healing totals; any disagreement surfaces here instead of silently publishing")]),
      row([card("Unknown / unmapped powers", [tbl([
        { label: "Power", values: data.unknown_powers.map(u => u.name), kind: "primary" },
        { label: "Hits", values: data.unknown_powers.map(u => u.hits), kind: "number", fmt: FN, total: "sum" },
      ], Math.max(data.unknown_powers.length, 1), true)], "full",
        data.unknown_powers.length ? "powers the parser could not map to a category" : "none — every power mapped")]),
      row([card("Encounters", [tbl([
        { label: "#", values: encounters.map(e => e.id), kind: "number", fmt: FN },
        { label: "Encounter", values: encounters.map(encLabel), kind: "primary" },
        { label: "Class", values: encounters.map(e => e.class), kind: "badge" },
        { label: "Start", values: encounters.map(e => fmtClock(e.start_rel)) },
        { label: "Duration", values: encounters.map(e => e.duration_s), kind: "number", fmt: FD },
        { label: "Damage", values: encounters.map(e => e.damage), kind: "bar", fmt: FC, total: "sum" },
        { label: "DPS", values: encounters.map(e => e.dps || div(e.damage, e.duration_s)), kind: "number", fmt: FC },
      ], Math.max(encounters.length, 1), true)], "full")]),
    ])]);
  }
  function diagnosticsAccordionLang() {
    const kvRows = obj => Object.entries(O(obj)).map(([k, v]) => [k, n(v)]).sort((a, b) => b[1] - a[1]);
    const types = kvRows(data.types), flags = kvRows(data.flags);
    const items = [
      { id: "evidence", title: "Why this number? — evidence states (" + data.evidence.length + " metrics)",
        content: uiTable([{ label: "Metric", values: data.evidence.map(e => e.metric) },
          { label: "Evidence", values: data.evidence.map(e => e.state) },
          { label: "Why", values: data.evidence.map(e => e.why) }]) },
      { id: "verifier", title: "Dual-engine verifier — " +
          (data.verification.ok ? "✓ agrees (" + fmtN(data.verification.checks) + " checks)"
            : "⚠ " + A(data.verification.mismatches).length + " mismatches"),
        content: uiTable([{ label: "Mismatch", values:
          A(data.verification.mismatches).length ? A(data.verification.mismatches).map(s) : ["— none; shadow totals match aggregates"] }]) },
      { id: "dropped", title: "Dropped lines (" + fmtN(data.parse_health.dropped) + ", " + data.dropped_samples.length + " samples)",
        content: uiTable([{ label: "Sample", values: data.dropped_samples.length ? data.dropped_samples : ["— none in snapshot"] }]) },
      { id: "types", title: "Damage types (" + types.length + ")",
        content: uiTable([{ label: "Type", values: types.map(x => x[0]) }, { label: "Count", values: types.map(x => x[1]), numeric: true }]) },
      { id: "flags", title: "Flags (" + flags.length + ")",
        content: uiTable([{ label: "Flag", values: flags.map(x => x[0]) }, { label: "Count", values: flags.map(x => x[1]), numeric: true }]) },
      { id: "unknown", title: "Unknown / unmapped powers (" + data.unknown_powers.length + ")",
        content: uiTable([{ label: "Power", values: data.unknown_powers.map(u => u.name) },
          { label: "Hits", values: data.unknown_powers.map(u => u.hits), numeric: true }]) },
      { id: "pets", title: "Pet attribution (" + data.pet_attribution.length + ")",
        content: uiTable([{ label: "Owner", values: data.pet_attribution.map(u => u.owner) },
          { label: "Pet", values: data.pet_attribution.map(u => "🐾 " + u.pet) },
          { label: "Damage", values: data.pet_attribution.map(u => u.damage), numeric: true },
          { label: "Hits", values: data.pet_attribution.map(u => u.hits), numeric: true }]) },
      { id: "classes", title: "Class detection (" + players.length + " players, inferred from powers)",
        content: uiTable([{ label: "Player", values: players.map(p => p.name + (p.handle ? " @" + p.handle : "")) },
          { label: "Class", values: players.map(p => p.class) },
          { label: "Evidence (top powers)", values: players.map(p =>
            [...p.powers].sort((a, b) => b.damage - a.damage).slice(0, 3).map(w => w.name).join(", ") || "—") }]) },
      { id: "fallbacks", title: "Icon / power-DB fallbacks (" +
          [...new Set(players.flatMap(p => p.powers.filter(w => !powerIconSrc(w.name)).map(w => w.name)))].length + " powers, initials tile)",
        content: uiTable([{ label: "Power (no wiki icon)", values:
            [...new Set(players.flatMap(p => p.powers.filter(w => !powerIconSrc(w.name)).map(w => w.name)))].sort() },
          { label: "Category", values: [...new Set(players.flatMap(p => p.powers.filter(w => !powerIconSrc(w.name)).map(w => w.name)))].sort()
            .map(name => { const w = players.flatMap(p => p.powers).find(x => x.name === name);
              return w ? catKey(w.category) : "Unknown"; }) }]) },
      { id: "encounters", title: "Encounter summary (" + encounters.length + ")",
        content: uiTable([{ label: "Encounter", values: encounters.map(encLabel) },
          { label: "Class", values: encounters.map(e => e.class) },
          { label: "Duration", values: encounters.map(e => fmtDur(e.duration_s)) },
          { label: "Damage", values: encounters.map(e => Math.round(e.damage)), numeric: true }]) },
      { id: "entities", title: "Entities — counted hits per target (" + Object.keys(O(data.entities)).length + ")",
        content: uiTable([{ label: "Target", values: Object.entries(O(data.entities)).sort((a, b) => b[1] - a[1]).slice(0, 100).map(x => x[0]) },
          { label: "Hits", values: Object.entries(O(data.entities)).sort((a, b) => b[1] - a[1]).slice(0, 100).map(x => x[1]), numeric: true }]) },
      { id: "parse", title: "Parse health",
        content: uiTable([{ label: "Field", values: ["Parsed", "Dropped", "Span", "Combat", "Idle", "Bucket"] },
          { label: "Value", values: [fmtN(data.parse_health.parsed), fmtN(data.parse_health.dropped),
            fmtDur(span), fmtDur(data.combat_time_s), fmtDur(data.idle_s), data.bucket_s + "s"] }]) },
    ];
    return accordionLang(items);
  }
  const exportJson = () => { if (!data) { setStatus("Nothing to export yet — open a Past Log or connect Live first."); return; }
    download("dpspulse-diagnostics.json",
    JSON.stringify({ file: shownName, parse_health: data.parse_health, detail: snap.detail || null,
      players: players.map(p => ({ name: p.name, handle: p.handle, class: p.class, damage: p.damage,
        dps: p.dps, combat_dps: p.combat_dps, hits: p.hits, deaths: p.deaths })) }, null, 2), "application/json"); };
  const exportDiagnostics = () => { setStatus("Collecting diagnostics (redacted, safe to share)…");
    tauriInvoke("export_diagnostics").then(r => setStatus(s(r) || "Diagnostics exported."))
      .catch(e => setStatus("Diagnostics export failed — " + s(e && e.message || e))); };
  const exportBundle = () => { if (!data) { setStatus("Nothing to export yet — open a Past Log or connect Live first."); return; }
    download("dpspulse-improvement-bundle.json",
    JSON.stringify({ bundle: "dpspulse-improvement", file: shownName, parse_health: data.parse_health,
      span_s: span, combat_time_s: data.combat_time_s, idle_s: data.idle_s,
      dropped_samples: data.dropped_samples, unknown_powers: data.unknown_powers,
      types: data.types, flags: data.flags, pet_attribution: data.pet_attribution,
      entities: data.entities, evidence: data.evidence, verification: data.verification,
      encounters: encounters.map(e => ({ id: e.id, name: e.name, extra: e.extra, class: e.class,
        outcome: e.outcome, player_deaths: e.player_deaths, boss_killed: e.boss_killed,
        targets: e.targets, duration_s: e.duration_s, damage: e.damage })),
      detail: snap.detail || null,
      registry_note: "Debuff windows/glow are a multiplier approximation (debuffs not in log); " +
        "Kill/Wipe detected inference; combat_dps = damage / player in-combat encounter time. " +
        "Contains player names/handles from the log — check before sharing.",
      note: "Single-JSON improvement bundle (no zip dependency)." }, null, 2), "application/json"); };

  // ---------- render ----------
  // Streaming build-in: each view remounts (key) and sections fade-up staggered
  // (OpenUI streaming feel); charts/tables/KPIs animate + hover via dashboard-library.

  const pickTime = t => { const e = encounters.find(x => t >= x.start_rel && t <= x.start_rel + x.duration_s)
      || [...encounters].sort((a, b) => Math.abs(a.start_rel - t) - Math.abs(b.start_rel - t))[0];
    if (e) openEncounter(e.id); };
  const homeAlive = () => {
    const partyTl = [];
    players.forEach(pl => A(pl.timeline).forEach((v, i) => { partyTl[i] = (partyTl[i] || 0) + n(v); }));
    const top = [...players].sort((a, b) => b.damage - a.damage).slice(0, 5);
    const total = sum(players, p => p.damage);
    return (<div>
      <AliveChart title="Party DPS" subtitle="hover = crosshair · drag = zoom · click = filter to that fight"
        dark={dark} bucketS={data.bucket_s || 5} startS={0} onPickTime={pickTime}
        seriesList={[{ name: "Party", values: (partyTl.length ? partyTl : [0]).map(v => v / (data.bucket_s || 5)) },
          ...top.slice(0, 3).map(pl => ({ name: pl.name, values: A(pl.timeline).map(v => v / (data.bucket_s || 5)) }))]} />
      <div style={{ margin: "16px 32px 0" }}><div className="dps-card" style={{ border: "1px solid " + line,
        borderRadius: 18, background: surface, padding: "18px 20px" }}>
        <div style={{ fontWeight: 700, fontSize: 16, marginBottom: 10 }}>Damage leaderboard</div>
        {top.map((pl, i) => (
          <button key={pkey(pl)} className="dps-leader" title={"Open " + pl.name} aria-label={"Open " + pl.name}
            onClick={() => openPlayer(pkey(pl))}>
            <span style={{ width: 22, color: muted, fontWeight: 700 }}>{i + 1}</span>
            <ClassIcon cls={pl.class} size={26} />
            <span style={{ fontWeight: 600, minWidth: 150, textAlign: "left" }}>{pl.name}</span>
            <span className="dps-leader-bar"><i style={{ width: (top[0].damage ? 100 * pl.damage / top[0].damage : 0) + "%",
              background: CHART_COLORS[i % CHART_COLORS.length] }} /></span>
            <b>{fmtC(pl.damage)}</b><span style={{ color: muted }}>{fmtShare(pl.damage, total)}</span>
            <span style={{ color: muted }}>›</span>
          </button>))}
      </div></div>
    </div>);
  };
  const compareAlive = () => {
    const sel = comparePlayers();
    const enc = encounters.find(e => e.id === compareFocus) || null;
    return <AliveChart title="DPS Timeline" subtitle={(enc ? encLabel(enc) + " · " : "Whole log · ") + "legend toggles · drag zooms · click filters fight"}
      dark={dark} bucketS={data.bucket_s || 5} startS={0} onPickTime={pickTime}
      seriesList={sel.map(p => ({ name: p.name, values: (A(p.timeline).length ? A(p.timeline) : [0]).map(v => v / (data.bucket_s || 5)) }))} />;
  };
  const playerAlive = () => {
    const base = detailBase(); if (!base) return null;
    const p = scopedPlayer(base, encounters.find(e => e.id === playerFocus) || null, petsIncluded);
    return <AliveChart title={tlMode === "buff" ? "Buff timeline — CA / Crit cast rate (approx)" : "DPS timeline — " + p.name}
      subtitle="drag zooms · click filters to that fight" dark={dark}
      bucketS={data.bucket_s || 5} startS={0} onPickTime={pickTime}
      seriesList={[{ name: p.name, values: (A(p.timeline).length ? A(p.timeline) : [0]).map(v => v / (data.bucket_s || 5)) }]} />;
  };
  const dashRenderer = (lang, key) => (
    <ThemeProvider key={key + "-" + mode} mode={mode} lightTheme={lightTheme} darkTheme={darkTheme}>
      <div className="dps-stream" style={{margin:"0 auto",padding:"0 32px"}}>
        <Renderer response={lang} library={library} />
      </div>
    </ThemeProvider>
  );
  const uiRenderer = (lang, key) => (
    <UITheme key={key} mode={mode} lightTheme={uiLight} darkTheme={uiDark}><Renderer response={lang} library={openuiLibrary} /></UITheme>
  );
  const sortPill = (label, key) => pill(label + (sort.key === key ? (sort.dir === -1 ? " ↓" : " ↑") : ""),
    sort.key === key, () => setSort(sort.key === key ? { key, dir: -sort.dir } : { key, dir: key === "name" || key === "class" ? 1 : -1 }),
    { key: "sort-" + key, title: "Sort by " + label });

  const partyControls = () => {
    const validCompare = compareSel.filter(k => players.some(pl => pkey(pl) === k));
    return (
      <div>
        {encFilter.length > 0 && bar([
          <span key="b" style={{ fontSize: 13, fontWeight: 600, color: dark ? "#fdba74" : "#c2410c" }}>
            🔶 {combinedLabel || ("Filtered to " + encFilter.map(id => { const e = encounters.find(x => x.id === id); return e ? encLabel(e) : "#" + id; }).join(", "))}
          </span>,
          pill("Clear filter", false, clearEncFilter, { key: "clearf" }),
        ])}
        {bar([
          pill("Split Pets" + (splitPets ? " ✓" : ""), splitPets, () => setSplitPets(!splitPets),
            { key: "split", pressed: splitPets, title: data.pets.length ? "Split pet/companion damage into separate rows (" + data.pets.length + ")" : "No pet rows in snapshot" }),
          blackBtn("Compare Players (" + validCompare.length + ")", () => setView("compare"),
            { key: "cmp", disabled: validCompare.length < 2, title: "Tick 2+ players in the table to compare" }),
          validCompare.length < 2 && <span key="hint" style={{ fontSize: 12, color: muted }}>tick 2+ players in the table · click a row to analyse · click a header to sort</span>,
          helpBtn("players", "Players — drill in",
            "Click a row for the full attack breakdown. Tick checkboxes to compare. DPS includes idle; Combat DPS only counts encounter time."),
        ])}
      </div>
    );
  };

  const rotCatMatch = a => rotCats.includes(catKey(a.category)) || (a.dot && rotCats.includes("DoT"));
  // Real icon lanes: drag-pan, wheel zoom, Ctrl-wheel zoom, Shift-wheel
  // pan, cast tooltip, approx debuff bands/glow. Icon cap per lane keeps
  // DOM bounded on raid logs; zoom in to see every cast.
  function RotationLanes() {
    const vis = span > 0 ? span / (zoom / 100) : 0;
    const start = Math.min(rotStart, Math.max(0, span - vis)), end = start + vis;
    const allActs = players.flatMap(pl => pl.activations);
    const scopedActs = debuffScope === "power" && debuffPower
        ? allActs.filter(a => a.power === debuffPower)
      : debuffScope === "target" && debuffTarget
        ? players.flatMap(pl => A(pl.raw_hits)).filter(h => h.target === debuffTarget)
      : allActs;
    const wins = rotShowDebuff && rotCats.length && debuffScope !== "player"
      ? debuffWindowsApprox(scopedActs, debuffOpts) : [];
    const winsFor = pl => !rotShowDebuff ? []
      : debuffScope === "player" ? debuffWindowsApprox(pl.activations, debuffOpts) : wins;
    const dragRef = React.useRef(null);
    const maxDmg = Math.max(1, ...players.flatMap(pl => pl.activations
      .filter(a => a.t_rel >= start && a.t_rel < end).map(a => a.damage)), 1);
    const lanesAll = [...players].sort((a, b) => b.damage - a.damage);
    const lanes = lanesAll.slice(0, 25).map(pl => {
      const acts = pl.activations.filter(a => rotCatMatch(a) && a.t_rel >= start && a.t_rel < end);
      const CAP = 180;
      const shown = acts.length > CAP ? [...acts].sort((a, b) => b.damage - a.damage).slice(0, CAP) : acts;
      return { pl, acts, shown, capped: acts.length > CAP };
    }).filter(l => l.acts.length || zoom === 100);
    const totalShown = sum(lanes, l => l.acts.length);
    const xPct = t => vis > 0 ? 100 * (t - start) / vis : 0;
    const onWheel = e => {
      const rect = e.currentTarget.getBoundingClientRect();
      const frac = Math.min(1, Math.max(0, (e.clientX - rect.left - 150) / Math.max(1, rect.width - 150)));
      if (e.shiftKey) { setRotStart(Math.min(Math.max(0, span - vis),
        start + (e.deltaY > 0 ? vis * 0.15 : -vis * 0.15))); return; }
      const nz = Math.min(1600, Math.max(100, Math.round(zoom * (e.deltaY < 0 ? 1.25 : 0.8))));
      const nvis = span / (nz / 100), center = start + frac * vis;
      setZoom(nz); setRotStart(Math.min(Math.max(0, span - nvis), Math.max(0, center - frac * nvis)));
    };
    return (
      <div style={{ margin: "16px auto 0", padding: "0 32px" }}>
        <div className="dps-card" style={{ border: "1px solid " + line, borderRadius: 16,
          background: surface, padding: "20px", overflow: "hidden" }}>
          <div style={{ display: "flex", gap: 12, alignItems: "baseline", flexWrap: "wrap" }}>
            <span style={{ fontWeight: 700, fontSize: 16 }}>Party Rotation — icon lanes</span>
            <span style={{ fontSize: 12, color: muted }}>
              {fmtN(totalShown)} activations · {fmtClock(start)}–{fmtClock(end)} · drag to pan · wheel / Ctrl-wheel zoom · Shift-wheel scroll
              {rotCats.length === 0 ? " · 0 activations (all SHOW chips off — approx debuff bands remain)" : ""}
            </span>
          </div>
          <div role="img" aria-label={"Party rotation lanes, " + fmtN(totalShown) + " casts. Drag to pan, scroll to zoom."}
            title="Drag to pan · wheel zoom · Shift-wheel scroll"
            style={{ position: "relative", marginTop: 12, cursor: "grab", touchAction: "none" }}
            onWheel={onWheel}
            onPointerDown={e => { dragRef.current = { x: e.clientX, start }; e.currentTarget.setPointerCapture(e.pointerId); }}
            onPointerMove={e => { const d = dragRef.current; if (!d) return;
              const w = e.currentTarget.getBoundingClientRect().width - 150;
              setRotStart(Math.min(Math.max(0, span - vis), Math.max(0, d.start - (e.clientX - d.x) / Math.max(1, w) * vis))); }}
            onPointerUp={() => { dragRef.current = null; }}
            onPointerLeave={() => { dragRef.current = null; setRotHover(null); }}>
            {wins.filter(([a, b]) => b >= start && a <= end).map(([a, b], i) => (
              <div key={"w" + i} title="Approx debuff window (multiplier heuristic — debuffs not in log)"
                style={{ position: "absolute", top: 0, bottom: 0,
                  left: "calc(150px + (100% - 150px) * " + Math.max(0, xPct(a)) / 100 + ")",
                  width: "calc((100% - 150px) * " + Math.max(0.2, xPct(Math.min(b, end)) - Math.max(0, xPct(a))) / 100 + ")",
                  background: "rgba(22,183,111,0.13)", borderLeft: "1px solid rgba(22,183,111,0.35)",
                  borderRight: "1px solid rgba(22,183,111,0.35)", pointerEvents: "none" }} />
            ))}
            {lanes.map(l => (
              <div key={pkey(l.pl)} style={{ display: "flex", alignItems: "center", height: 44,
                borderBottom: "1px solid " + line, position: "relative" }}>
                <div style={{ width: 150, flex: "0 0 150px", display: "flex", gap: 8, alignItems: "center",
                  overflow: "hidden", paddingRight: 8 }}>
                  <ClassIcon cls={l.pl.class} size={22} />
                  <button className="dps-pill" title={"Open " + l.pl.name} aria-label={"Open " + l.pl.name}
                    onPointerDown={e => e.stopPropagation()} onClick={() => openPlayer(pkey(l.pl))}
                    style={{ fontSize: 12, fontWeight: 600, whiteSpace: "nowrap", overflow: "hidden",
                      textOverflow: "ellipsis", background: "none", border: "none", cursor: "pointer",
                      color: ink, fontFamily: "Inter, sans-serif", padding: 0, textAlign: "left" }}>{l.pl.name}</button>
                  <span style={{ fontSize: 11, color: muted }}>{fmtN(l.acts.length)}{l.capped ? "+" : ""}</span>
                </div>
                <div style={{ position: "relative", flex: 1, height: "100%" }}>
                  {debuffScope === "player" && winsFor(l.pl).filter(([a, b]) => b >= start && a <= end).map(([a, b], i) => (
                    <div key={"pw" + i} title="Approx debuff window (per-player p10 baseline)"
                      style={{ position: "absolute", top: 0, bottom: 0,
                        left: Math.max(0, xPct(a)) + "%",
                        width: Math.max(0.2, xPct(Math.min(b, end)) - Math.max(0, xPct(a))) + "%",
                        background: "rgba(22,183,111,0.13)", pointerEvents: "none" }} />
                  ))}
                  {l.shown.map((a, i) => {
                    const sz = Math.round(16 + 18 * Math.sqrt(a.damage / maxDmg));
                    const ring = a.deflected ? "#d6d3d1" : a.crit ? "#eab308" : a.flank ? "#3b82f6" : a.cast ? "#6366f1" : "transparent";
                    const glow = rotShowDebuff && inWindow(a.t_rel, winsFor(l.pl));
                    return (
                      <span key={i} title={a.power + " · " + l.pl.name + " · " + fmtClock(a.t_rel) + " · " + fmtC(a.damage) + (a.cast ? " · ⌖ recorded cast" : " · grouped from hits")}
                        onMouseEnter={() => setRotHover({ ...a, player: l.pl.name, glow })}
                        onMouseLeave={() => setRotHover(null)}
                        style={{ position: "absolute", left: "calc(" + xPct(a.t_rel) + "% - " + sz / 2 + "px)",
                          top: "calc(50% - " + sz / 2 + "px)", width: sz, height: sz, borderRadius: 6,
                          boxShadow: "0 0 0 2px " + ring + (glow ? ", 0 0 6px 1px rgba(168,85,247,0.55)" : ""),
                          opacity: a.deflected ? 0.55 : 1, zIndex: glow ? 2 : 1 }}>
                        <PowerIcon name={a.power} category={a.category} size={sz} />
                      </span>);
                  })}
                </div>
              </div>
            ))}
            {!lanes.length && <div style={{ padding: 16, color: muted, fontSize: 13 }}>
              No activations in this window — widen zoom or enable SHOW chips.</div>}
          </div>
          <div style={{ display: "flex", justifyContent: "space-between", fontSize: 11, color: muted,
            marginLeft: 150, marginTop: 6 }}>
            {[0, 0.25, 0.5, 0.75, 1].map(f => <span key={f}>{fmtClock(start + f * vis)}</span>)}
          </div>
          {rotHover && (
            <div style={{ marginTop: 10, border: "1px solid " + line, borderRadius: 12, padding: "10px 14px",
              fontSize: 13, display: "flex", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
              <PowerIcon name={rotHover.power} category={rotHover.category} size={30} />
              <b>{rotHover.power}</b><span style={{ color: muted }}>{rotHover.player} · {fmtClock(rotHover.t_rel)} · {catKey(rotHover.category)}{rotHover.dot ? " · DoT" : ""}</span>
              <span>This cast <b>{fmtC(rotHover.damage)}</b></span>
              <span>{rotHover.cast ? "⌖ Recorded cast (resource " + fmtN(rotHover.resource) + ")" : "Grouped from hits (no cast marker)"}</span>
              <span>Raw actual/base <b>{fmtC(rotHover.damage)} / {fmtC(rotHover.base)}</b>
                {rotHover.base ? " (" + (rotHover.damage / rotHover.base).toFixed(2) + "×)" : ""}</span>
              <span>{rotHover.glow ? "🟣 Inside approx debuff window" : "Outside approx debuff window"}</span>
              {[rotHover.flank && "🔵 CA", rotHover.crit && "🟡 Crit", rotHover.deflected && "⚪ Deflected"]
                .filter(Boolean).map(x => <span key={x}>{x}</span>)}
              {!rotHover.glow && rotHover.base > 0 && <span style={{ color: dark ? "#fdba74" : "#c2410c" }}>
                ⚠ Below window — cast landed outside the approx debuff window</span>}
            </div>
          )}
          {lanes.some(l => l.capped) && <div style={{ fontSize: 12, color: muted, marginTop: 8 }}>
            Dense lanes show the 180 biggest casts in view; top 25 players by damage — zoom in for every cast.</div>}
        </div>
      </div>
    );
  }

  const rotationControls = () => {
    return bar([
          label13("Party Rotation · SHOW"),
          helpBtn("rotation", "Party Rotation lanes",
            "One lane per player, one icon per cast (bigger = more damage). 🔵 ring = Combat Advantage, 🟡 = Crit, ⚪ = Deflected. Green bands / purple glow = approx debuff windows (debuffs are not in the log, so this is a multiplier estimate). Drag to pan, scroll to zoom."),
          ...ROT_CATS.map(c => pill(c, rotCats.includes(c), () => toggleIn(rotCats, setRotCats, c), { key: "rot-" + c, title: "Show " + c + " casts", pressed: rotCats.includes(c) })),
          label13("Zoom"),
          pill("−", false, () => setZoom(Math.max(100, Math.round(zoom / 1.5))), { key: "z-", title: "Zoom out rotation" }),
          <span key="zp" style={{ fontSize: 13, fontWeight: 600 }}>{zoom}%</span>,
          pill("+", false, () => setZoom(Math.min(1600, Math.round(zoom * 1.5))), { key: "z+", title: "Zoom in rotation" }),
          pill("Fit", zoom === 100 && rotStart === 0, () => { setZoom(100); setRotStart(0); }, { key: "zfit", title: "Fit whole fight", pressed: zoom === 100 && rotStart === 0 }),
          zoom > 100 && <input key="pan" type="range" aria-label="Pan rotation window" min="0" max={Math.max(0, Math.round(span - span / (zoom / 100)))}
            value={Math.min(rotStart, Math.max(0, span - span / (zoom / 100)))}
            onChange={e => setRotStart(+e.target.value)} style={{ width: 160 }} title="Pan rotation window" />,
          pill("⚙ Settings", rotSettings, () => setRotSettings(!rotSettings), { key: "rset", pressed: rotSettings, title: "Rotation / debuff settings" }),
          rotSettings && pill("Approx debuff bands/glow" + (rotShowDebuff ? " ✓" : ""), rotShowDebuff,
            () => setRotShowDebuff(!rotShowDebuff), { key: "rdeb", pressed: rotShowDebuff, title: "Multiplier heuristic — debuffs are not in the log" }),
          rotSettings && label13("Debuff baseline"),
          rotSettings && pill("p10 baseline", debuffBaseline === "p10", () => setDebuffBaseline("p10"),
            { key: "db-p10", title: "10th-percentile cast multiplier as baseline" }),
          rotSettings && pill("Mean baseline", debuffBaseline === "mean", () => setDebuffBaseline("mean"), { key: "db-mean" }),
          rotSettings && label13("Scope"),
          ...(rotSettings ? [["party", "Party"], ["player", "Per player"], ["power", "Per power"], ["target", "Per target"]]
            .map(([k, l]) => pill(l, debuffScope === k, () => setDebuffScope(k), { key: "db-scope-" + k })) : []),
          rotSettings && debuffScope === "power" && (
            <select key="db-power" aria-label="Debuff scope power" title="Debuff scope power" value={debuffPower} onChange={e => setDebuffPower(e.target.value)}
              style={{ fontFamily: "Inter, sans-serif", fontSize: 13, borderRadius: 8, padding: "6px 12px",
                border: "1px solid " + line, background: surface, color: ink }}>
              <option value="">Power: all</option>
              {[...new Set(players.flatMap(pl => pl.activations.map(a => a.power)))].sort()
                .map(pw => <option key={pw} value={pw}>{pw}</option>)}
            </select>),
          rotSettings && debuffScope === "target" && (
            <select key="db-target" aria-label="Debuff scope target" title="Debuff scope target" value={debuffTarget} onChange={e => setDebuffTarget(e.target.value)}
              style={{ fontFamily: "Inter, sans-serif", fontSize: 13, borderRadius: 8, padding: "6px 12px",
                border: "1px solid " + line, background: surface, color: ink }}>
              <option value="">Target: all</option>
              {Object.keys(O(data.entities)).sort().slice(0, 200)
                .map(t => <option key={t} value={t}>{t}</option>)}
            </select>),
          rotSettings && <span key="db-th" style={{ fontSize: 12, color: muted }}>
            Glow threshold {debuffThreshold.toFixed(2)}× baseline{" "}
            <input type="range" aria-label="Debuff glow threshold" title="Debuff glow threshold" min="1.05" max="2" step="0.05" value={debuffThreshold}
              onChange={e => setDebuffThreshold(+e.target.value)} style={{ width: 110, verticalAlign: "middle" }} />
          </span>,
          rotSettings && pill("All SHOW on", false, () => setRotCats(ROT_CATS), { key: "rall" }),
          rotSettings && pill("All SHOW off", false, () => setRotCats([]), { key: "rnone" }),
          <span key="legend" style={{ fontSize: 12, color: muted }}>
            <span style={{ color: "#3b82f6" }}>●</span> CA{" "}
            <span style={{ color: "#eab308" }}>●</span> Crit{" "}
            <span style={{ color: "#d6d3d1" }}>●</span> Deflected{" "}
            <span style={{ color: "#a855f7" }}>●</span> Debuff glow (approx){" "}
            <span style={{ color: "#16b76f" }}>▮</span> Debuff window (approx)
          </span>,
        ]);
  };

  const compareControls = () => {
    const sel = comparePlayers();
    const actPowers = [...new Set(sel.flatMap(p => p.activations.map(a => a.power)))].sort();
    return (
      <div>
        {bar([pill("← Players", false, () => setView("party"), { key: "back" }),
          pill("Pets Included" + (comparePets ? " ✓" : ""), comparePets, () => setComparePets(!comparePets), { key: "pets", pressed: comparePets, title: "Fold pet damage into owners" }),
          blackBtn("Export CSV", () => download("dpspulse-compare.csv", compareCsv(), "text/csv"),
            { key: "csv", disabled: sel.length < 2, title: sel.length < 2 ? "Tick 2+ players first" : "Export compare CSV" }),
          label13(sel.map(p => p.name).join(" vs ")),
          helpBtn("compare", "Compare players",
            "Same fight, side by side: DPS timeline, category totals, every activation, top powers, per-encounter splits. Focus chips rescope everyone to one boss pull; Pets Included folds companions into owners.")])}
        {focusChips(compareFocus)}
        {bar([label13("Compare"),
          ...["DPS Timeline", "Category Totals", "Activations", "Powers", "Per-Encounter"].map(t =>
            pill(t, compareSub === t, () => setCompareSub(t), { key: "sub-" + t }))])}
        {compareSub === "Activations" && bar([
          label13("Category"),
          ...["All", ...ROT_CATS].map(c =>
            pill(c, compareActCat === c, () => setCompareActCat(c), { key: "ac-" + c })),
          <select key="pow" aria-label="Filter activations by power" title="Filter activations by power" value={compareActPower} onChange={e => setCompareActPower(e.target.value)}
            style={{ fontFamily: "Inter, sans-serif", fontSize: 13, borderRadius: 8, padding: "6px 12px",
              border: "1px solid " + line, background: surface, color: ink }}>
            <option value="All">Per-Skill: All powers</option>
            {actPowers.map(pw => <option key={pw} value={pw}>{pw}</option>)}
          </select>,
        ])}
      </div>
    );
  };

  const playerControls = () => {
    const base = detailBase();
    if (!base) return null;
    const p = scopedPlayer(base, encounters.find(e => e.id === playerFocus) || null, petsIncluded);
    const tabs = fewer ? CORE_TABS : [...CORE_TABS.slice(0, 3), ...EXTRA_TABS, "Deaths"];
    const cats = ["All", ...catTotals(p.powers).map(c => c.cat)];
    return (
      <div>
        {bar([pill("← Players", false, () => setView("party"), { key: "back" }),
          label13(base.name + (base.handle ? " @" + base.handle : "") + " · " + base.class),
          helpBtn("player", "Player detail",
            "Overview = top powers + headline stats. Timeline & Powers = DPS graph and cast drilldown to raw hits. Damage Out = full attack breakdown. Healing / Taken / Shielding / Timing / Positioning / Deaths cover the rest. Focus chips rescope to one boss."),
          pill("Pets Included" + (petsIncluded ? " ✓" : ""), petsIncluded, () => setPetsIncluded(!petsIncluded),
            { key: "pets", pressed: petsIncluded, title: "Off = pet powers filtered out (approx)" }),
          blackBtn("Open in Simulator (copy powers)", () => copy(JSON.stringify({
            player: base.name, handle: base.handle, class: base.class,
            powers: p.powers.map(w => ({ name: w.name, category: catKey(w.category), pet: w.pet,
              hits: w.hits, damage: Math.round(w.damage), crit_rate: w.crit_rate, ca_rate: w.ca_rate })),
          }, null, 2), "Simulator powers"), { key: "sim" }),
          blackBtn("Simulator powers CSV", () => copy(damageOutCsv(), "Simulator CSV"), { key: "simcsv" }),
          copied && <span key="simok" style={{ fontSize: 12, color: muted }}>
            Copied {copied} ✓ — Simulator handoff: open Simulator → Power Matching → Import → paste → match powers → run</span>,
          fewer && pill("+6 more", false, () => setFewer(false), { key: "more", title: "Healing, Damage Taken, Shielding, Timing, Positioning, Other" })])}
        {focusChips(playerFocus)}
        {bar(tabs.map(t => pill(t === "Deaths" ? "🔴 Deaths (" + p.deaths + ")" : t,
          playerTab === t, () => setPlayerTab(t), { key: "pt-" + t })))}
        {playerTab === "Damage Out" && bar([
          label13("Category"),
          ...cats.map(c => pill(c + (c === "All" ? "" : " " + fmtShare(
            (catTotals(p.powers).find(x => x.cat === c) || {}).damage || 0, p.damage)),
            dmgCat === c, () => setDmgCat(c), { key: "dc-" + c })),
          blackBtn("Copy table", () => copy(damageOutCsv().replace(/"/g, ""), "Damage Out"), { key: "copy" }),
          blackBtn("Export CSV", () => download("dpspulse-" + base.name + "-damage.csv", damageOutCsv(), "text/csv"), { key: "csv" }),
          copied && <span key="cp" style={{ fontSize: 12, color: muted }}>Copied {copied} ✓</span>,
        ])}
        {(playerTab === "Healing" || playerTab === "Shielding") && bar([
          blackBtn("Copy / CSV", () => {
            const rows = playerTab === "Healing" ? p.healing_powers : p.shielding_powers;
            download("dpspulse-" + base.name + "-" + playerTab.toLowerCase() + ".csv",
              toCsv([["Power", "Amount", "Hits", "Max"], ...rows.map(w => [w.name, Math.round(w.amount), w.hits, Math.round(w.max)])]), "text/csv");
          }, { key: "csv2" })])}
        {playerTab === "Damage Taken" && bar([
          pill("By Source", takenMode === "source", () => setTakenMode("source"), { key: "ts" }),
          pill("By Type", takenMode === "type", () => setTakenMode("type"), { key: "tt" }),
          blackBtn("Export CSV", () => download("dpspulse-" + base.name + "-taken.csv",
            takenMode === "source"
              ? toCsv([["Source", "Power", "Hits", "Damage", "Max"], ...p.taken_by_source.map(w => [w.source, w.power, w.hits, Math.round(w.damage), Math.round(w.max)])])
              : toCsv([["Type", "Hits", "Damage", "Max"], ...p.taken_by_type.map(w => [w.type, w.hits, Math.round(w.damage), Math.round(w.max)])]),
            "text/csv"), { key: "csv3" }),
        ])}
        {playerTab === "Timeline & Powers" && bar([
          pill("DPS", tlMode === "dps", () => setTlMode("dps"), { key: "tlm-dps" }),
          pill("Buffs (CA/Crit)", tlMode === "buff", () => setTlMode("buff"), { key: "tlm-buff" }),
          label13("Activations"),
          ...["All", "Activated", "Class", "Procs", "Pets"].map(c =>
            pill(c, tlChip === c, () => setTlChip(c), { key: "tl-" + c })),
        ])}
        {playerTab === "Positioning" && bar([
          label13("CA multiplier"),
          <input key="cam" type="number" aria-label="Combat Advantage multiplier" title="Combat Advantage multiplier" min="1" max="2" step="0.01" value={caMult}
            onChange={e => setCaMult(Math.min(2, Math.max(1, +e.target.value || 1.15)))}
            style={{ width: 76, fontFamily: "Inter, sans-serif", fontSize: 13, borderRadius: 8,
              padding: "6px 10px", border: "1px solid " + line, background: surface, color: ink }} />,
          <span key="camn" style={{ fontSize: 12, color: muted }}>× — CA damage share re-priced live (approx; true CA bonus not in log)</span>,
        ])}
        {playerTab === "Timing" && bar([
          pill("Include Encounter powers" + (timingEnc ? " ✓" : ""), timingEnc, () => setTimingEnc(!timingEnc), { key: "te" }),
          <span key="tn" style={{ fontSize: 12, color: muted }}>approx — see note in table · assumed cooldown</span>,
          <input key="cd" type="number" aria-label="Assumed cooldown seconds" title="Assumed cooldown (seconds)" min="1" max="120" value={assumedCd}
            onChange={e => setAssumedCd(Math.max(1, +e.target.value || 12))}
            style={{ width: 64, fontFamily: "Inter, sans-serif", fontSize: 13, borderRadius: 8,
              padding: "6px 10px", border: "1px solid " + line, background: surface, color: ink }} />,
          <span key="cds" style={{ fontSize: 12, color: muted }}>s</span>,
        ])}
      </div>
    );
  };

  const encountersControls = () => (
    <div>
      {bar([label13("Class"),
        ...["All", "Boss", "Medium", "Trash"].map(c => pill(c, encClass === c, () => setEncClass(c), { key: "ec-" + c })),
        label13("Sort"),
        ...[["id", "#"], ["damage", "Damage"], ["duration", "Duration"], ["dps", "DPS"]].map(([k, l]) =>
          pill(l, encSort === k, () => setEncSort(k), { key: "es-" + k })),
        blackBtn("Filter party to checked (" + encChecked.length + ")",
          () => { applyEncFilter(encChecked); setCombinedLabel(""); },
          { key: "apply", disabled: !encChecked.length }),
        pill("Combine checked", false, () => {
            applyEncFilter(encChecked);
            setCombinedLabel("Combined segment: " + encChecked.length + " fights (" +
              fmtDur(sum(encounters.filter(e => encChecked.includes(e.id)), e => e.duration_s)) + " combat, " +
              fmtC(sum(encounters.filter(e => encChecked.includes(e.id)), e => e.damage)) + ")");
          }, { key: "combine", disabled: encChecked.length < 2, title: "Treat checked fights as one combined segment filter" }),
        pill("Split / clear selection", false, () => { setEncChecked([]); clearEncFilter(); },
          { key: "split", title: "Split combined segment back to individual fights" }),
        encFilter.length > 0 && pill("Clear filter", false, clearEncFilter, { key: "cf" }),
      ])}
      {bar([label13("Segment by"),
        helpBtn("encounters", "Encounters & segments",
          "A segment is a slice of the log: each encounter, boss pulls only, fixed 1m/5m/15m windows, or the whole session — handy for 24h logs. Check fights and Filter/Combine to rescope the whole parser to just those pulls."),
        ...[["encounter", "Encounter (5s gap)"], ["boss", "Boss pull"], ["1m", "Time 1m"], ["5m", "Time 5m"], ["15m", "Time 15m"], ["session", "Session"]]
          .map(([k, l]) => pill(l, segMode === k,
            () => { setSegMode(k); setEncClass(k === "boss" ? "Boss" : "All"); }, { key: "seg-" + k })),
        <span key="segn" style={{ fontSize: 12, color: muted }}>24h /combatlog 1: every fight segmented, idle gaps shown, click segment to filter</span>,
      ])}
      {segMode !== "encounter" && segMode !== "boss" && bar(segments().map((g, i) => pill(
        (g.boss ? "🔥 " : "") + g.label + " · " + fmtDur(g.duration_s) + " combat · " + fmtC(g.damage) +
          (g.idle_before_s > 5 ? " · idle " + fmtDur(g.idle_before_s) + " before" : ""),
        encFilter.length === g.ids.length && g.ids.every(id => encFilter.includes(id)),
        () => { applyEncFilter(g.ids);
          setCombinedLabel(g.ids.length > 1 ? "Segment: " + g.label : ""); },
        { key: "segm-" + i, title: "Filter party to this segment" })))}
      {bar([label13("Mob type"),
        <input key="mobq" type="search" aria-label="Search boss or mob" title="Search boss or mob"
          value={mobQuery} onChange={e => setMobQuery(e.target.value)}
          placeholder="search boss / mob…" style={{ fontFamily: "Inter, sans-serif", fontSize: 13,
            borderRadius: 8, padding: "7px 14px", border: "1px solid " + line,
            background: surface, color: ink, width: 200 }} />,
        mobQuery && pill("Clear mob", false, () => setMobQuery(""), { key: "mobclr" }),
        label13("Group by"),
        pill("Fight type", encGroup === "class", () => setEncGroup("class"), { key: "g-class" }),
        pill("Mob / boss name", encGroup === "mob", () => setEncGroup("mob"), { key: "g-mob" }),
      ])}
    </div>
  );


  // NW Hub exact attack breakdown with power/class icons (host table, OpenUI tokens)
  const iconTable = (title, cols, rows, foot) => (
    <div style={{margin:"16px auto 0",padding:"0 32px"}}>
      <div className="dps-card" style={{border:"1px solid "+line,borderRadius:16,overflow:"hidden",background:surface}}>
        <div style={{padding:"20px 20px 8px",fontWeight:700,fontSize:16,letterSpacing:"-0.015em"}}>{title}</div>
        <div style={{overflowX:"auto"}}><table style={{width:"100%",borderCollapse:"collapse",fontSize:14}}>
          <thead><tr>{cols.map(c=>{const label=typeof c==="string"?c:c.label;const sk=typeof c==="string"?null:c.sort;
            const doSort=sk?()=>setSort(sort.key===sk?{key:sk,dir:-sort.dir}:{key:sk,dir:sk==="name"||sk==="class"?1:-1}):undefined;
            return <th key={label} scope="col" className={sk?"dps-th":""} title={sk?"Sort by "+label:undefined}
              aria-sort={sk&&sort.key===sk?(sort.dir===-1?"descending":"ascending"):undefined}
              tabIndex={sk?0:undefined} role={sk?"button":undefined}
              aria-label={sk?"Sort by "+label:undefined}
              onClick={doSort}
              onKeyDown={sk?e=>{if(e.key==="Enter"||e.key===" "){e.preventDefault();doSort();}}:undefined}
              style={{textAlign:label==="Power"||label==="Player"||label==="Source"?"left":"right",padding:"12px 16px",color:sk&&sort.key===sk?accent:muted,fontWeight:600,fontSize:13,borderBottom:"1px solid "+line,whiteSpace:"nowrap"}}>{label}{sk&&sort.key===sk?(sort.dir===-1?" ↓":" ↑"):""}</th>;})}</tr></thead>
          <tbody>{rows && rows.length ? rows : <tr><td colSpan={cols.length} role="status"
            style={{padding:"24px 16px",textAlign:"center",color:muted,fontSize:13}}>
            Nothing here yet — no rows for this view. Try another tab, focus, or filter.</td></tr>}</tbody>
          {foot && <tfoot><tr>{foot.map((c,i)=><td key={i} style={{textAlign:i===0?"left":"right",padding:"12px 16px",fontWeight:700,borderTop:"2px solid "+line,whiteSpace:"nowrap"}}>{c}</td>)}</tr></tfoot>}
        </table></div>
      </div>
    </div>
  );
  const tdL={padding:"8px 16px",whiteSpace:"nowrap"}, tdR={padding:"8px 16px",textAlign:"right",whiteSpace:"nowrap",fontVariantNumeric:"tabular-nums"};
  const powerCell=(w)=>(
    <span style={{display:"inline-flex",gap:10,alignItems:"center"}}>
      <PowerIcon name={w.name||w.power} category={w.category} pet={w.pet} size={30}/>
      <span><span style={{fontWeight:600}}>{w.pet?"🐾 ":""}{w.name||w.power}</span>
      <span style={{display:"block",fontSize:11,color:muted}}>{catKey(w.category||"Unknown")}</span></span>
    </span>);
  function playerIconBreakdown() {
    const base=detailBase(); if(!base) return null;
    const enc=encounters.find(e=>e.id===playerFocus)||null;
    const p=scopedPlayer(base,enc,petsIncluded);
    const tab=fewer&&EXTRA_TABS.includes(playerTab)?"Overview":playerTab;
    const header=(
      <div style={{margin:"16px auto 0",padding:"0 32px"}}>
        <div className="dps-card" style={{display:"flex",gap:16,alignItems:"center",border:"1px solid "+line,borderRadius:16,padding:"20px",background:surface}}>
          <ClassIcon cls={p.class} size={56}/>
          <div style={{flex:1}}><div style={{fontSize:24,fontWeight:700,letterSpacing:"-0.02em"}}>{p.name}{p.handle?" @"+p.handle:""}</div>
          <div style={{fontSize:14,color:muted,marginTop:2}}>{p.class} · <AnimatedNumber value={p.damage} format={fmtC}/> damage · <AnimatedNumber value={p.combat_dps} format={fmtC}/> Combat DPS · <AnimatedNumber value={p.hits}/> hits · {p.deaths} deaths</div></div>
          <span style={{background:accent,color:accentInk,borderRadius:8,padding:"8px 16px",fontSize:13,fontWeight:600}}>{p.class}</span>
        </div>
      </div>);
    let table=null;
    if(tab==="Damage Out"||tab==="Overview"){
      const rows=[...p.powers].sort((a,b)=>b.damage-a.damage).filter(w=>tab==="Overview"||dmgCat==="All"||catKey(w.category)===dmgCat);
      const shown=tab==="Overview"?rows.slice(0,8):rows;
      table=iconTable((tab==="Overview"?"Top 8 powers — attack breakdown":"Damage Out — "+rows.length+" powers"),
        ["Power","Category","Hits","Damage","%","Avg","Max","Crit","CA","Base"],
        shown.map((w,i)=>(<tr key={i} className="dps-row" title={w.name+" · "+catKey(w.category)+" · base "+fmtN(w.base)} style={{background:i%2?(dark?"rgba(129,140,248,0.06)":"rgba(79,70,229,0.03)"):"transparent"}}>
          <td style={tdL}>{powerCell(w)}</td><td style={tdR}>{catKey(w.category)}</td><td style={tdR}>{fmtN(w.hits)}</td>
          <td style={{...tdR,fontWeight:700}}>{fmtC(w.damage)}</td><td style={tdR}>{fmtShare(w.damage,p.damage)}</td>
          <td style={tdR}>{fmtC(w.avg)}</td><td style={tdR}>{fmtC(w.max)}</td><td style={tdR}>{fmtPct(w.crit_rate)}</td>
          <td style={tdR}>{fmtPct(w.ca_rate)}</td><td style={tdR}>{fmtC(w.base)}</td></tr>)),
        ["Total","",""+fmtN(p.hits),fmtC(p.damage),"100.0%","",""+fmtC(p.max_hit),fmtPct(p.crit_rate),fmtPct(p.ca_rate),""]);
    } else if(tab==="Healing"||tab==="Shielding"){
      const rows=[...(tab==="Healing"?p.healing_powers:p.shielding_powers)].sort((a,b)=>b.amount-a.amount);
      const tot=sum(rows,w=>w.amount);
      table=iconTable(tab+" powers",["Power","Hits","Amount","%","Avg","Max"],
        rows.map((w,i)=>(<tr key={i} className="dps-row"><td style={tdL}>{powerCell(w)}</td><td style={tdR}>{fmtN(w.hits)}</td>
          <td style={{...tdR,fontWeight:700}}>{fmtC(w.amount)}</td><td style={tdR}>{fmtShare(w.amount,tot)}</td>
          <td style={tdR}>{fmtC(div(w.amount,w.hits))}</td><td style={tdR}>{fmtC(w.max)}</td></tr>)),
        ["Total",fmtN(sum(rows,w=>w.hits)),fmtC(tot),"100.0%","",""]);
    } else if(tab==="Damage Taken"){
      const rows=[...p.taken_by_source].sort((a,b)=>b.damage-a.damage);
      table=iconTable("Damage Taken — by source power",["Source","Power","Hits","Damage","%","Max"],
        rows.map((w,i)=>(<tr key={i} className="dps-row"><td style={tdL}>{w.source}</td><td style={tdL}>{powerCell(w)}</td>
          <td style={tdR}>{fmtN(w.hits)}</td><td style={{...tdR,fontWeight:700}}>{fmtC(w.damage)}</td>
          <td style={tdR}>{fmtShare(w.damage,p.incoming)}</td><td style={tdR}>{fmtC(w.max)}</td></tr>)),
        ["Total","",fmtN(sum(rows,w=>w.hits)),fmtC(p.incoming),"100.0%",""]);
    } else if(tab==="Timeline & Powers"){
      const acts=[...p.activations].sort((a,b)=>a.t_rel-b.t_rel).slice(-200).reverse();
      table=iconTable("Timeline activations — latest "+acts.length+" casts (raw hits drilldown)",
        ["Time","Power","Category","Damage","Base","Mult","Flags"],
        acts.map((a,i)=>(<tr key={i} className="dps-row"><td style={tdR}>{fmtClock(a.t_rel)}</td><td style={tdL}>{powerCell(a)}</td>
          <td style={tdR}>{catKey(a.category)}</td><td style={{...tdR,fontWeight:700}}>{fmtC(a.damage)}</td>
          <td style={tdR}>{fmtC(a.base)}</td><td style={tdR}>{a.base?(a.damage/a.base).toFixed(2)+"x":"—"}</td>
          <td style={tdR}>{[a.flank?"🔵 CA":"",a.crit?"🟡 Crit":"",a.deflected?"⚪ Deflected":""].filter(Boolean).join(" ")||"—"}</td></tr>)),null);
    }
    return <div>{header}{table}</div>;
  }
  function partyIconTable() {
    const rows=partyRows();
    return iconTable("Players",
      ["✓",{label:"#",sort:"damage"},{label:"Player",sort:"name"},{label:"Class",sort:"class"},
       {label:"Damage",sort:"damage"},{label:"DPS",sort:"dps"},{label:"Combat DPS",sort:"combat_dps"},
       {label:"Hits",sort:"hits"},{label:"Crit",sort:"crit_rate"},{label:"CA",sort:"ca_rate"},{label:"Duration",sort:"duration_s"},"›"],
      rows.map((r,i)=>{const open=()=>{ if(r.pet){ const pt=data.pets.find(x=>x.owner===r.handle&&"🐾 "+x.name===r.name);
          if(pt)openPet(pt); else if(r.ownerKey)openPlayer(r.ownerKey); } else openPlayer(r.key); };
        return (<tr key={r.key} className="dps-row" onClick={open} tabIndex={0} role="button"
        aria-label={"Open "+r.name+" detail"} onKeyDown={e=>{if(e.key==="Enter"||e.key===" "){e.preventDefault();open();}}}
        style={{cursor:"pointer",background:i%2?(dark?"rgba(165,163,255,0.06)":"rgba(94,92,230,0.03)"):"transparent"}} title={"Click to analyse "+r.name}>
        <td style={tdR}>{!r.pet && <input type="checkbox" checked={compareSel.includes(r.key)}
          onClick={e=>e.stopPropagation()} onChange={()=>toggleIn(compareSel,setCompareSel,r.key)}
          aria-label={"Select "+r.name+" to compare"} title={"Select "+r.name+" to compare"}
          style={{accentColor:accent,width:17,height:17}}/>}</td>
        <td style={tdR}>{i+1}</td>
        <td style={tdL}><span style={{display:"inline-flex",gap:10,alignItems:"center"}}><ClassIcon cls={r.class} size={30}/>
          <span><span style={{fontWeight:600}}>{r.name}</span>{r.handle&&<span style={{display:"block",fontSize:11,color:muted}}>{r.pet?"→ ":"@"}{r.handle}</span>}</span></span></td>
        <td style={tdR}><span style={{border:"1px solid "+line,borderRadius:8,padding:"3px 10px"}}>{r.class}</span></td>
        <td style={{...tdR,fontWeight:700}}>{fmtC(r.damage)}</td>
        <td style={tdR} title="DPS = damage / wall-clock duration (idle included)">{fmtC(r.dps)}</td>
        <td style={tdR} title="Combat DPS = damage / sum of encounter durations active">{fmtC(r.combat_dps)}</td><td style={tdR}>{fmtN(r.hits)}</td>
        <td style={tdR}>{fmtPct(r.crit_rate)}</td><td style={tdR}>{fmtPct(r.ca_rate)}</td><td style={tdR}>{fmtDur(r.duration_s)}</td><td style={{...tdR,color:muted}}>›</td></tr>);}),
      ["","","Total","",fmtC(sum(rows.filter(r=>!r.pet),r=>r.damage)),"","",fmtN(sum(rows.filter(r=>!r.pet),r=>r.hits)),"","","",""]);
  }

  // Timeline drilldown: usage click -> activations -> raw hits (native parity)
  function timelineDrill() {
    const base = detailBase(); if (!base) return null;
    const enc = encounters.find(e => e.id === playerFocus) || null;
    const p = scopedPlayer(base, enc, petsIncluded);
    const chipMatch = a => tlChip === "Activated" ? (!a.dot && catKey(a.category) !== "Proc" && catKey(a.category) !== "Pet")
      : tlChip === "Class" ? ["At-Wills", "Encounters", "Dailies"].includes(catKey(a.category))
      : tlChip === "Procs" ? (catKey(a.category) === "Proc" || a.dot)
      : tlChip === "Pets" ? catKey(a.category) === "Pet" : true;
    const acts = p.activations.filter(chipMatch);
    const usage = new Map();
    acts.forEach(a => { const u = usage.get(a.power) || { power: a.power, cat: catKey(a.category), casts: 0, hits: 0, damage: 0, first: a.t_rel, last: a.t_rel };
      u.casts++; u.hits += a.hits; u.damage += a.damage;
      u.first = Math.min(u.first, a.t_rel); u.last = Math.max(u.last, a.t_rel); usage.set(a.power, u); });
    const usageRows = [...usage.values()].sort((a, b) => b.casts - a.casts);
    const drillHits = drillPower ? A(p.raw_hits).filter(h => h.power === drillPower)
      .sort((a, b) => b.t_rel - a.t_rel) : [];
    const drillActs = drillPower ? acts.filter(a => a.power === drillPower)
      .sort((a, b) => b.t_rel - a.t_rel) : [];
    return (
      <div>
        {iconTable("Usage frequency — click a power for raw hits (" + fmtN(acts.length) + " " + tlChip + " activations)",
          ["Power", "Category", "Casts", "Hits", "Damage", "Avg interval", "Casts/min"],
          usageRows.slice(0, 40).map((u, i) => (
            <tr key={u.power} className="dps-row" tabIndex={0} role="button"
              aria-label={"Raw hits for " + u.power} aria-expanded={drillPower === u.power}
              title={"Raw hits — " + u.power}
              onKeyDown={e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); setDrillPower(drillPower === u.power ? null : u.power); } }}
              onClick={() => setDrillPower(drillPower === u.power ? null : u.power)}
              style={{ cursor: "pointer", background: drillPower === u.power ? "rgba(79,70,229,.12)" : i % 2 ? (dark ? "#121218" : "#fafafa") : "transparent" }}>
              <td style={tdL}>{powerCell({ name: u.power, category: u.cat })}</td>
              <td style={tdR}>{u.cat}</td><td style={tdR}>{fmtN(u.casts)}</td><td style={tdR}>{fmtN(u.hits)}</td>
              <td style={{ ...tdR, fontWeight: 700 }}>{fmtC(u.damage)}</td>
              <td style={tdR}>{u.casts > 1 ? ((u.last - u.first) / (u.casts - 1)).toFixed(1) + "s" : "—"}</td>
              <td style={tdR}>{(u.casts / Math.max(1, p.in_combat_s) * 60).toFixed(1)}</td></tr>)), null)}
        {drillPower && iconTable("Raw hits — " + drillPower + " (" + fmtN(drillHits.length) + " in snapshot" +
            (A(base.raw_hits).length ? ", last " + fmtN(A(base.raw_hits).length) + " hits/player cap" : " — raw hits not in this snapshot, activations below") + ")",
          ["Time", "Target", "Damage", "Base", "Mult", "Flags"],
          (drillHits.length ? drillHits.slice(0, 200) : drillActs.slice(0, 200)).map((h, i) => (
            <tr key={i} className="dps-row"><td style={tdR}>{fmtClock(h.t_rel)}</td>
              <td style={tdL}>{h.target || "— (activation)"}</td>
              <td style={{ ...tdR, fontWeight: 700 }}>{fmtC(h.damage)}</td><td style={tdR}>{fmtC(h.base)}</td>
              <td style={tdR}>{h.base ? (h.damage / h.base).toFixed(2) + "×" : "—"}</td>
              <td style={tdR}>{[h.flank ? "🔵 CA" : "", h.crit ? "🟡 Crit" : "", h.deflected ? "⚪ Deflected" : ""].filter(Boolean).join(" ") || "—"}</td></tr>)), null)}
        {drillPower && bar([pill("Clear drilldown", false, () => setDrillPower(null), { key: "clr-drill" })])}
      </div>
    );
  }

  // Compare Activations: bar per cast with icons (native parity)
  function compareActBars() {
    const sel = comparePlayers(); if (!sel.length) return null;
    let acts = sel.flatMap(pl => pl.activations.map(a => ({ ...a, player: pl.name })))
      .filter(a => compareActCat === "All" || catKey(a.category) === compareActCat ||
        (compareActCat === "DoT" && a.dot))
      .filter(a => compareActPower === "All" || a.power === compareActPower);
    acts = compareActSort === "damage" ? [...acts].sort((a, b) => b.damage - a.damage)
      : [...acts].sort((a, b) => a.t_rel - b.t_rel);
    const shown = acts.slice(0, 120);
    const max = Math.max(1, ...shown.map(a => a.damage));
    return (
      <div style={{ margin: "16px auto 0", padding: "0 32px" }}>
        <div className="dps-card" style={{ border: "1px solid " + line, borderRadius: 16, background: surface, padding: "20px" }}>
          <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
            <span style={{ fontWeight: 700, fontSize: 16 }}>Activations — bar per cast</span>
            <span style={{ fontSize: 12, color: muted }}>{fmtN(acts.length)} casts{acts.length > shown.length ? " · showing " + shown.length : ""}</span>
            <span style={{ flex: 1 }} />
            {pill("By time", compareActSort === "time", () => setCompareActSort("time"), { key: "cas-t" })}
            {pill("By damage", compareActSort === "damage", () => setCompareActSort("damage"), { key: "cas-d" })}
          </div>
          <div style={{ marginTop: 12, display: "grid", gap: 4, maxHeight: 520, overflowY: "auto" }}>
            {shown.map((a, i) => (
              <div key={i} className="dps-row" title={a.power + " · " + a.player + " · " + fmtClock(a.t_rel) +
                  " · " + fmtN(a.damage) + (a.base ? " / base " + fmtN(a.base) : "")}
                style={{ display: "flex", gap: 10, alignItems: "center", fontSize: 13, padding: "3px 6px", borderRadius: 8 }}>
                <span style={{ width: 52, color: muted, fontVariantNumeric: "tabular-nums" }}>{fmtClock(a.t_rel)}</span>
                <PowerIcon name={a.power} category={a.category} size={24} />
                <span style={{ width: 210, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis", fontWeight: 600 }}>{a.power}</span>
                <span style={{ width: 130, color: muted, whiteSpace: "nowrap", overflow: "hidden", textOverflow: "ellipsis" }}>{a.player}</span>
                <span style={{ flex: 1, height: 14, background: dark ? "rgba(255,255,255,.06)" : "rgba(13,13,13,.05)", borderRadius: 8 }}>
                  <span style={{ display: "block", height: "100%", transition: "width .32s ease", width: Math.max(1, 100 * a.damage / max) + "%",
                    background: CAT_COLOR[catKey(a.category)] || accent, borderRadius: 8 }} />
                </span>
                <span style={{ width: 70, textAlign: "right", fontWeight: 700, fontVariantNumeric: "tabular-nums" }}>{fmtC(a.damage)}</span>
                <span style={{ width: 76, fontSize: 11 }}>{[a.flank ? "🔵" : "", a.crit ? "🟡" : "", a.deflected ? "⚪" : ""].join(" ")}</span>
              </div>))}
            {!shown.length && <div style={{ color: muted, fontSize: 13 }}>No casts match this category / power.</div>}
          </div>
        </div>
      </div>
    );
  }

  // Pet detail (split-pets rows clickable, native parity)
  function petDetail() {
    const pt = data.pets.find(x => x.owner + "|" + x.name === petKey);
    if (!pt) return emptyState("🐾", "Pet not in this snapshot", "This companion has no per-pet rows (older companion or pets folded into owner). Turn on Split Pets in Players if pet rows exist.", pill("← Players", false, () => setView("party"), { key: "pet-empty-back" }));
    const rows = [...A(pt.powers)].sort((a, b) => b.damage - a.damage);
    return (
      <div>
        <div style={{ margin: "0 auto", padding: "0 32px" }}>
          {bar([pill("← Players", false, () => setView("party"), { key: "pet-back" }),
            label13("🐾 " + pt.name + " → owner " + pt.owner)])}
        </div>
        {iconTable("🐾 " + pt.name + " — companion of " + pt.owner + " · " + fmtC(pt.damage) + " damage · " +
            fmtC(div(pt.damage, pt.duration_s)) + " DPS · " + fmtN(pt.hits) + " hits · Crit " + fmtPct(pt.crit_rate) + " · CA " + fmtPct(pt.ca_rate),
          ["Power", "Category", "Hits", "Damage", "%", "Avg", "Max", "Crit", "CA"],
          rows.map((w, i) => (<tr key={i} className="dps-row"><td style={tdL}>{powerCell(w)}</td>
            <td style={tdR}>{catKey(w.category)}</td><td style={tdR}>{fmtN(w.hits)}</td>
            <td style={{ ...tdR, fontWeight: 700 }}>{fmtC(w.damage)}</td>
            <td style={tdR}>{fmtShare(w.damage, pt.damage)}</td><td style={tdR}>{fmtC(w.avg)}</td>
            <td style={tdR}>{fmtC(w.max)}</td><td style={tdR}>{fmtPct(w.crit_rate)}</td>
            <td style={tdR}>{fmtPct(w.ca_rate)}</td></tr>)),
          ["Total", "", fmtN(pt.hits), fmtC(pt.damage), "100.0%", "", fmtC(pt.max_hit), fmtPct(pt.crit_rate), fmtPct(pt.ca_rate)])}
        {!rows.length && note("Per-power pet breakdown not in this snapshot (older companion).")}
      </div>
    );
  }

  // Encounters grouped host list: mob grouping/search/expand (native parity)
  function encountersGrouped() {
    const q = mobQuery.trim().toLowerCase();
    const visible = encounters.filter(e =>
      (encClass === "All" || s(e.class).toLowerCase() === encClass.toLowerCase()) &&
      (!q || e.name.toLowerCase().includes(q) ||
        A(e.targets).some(t => t.name.toLowerCase().includes(q))));
    const groups = new Map();
    visible.forEach(e => {
      const k = encGroup === "mob" ? (e.name || "—") :
        isBoss(e) ? "🔥 Boss fights" : s(e.class).toLowerCase() === "medium" ? "Medium fights" : "Trash / mob packs";
      groups.set(k, [...(groups.get(k) || []), e]);
    });
    const encClick = (e, ev) => { // plain: open filtered Players; ctrl/shift: multi-select
      if (ev.ctrlKey || ev.metaKey) { ev.preventDefault(); toggleIn(encChecked, setEncChecked, e.id); return; }
      if (ev.shiftKey) {
        ev.preventDefault();
        if (!encChecked.length) { setEncChecked([e.id]); return; }
        const ids = encounters.map(x => x.id).sort((a, b) => a - b);
        const a = ids.indexOf(encChecked[encChecked.length - 1]), b = ids.indexOf(e.id);
        const range = ids.slice(Math.min(a, b), Math.max(a, b) + 1);
        setEncChecked([...new Set([...encChecked, ...range])]); return;
      }
      openEncounter(e.id);
    };
    const ordered = [...groups.entries()].sort((a, b) =>
      encGroup === "mob" ? sum(b[1], e => e.damage) - sum(a[1], e => e.damage)
      : ["🔥 Boss fights", "Medium fights", "Trash / mob packs"].indexOf(a[0]) -
        ["🔥 Boss fights", "Medium fights", "Trash / mob packs"].indexOf(b[0]));
    return (
      <div style={{ margin: "16px auto 0", padding: "0 32px" }}>
        {encFilter.length > 0 && bar([
          <span key="b" style={{ fontSize: 13, fontWeight: 600, color: dark ? "#fdba74" : "#c2410c" }}>
            🔶 Filtered to {encFilter.map(id => { const e = encounters.find(x => x.id === id); return e ? encLabel(e) : "#" + id; }).join(", ")}
          </span>,
          pill("Clear filter", false, clearEncFilter, { key: "enc-clearf" }),
        ])}
        {!visible.length && emptyState("🔥", encounters.length ? "No fights match this filter" : "No encounters yet",
          encounters.length ? "Try Fight type = All, or clear the mob search." : "Fights appear here once combat starts (Live) or a log with combat is uploaded (Past Log).",
          encounters.length ? pill("Clear filters", false, () => { setEncClass("All"); setMobQuery(""); }, { key: "enc-clearall" }) : null)}
        {ordered.map(([gname, list]) => (
          <div key={gname} className="dps-card" style={{ border: "1px solid " + line, borderRadius: 16,
            background: surface, padding: "16px 20px", marginBottom: 16 }}>
            <div style={{ display: "flex", gap: 10, alignItems: "baseline" }}>
              <span style={{ fontWeight: 700, fontSize: 16 }}>{gname}</span>
              <span style={{ fontSize: 12, color: muted }}>{list.length} fight(s) · {fmtC(sum(list, e => e.damage))} damage</span>
            </div>
            <div style={{ marginTop: 10, display: "grid", gap: 6 }}>
              {[...list].sort((a, b) => encSort === "damage" ? b.damage - a.damage
                  : encSort === "duration" ? b.duration_s - a.duration_s
                  : encSort === "dps" ? (b.dps || div(b.damage, b.duration_s)) - (a.dps || div(a.damage, a.duration_s))
                  : b.id - a.id).map(e => (
                <div key={e.id}>
                  <div className="dps-row" onClick={ev => {
                      if (ev.target.closest("button, input")) return; // checkbox/Mobs/Filter keep own action
                      encClick(e, ev); }}
                    style={{ display: "flex", gap: 10, alignItems: "center", cursor: "pointer",
                    padding: "8px 10px", borderRadius: 10, border: "1px solid " + line,
                    background: encFilter.includes(e.id) ? "rgba(232,89,12,.08)" : "transparent" }}>
                    <input type="checkbox" checked={encChecked.includes(e.id)}
                      onChange={() => toggleIn(encChecked, setEncChecked, e.id)}
                      aria-label={"Select " + encLabel(e) + " for multi-filter"}
                      title={"Select " + encLabel(e) + " for multi-filter"}
                      style={{ accentColor: accent, width: 18, height: 18 }} />
                    <button className="dps-pill"
                      aria-label={encLabel(e) + " — open Players filtered to this encounter"}
                      onClick={ev => encClick(e, ev)}
                      title="Click: open Players filtered to this encounter · Ctrl/Cmd-click: toggle multi-select · Shift-click: range select · Mobs: expand breakdown"
                      style={{ flex: 1, textAlign: "left", background: "none", border: "none", cursor: "pointer",
                        color: ink, fontFamily: "Inter, sans-serif", fontSize: 14 }}>
                      <b>{encLabel(e)}</b>
                      {n(e.extra) ? <span style={{ color: muted }}> +{n(e.extra)} mob types</span> : null}
                      {outcomeLabel(e) ? <span> · {outcomeLabel(e)}</span> : null}
                      <span style={{ color: muted }}> · {fmtDur(e.duration_s)} · {fmtC(e.damage)} · {fmtC(e.dps || div(e.damage, e.duration_s))} DPS · {sum(e.players, x => x.deaths)} deaths</span>
                    </button>
                    {pill(expandedEnc === e.id ? "Mobs ▾" : "Mobs ▸", expandedEnc === e.id,
                      () => setExpandedEnc(expandedEnc === e.id ? null : e.id),
                      { key: "encmobs-" + e.id, expanded: expandedEnc === e.id,
                        title: "Expand mob breakdown for " + encLabel(e) })}
                    {pill(encFilter.length === 1 && encFilter[0] === e.id ? "Filtering ✓" : "Filter",
                      encFilter.length === 1 && encFilter[0] === e.id,
                      () => openEncounter(e.id),
                      { key: "encf-" + e.id, title: "Filter whole parser to this encounter and open Players" })}
                  </div>
                  {expandedEnc === e.id && (
                    <div style={{ padding: "10px 14px 4px 44px", fontSize: 13 }}>
                      <div style={{ fontWeight: 600, marginBottom: 6 }}>Mob breakdown — damage taken by enemy type</div>
                      {A(e.targets).length ? [...e.targets].sort((a, b) => b.damage - a.damage).map(t => (
                        <div key={t.name + t.internal} style={{ display: "flex", gap: 10, padding: "3px 0" }}>
                          <span style={{ flex: 1 }}>{t.boss ? "🔥 " : ""}{t.name}</span>
                          <span style={{ color: muted }}>{fmtN(t.hits)} hits</span>
                          <b style={{ width: 80, textAlign: "right" }}>{fmtC(t.damage)}</b>
                          <span style={{ width: 60, textAlign: "right", color: muted }}>{fmtShare(t.damage, e.damage)}</span>
                        </div>)) : <div style={{ color: muted }}>No mob types recorded for this fight (older snapshot).</div>}
                      <div style={{ marginTop: 8, color: muted }}>
                        Top players: {[...e.players].sort((a, b) => b.damage - a.damage).slice(0, 5)
                          .map(x => x.name + " " + fmtC(x.damage)).join(" · ") || "—"}
                      </div>
                    </div>
                  )}
                </div>
              ))}
            </div>
          </div>
        ))}
      </div>
    );
  }

  function compareIconTables() {
    const sel = comparePlayers();
    if (!sel.length) return null;
    return <div>{sel.map(p => {
      const rows = [...p.powers].sort((a,b)=>b.damage-a.damage).slice(0,8);
      return <div key={pkey(p)}>
        <div style={{margin:"20px auto 0",padding:"0 32px",display:"flex",gap:12,alignItems:"center"}}>
          <ClassIcon cls={p.class} size={36}/>
          <div><button className="dps-pill" title={"Open " + p.name} aria-label={"Open " + p.name}
            onClick={() => openPlayer(pkey(p))}
            style={{fontSize:18,fontWeight:700,background:"none",border:"none",cursor:"pointer",color:ink,
              fontFamily:"Inter, sans-serif",padding:0,textAlign:"left"}}>{p.name}{p.handle?" @"+p.handle:""}</button>
          <div style={{fontSize:13,color:muted}}>{p.class} · <AnimatedNumber value={p.damage} format={fmtC}/> damage · <AnimatedNumber value={p.combat_dps} format={fmtC}/> Combat DPS</div></div>
        </div>
        {iconTable(p.name+" — top 8 powers", ["Power","Category","Hits","Damage","%","Avg","Max","Crit","CA"],
          rows.map((w,i)=>(<tr key={i} className="dps-row"><td style={tdL}>{powerCell(w)}</td><td style={tdR}>{catKey(w.category)}</td>
            <td style={tdR}>{fmtN(w.hits)}</td><td style={{...tdR,fontWeight:700}}>{fmtC(w.damage)}</td>
            <td style={tdR}>{fmtShare(w.damage,p.damage)}</td><td style={tdR}>{fmtC(w.avg)}</td>
            <td style={tdR}>{fmtC(w.max)}</td><td style={tdR}>{fmtPct(w.crit_rate)}</td><td style={tdR}>{fmtPct(w.ca_rate)}</td></tr>)), null)}
      </div>;
    })}</div>;
  }
  const activeTab = fewer && !moreTabs && tab === "diagnostics" ? "dashboard" : tab; // Home always reachable
  // Left-nav accordion (NW Hub alternative to top tabs, native parity)
  const navItem = (label, active, onClick, key, child, shortcut) => {
    const m = s(label).match(/^(\S{1,2})\s{2}(.*)$/);
    return (
    <button key={key || label} onClick={onClick}
      className={"dps-navitem" + (active ? " dps-navitem-on" : "")}
      title={s(label).replace(/\s+/g, " ") + (shortcut ? " (Ctrl+" + shortcut + ")" : "")}
      aria-label={s(label).replace(/\s+/g, " ")} aria-current={active ? "page" : undefined}
      style={child ? { paddingLeft: 37, fontSize: 13 } : undefined}>
      {m && !child
        ? <><span aria-hidden="true" className="dps-navicon">{m[1]}</span>{!rail && <span style={{ flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{m[2]}</span>}</>
        : !rail && <span style={{ flex: 1, minWidth: 0 }}>{label}</span>}
      {shortcut && !rail && <span className="dps-kbd" aria-hidden="true">Ctrl+{shortcut}</span>}
    </button>); };
  const navGroup = (title, items) => {
    const open = rail || navOpen[title] !== false && (navOpen[title] || title === "Combat");
    return (
    <div key={title} style={{ marginBottom: 18 }}>
      {!rail && <button className="dps-navgroup" aria-expanded={!!open}
        title={(open ? "Collapse " : "Expand ") + title} aria-label={(open ? "Collapse " : "Expand ") + title}
        onClick={() => setNavOpen(o => ({ ...o, [title]: !open }))}>
        <span>{title}</span><span aria-hidden="true" style={{ transition: "transform .24s ease",
          transform: open ? "rotate(90deg)" : "none", display: "inline-block" }}>›</span>
      </button>}
      {open && <div style={{ display: "grid", gap: 1 }}>{items}</div>}
    </div>); };
  const goHome = () => { setTab("dashboard"); setView("party"); };
  const crumbs = () => {
    const base = view === "player" ? detailBase() : null;
    const pt = view === "pet" ? data.pets.find(x => x.owner + "|" + x.name === petKey) : null;
    const trail = [["🏠 Home", goHome]];
    if (activeTab === "players") {
      trail.push(["Players", () => { setTab("players"); setView("party"); }]);
      if (view === "player" && base) trail.push([base.name, () => openPlayer(pkey(base))], [playerTab, null]);
      if (view === "pet" && pt) trail.push(["🐾 " + pt.name, null]);
      if (view === "compare") trail.push(["Compare", null]);
      if (view === "rotation") trail.push(["Rotation", null]);
    } else if (activeTab === "encounters") trail.push(["Encounters", null]);
    else if (activeTab === "diagnostics") trail.push(["Diagnostics · Advanced", null]);
    else trail.push(["Overview", null]);
    return (
      <nav aria-label="Breadcrumb" style={{ display: "flex", gap: 2, alignItems: "center", flexWrap: "wrap", marginTop: 10 }}>
        <span style={{ fontSize: 12, fontWeight: 700, color: sessionMode === "live" ? (dark ? "#34d399" : "#047857") : muted, marginRight: 6 }}>
          {sessionMode === "live" ? "🔴 Live" : "🕘 Past Log"}</span>
        {trail.map(([label, go], i) => (
          <span key={i} style={{ display: "inline-flex", alignItems: "center", gap: 2 }}>
            {i > 0 && <span style={{ color: muted, fontSize: 12 }}>›</span>}
            {go && i < trail.length - 1
              ? <button className="dps-crumb" title={"Go to " + label} aria-label={"Go to " + label} onClick={go} style={{ color: muted }}>{label}</button>
              : <span style={{ fontSize: 13, fontWeight: i === trail.length - 1 ? 700 : 500,
                  color: i === trail.length - 1 ? ink : muted, padding: "2px 4px" }}>{label}</span>}
          </span>))}
      </nav>
    );
  };
  const TOUR = [
    ["🏠 Home · Overview", "Start here. Party damage, combat time, top Combat DPS, leaderboard, party DPS graph and recent fights — the whole run at a glance.", () => goHome()],
    ["🔴 Live vs 🕘 Past Log", "Live streams from the companion while you play. Past Log is a finished .log you upload — parsed in your browser, never sent anywhere. Switching keeps both.", () => goHome()],
    ["👥 Players — click to drill in", "Every player ranked. Click a row for their full attack breakdown, timeline, healing, damage taken and deaths. Tick 2+ players to compare them.", () => { setTab("players"); setView("party"); }],
    ["🔥 Encounters", "Every fight segmented — boss pulls, 1m/5m/15m windows or the whole session. Check fights to filter the whole parser to just those pulls.", () => setTab("encounters")],
    ["⚖️ Compare & 🔁 Rotation", "Compare players side by side (timeline, categories, every cast). Rotation shows each player's casts as icon lanes — drag to pan, scroll to zoom, green bands are approx debuff windows.", () => { setTab("players"); setView("compare"); }],
    ["🛠 Diagnostics · Advanced", "Parse health, dropped lines, unknown powers and exports (JSON / CSV / improvement bundle). You rarely need it — it is here when numbers look wrong.", () => { setMoreTabs(true); setTab("diagnostics"); }],
  ];
  const closeTour = () => { setTourStep(null); lsSet("tourSeen", true); };
  const tourOverlay = () => tourStep === null ? null : (
    <div role="dialog" aria-modal="true" aria-label="Guided tour" style={{ position: "fixed", inset: 0, zIndex: 90,
      background: "rgba(10,10,16,.45)", display: "flex", alignItems: "flex-end", justifyContent: "center", padding: 20 }}
      onClick={closeTour}>
      <div className="dps-help-pop" onClick={e => e.stopPropagation()}
        style={{ width: 520, maxWidth: "94vw", background: surface, color: ink, border: "1px solid " + line,
          borderRadius: 16, padding: "24px", boxShadow: "0 16px 40px -16px rgba(0,0,0,.30)" }}>
        <div style={{ fontSize: 12, fontWeight: 700, letterSpacing: "0.08em", textTransform: "uppercase", color: accent }}>
          Guided tour · {tourStep + 1} / {TOUR.length}</div>
        <div style={{ fontSize: 20, fontWeight: 700, marginTop: 6 }}>{TOUR[tourStep][0]}</div>
        <div style={{ fontSize: 14, color: muted, lineHeight: 1.65, marginTop: 8 }}>{TOUR[tourStep][1]}</div>
        <div style={{ display: "flex", gap: 6, marginTop: 16 }}>
          {TOUR.map((_, i) => <span key={i} style={{ height: 5, flex: 1, borderRadius: 8,
            background: i <= tourStep ? accent : (dark ? "#2a2a33" : "#e6e6ee") }} />)}
        </div>
        <div style={{ display: "flex", gap: 8, marginTop: 18, flexWrap: "wrap" }}>
          {pill("Skip tour", false, closeTour, { key: "tour-skip" })}
          <span style={{ flex: 1 }} />
          {tourStep > 0 && pill("← Back", false, () => { const s = tourStep - 1; setTourStep(s); if (snap) TOUR[s][2](); }, { key: "tour-back" })}
          {tourStep < TOUR.length - 1
            ? blackBtn("Next →", () => { const s = tourStep + 1; setTourStep(s); if (snap) TOUR[s][2](); }, { key: "tour-next" })
            : blackBtn("Done — show my dashboard", () => { closeTour(); goHome(); }, { key: "tour-done" })}
        </div>
      </div>
    </div>
  );
  const leftNavEl = () => (
    <aside aria-label="Sections" className="dps-sidebar" style={{ width: rail ? 60 : 236, flex: "0 0 " + (rail ? 60 : 236) + "px",
      borderRight: "1px solid " + line, padding: rail ? "16px 8px" : "16px 10px",
      position: "sticky", top: 61, height: "calc(100vh - 61px)", overflowY: "auto",
      background: dark ? "rgba(17,26,46,.72)" : "rgba(246,246,248,.82)",
      backdropFilter: "saturate(180%) blur(20px)", WebkitBackdropFilter: "saturate(180%) blur(20px)",
      transition: "width .28s cubic-bezier(.22,1,.36,1), flex-basis .28s cubic-bezier(.22,1,.36,1)" }}>
      {navGroup("Overview", [
        navItem("⌂  Home", activeTab === "dashboard", goHome, "nav-home", false, 1),
      ])}
      {navGroup("Combat", [
        navItem("◉  Players (" + players.length + ")", activeTab === "players" && view === "party",
          () => { setTab("players"); setView("party"); }, "nav-players", false, 2),
        navItem("⚔  Encounters (" + encounters.length + ")", activeTab === "encounters",
          () => setTab("encounters"), "nav-enc", false, 3),
        navItem("⇄  Compare", activeTab === "players" && view === "compare",
          () => { setTab("players"); setView("compare"); }, "nav-compare", false, 4),
        navItem("↻  Party Rotation", activeTab === "players" && view === "rotation",
          () => { setTab("players"); setView("rotation"); }, "nav-rot", false, 5),
        ...(encFilter.length ? [navItem("✕  Clear fight filter (" + encFilter.length + ")", false,
          clearEncFilter, "nav-clearf")] : []),
      ])}
      {navGroup("Advanced", [
        navItem("◎  Diagnostics", activeTab === "diagnostics",
          () => { setMoreTabs(true); setTab("diagnostics"); }, "nav-diag", false, 6),
        navItem("⇩  Exports — JSON", false, exportJson, "nav-xj"),
        navItem("⇩  Improvement bundle", false, exportBundle, "nav-xb"),
        ...(isTauri ? [navItem("⇩  Export diagnostics (share)", false, exportDiagnostics, "nav-diagx")] : []),
        navItem("?  Guided tour", false, () => setTourStep(0), "nav-tour"),
      ])}
      {!rail && snap && <div style={{ marginTop: 6, padding: "8px 10px", fontSize: 12, color: muted, lineHeight: 1.6, wordBreak: "break-all" }}>
        {players.length} players · {encounters.length} fights
        {shownName ? <><br />{shownName}</> : null}
      </div>}
    </aside>
  );

  const segBtn = active => ({ padding: "8px 18px", fontSize: 14, fontWeight: 700,
    letterSpacing: "0.04em", fontFamily: "Inter, sans-serif", cursor: "pointer", border: "none",
    background: active ? accent : "transparent", color: active ? accentInk : muted,
    transition: "background .24s ease, color .24s ease", whiteSpace: "nowrap" });
  const actionBtn = { padding: "7px 14px", fontSize: 14, fontWeight: 600,
    fontFamily: "Inter, sans-serif", cursor: "pointer", borderRadius: 10,
    border: "1px solid " + line, background: surface, color: ink, whiteSpace: "nowrap" };
  const settingRow = (label, checked, onChange) => (
    <label key={label} style={{ display: "flex", justifyContent: "space-between", alignItems: "center",
      padding: "7px 0", cursor: "pointer" }}>{label}
      <input type="checkbox" checked={checked} onChange={onChange} aria-label={label} title={label} style={{ width: 18, height: 18, accentColor: accent }} /></label>);

  return (
    <div className={"dps-root" + (dark ? " dps-dark" : "")} style={{ background: paper, color: ink, minHeight: "100vh",
      fontSize: 14, lineHeight: 1.55, zoom: textSize === "A" ? 1 : textSize === "A+" ? 1.12 : 1.25 }}
      onDragOver={e => { e.preventDefault(); setDrag(true); }}
      onDragLeave={() => setDrag(false)}
      onDrop={e => { e.preventDefault(); setDrag(false); onFile(e.dataTransfer.files[0]); }}>
      <a className="dps-skip" href="#dps-main">Skip to dashboard</a>
      <input ref={fileRef} type="file" accept=".log,.txt" style={{ display: "none" }}
        aria-label="Choose combat log file" title="Choose combat log file"
        onChange={e => onFile(e.target.files[0])} />
      {/* ===== Top bar: source (Live | Past Log), Open Past Log, Settings ===== */}
      <header className="dps-topbar" style={{ display: "flex", alignItems: "center", gap: 14, padding: "10px 24px",
        background: dark ? "rgba(11,18,32,.72)" : "rgba(251,251,253,.72)",
        backdropFilter: "saturate(180%) blur(20px)", WebkitBackdropFilter: "saturate(180%) blur(20px)",
        borderBottom: "1px solid " + line, position: "sticky", top: 0, zIndex: 40, flexWrap: "wrap" }}>
        <button className="dps-pill" style={actionBtn} aria-label={rail ? "Expand sidebar" : "Collapse sidebar"}
          aria-expanded={!rail} title={rail ? "Expand sidebar" : "Collapse sidebar to icons"}
          onClick={() => setRail(!rail)}>☰</button>
        <div style={{ display: "flex", alignItems: "center", gap: 12, minWidth: 200 }}>
          <div style={{ width: 38, height: 38, borderRadius: 10, background: accent, color: accentInk,
            display: "grid", placeItems: "center", fontWeight: 800, fontSize: 19 }}>∿</div>
          <div>
            <div style={{ fontWeight: 800, fontSize: 18, lineHeight: 1.1, letterSpacing: "-0.02em" }}>DPSPULSE</div>
            <div style={{ fontSize: 12, color: muted }}>Live combat, exact numbers{liveUrl ? <> · <span className="dps-live-dot" /> LIVE</> : ""}</div>
          </div>
        </div>
        <div role="tablist" aria-label="Source" style={{ display: "flex", border: "1px solid " + line,
          borderRadius: 10, overflow: "hidden", background: subtle }}>
          <button role="tab" aria-selected={sessionMode === "live"} style={{ ...segBtn(sessionMode === "live"),
              opacity: !liveSnap && !liveUrl ? 0.55 : 1 }}
            disabled={!liveSnap && !liveUrl}
            title={liveUrl ? "Companion live stream" : "Live needs the companion (dpspulse.vercel.app/?live=…)"}
            onClick={() => setSessionMode("live")}>● LIVE{liveSnap ? " (" + A(O(liveSnap.detail).encounters).length + ")" : ""}</button>
          <button role="tab" aria-selected={sessionMode === "history"} style={segBtn(sessionMode === "history")}
            title="Uploaded finished log — preserved while Live streams"
            onClick={() => setSessionMode("history")}>🕘 PAST LOG{historySnap ? " (" + A(O(historySnap.detail).encounters).length + ")" : ""}</button>
        </div>
        {(isTauri || liveUrl) && (
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <button className="dps-pill" onClick={startNewSession}
              title="Start a new live session from now — graph and numbers start fresh, old session stays in the list, nothing is deleted"
              aria-label="Start new session"
              style={{ ...actionBtn, color: accent, borderColor: dark ? "rgba(165,163,255,.4)" : "rgba(94,92,230,.35)", fontWeight: 700 }}>
              ＋ New session</button>
            {liveSessions.length > 0 && (
              <div style={{ position: "relative" }}>
                <button className="dps-pill" style={actionBtn} aria-haspopup="menu" aria-expanded={sessionsOpen}
                  title="Live sessions — switch between them, nothing is deleted"
                  aria-label="Live sessions list"
                  onClick={() => setSessionsOpen(!sessionsOpen)}>
                  {(liveSessions[sessionView] && liveSessions[sessionView].label) || "Session 1"}
                  {viewingOldSession ? " · viewing" : " · recording"} ▾</button>
                {sessionsOpen && (
                  <div role="menu" aria-label="Live sessions" className="dps-help-pop"
                    style={{ position: "absolute", left: 0, top: "calc(100% + 8px)", width: 320,
                      maxWidth: "86vw", background: surface, color: ink, border: "1px solid " + line,
                      borderRadius: 14, padding: 8, zIndex: 55,
                      boxShadow: "0 12px 32px -12px rgba(0,0,0,.22)" }}>
                    <div style={{ fontSize: 12, fontWeight: 700, letterSpacing: "0.06em",
                      textTransform: "uppercase", color: muted, padding: "6px 10px 8px" }}>
                      Live sessions</div>
                    {[...liveSessions].reverse().map(sess => (
                      <button key={sess.index} role="menuitem" className="dps-session-row"
                        title={"View " + sess.label} aria-label={"View " + sess.label}
                        aria-current={sess.index === sessionView ? "true" : undefined}
                        onClick={() => viewSession(sess.index)}>
                        <span aria-hidden="true" style={{ width: 8, height: 8, borderRadius: "50%",
                          flex: "0 0 8px", background: sess.recording ? "#30d158" : (dark ? "#475569" : "#c7c7cc") }} />
                        <span style={{ flex: 1, minWidth: 0 }}>
                          <span style={{ display: "block", fontSize: 14,
                            fontWeight: sess.index === sessionView ? 700 : 600 }}>
                            {sess.label}
                            {sess.recording ? " · recording" : ""}
                            {sess.index === sessionView && !sess.recording ? " · viewing" : ""}
                          </span>
                          <span style={{ display: "block", fontSize: 12, color: muted, marginTop: 1 }}>
                            {sess.started_unix ? new Date(sess.started_unix * 1000).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }) + " · " : ""}
                            {fmtN(sess.encounters)} fights · {fmtN(sess.players)} players · {fmtC(sess.damage)} damage
                          </span>
                        </span>
                        {sess.index === sessionView && <span aria-hidden="true" style={{ color: accent, fontWeight: 700 }}>✓</span>}
                      </button>))}
                    <div style={{ fontSize: 12, color: muted, lineHeight: 1.55,
                      borderTop: "1px solid " + line, marginTop: 6, padding: "9px 10px 4px" }}>
                      Old sessions stay here — nothing is deleted. Recording always
                      continues in the newest session, even while you view an old one.
                    </div>
                  </div>)}
              </div>)}
          </div>)}
        <div title={status + (shownName ? " · " + shownName : "") + (snap ? " · " + fmtN(lines) + " lines · " + fmtN(data.parse_health.parsed) + " parsed, " + fmtN(data.parse_health.dropped) + " dropped" : "")}
          style={{ display: "flex", alignItems: "center", gap: 7, fontSize: 13, fontWeight: 600, color: muted }}>
          <span className="dps-live-dot" style={{ background: sessionMode === "live" ? "#30d158" : "#98989f", animation: sessionMode === "live" ? undefined : "none" }} />
          {sessionMode === "live" ? (viewingOldSession ? "Viewing old session" : "Live") : "Past Log"}
          {snap && <span style={{ fontWeight: 500 }}>{players.length} players · {encounters.length} fights</span>}
        </div>
        {helpBtn("live-vs-past", "Live or Past Log?",
          "🔴 Live streams from the DPSPULSE companion while you play — numbers update as you fight. 🕘 Past Log is a finished combat .log you upload; it is parsed in your browser and never leaves this device. You can keep both and switch freely.")}
        <div style={{ flex: 1 }} />
        <button className="dps-pill" onClick={openPastLog}
          title={isTauri ? "Open a Past Log natively — watched, new lines update it live" : "Open a finished combat .log file (parsed locally, never uploaded)"}
          aria-label="Open Past Log file"
          style={{ ...actionBtn, border: "1.5px solid " + amber, fontWeight: 700 }}>📂 Open Past Log…</button>
        <button className="dps-pill" style={actionBtn} title="Help — guided tour" aria-label="Help — guided tour"
          onClick={() => setTourStep(0)}>? Help</button>
        <div style={{ position: "relative" }}>
          <button className="dps-pill" style={actionBtn} aria-haspopup="menu" aria-expanded={settingsOpen}
            title="Settings — theme, text size, navigation" aria-label="Settings"
            onClick={() => setSettingsOpen(!settingsOpen)}>⚙ Settings ▾</button>
          {settingsOpen && (
            <div role="menu" className="dps-help-pop" style={{ position: "absolute", right: 0,
              top: "calc(100% + 8px)", width: isTauri ? 330 : 290, maxHeight: "calc(100vh - 90px)",
              overflowY: "auto", background: surface, color: ink,
              border: "1px solid " + line, borderRadius: 12, padding: 16, zIndex: 50,
              boxShadow: "0 12px 32px -12px rgba(0,0,0,.20)", fontSize: 14 }}>
              <div style={{ fontWeight: 700, marginBottom: 8 }}>Settings</div>
              {settingRow("Dark theme", dark, e => setMode(e.target.checked ? "dark" : "light"))}
              {settingRow("Fewer sections", fewer, e => { setFewer(e.target.checked); setMoreTabs(false); })}
              {settingRow("Left navigation", leftNav, e => setLeftNav(e.target.checked))}
              {settingRow("Split pets", splitPets, e => setSplitPets(e.target.checked))}
              <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: "7px 0" }}>
                Text size
                <span style={{ display: "flex", border: "1px solid " + line, borderRadius: 8, overflow: "hidden" }}>
                  {["A", "A+", "A++"].map(t => (
                    <button key={t} onClick={() => setTextSize(t)} aria-pressed={textSize === t}
                      title={"Text size " + t} aria-label={"Text size " + t}
                      style={{ padding: "4px 12px",
                      border: "none", cursor: "pointer", fontFamily: "Inter, sans-serif",
                      fontWeight: 600, fontSize: 13,
                      background: textSize === t ? accent : "transparent",
                      color: textSize === t ? accentInk : muted }}>{t}</button>))}
                </span>
              </div>
              {isTauri && (
                <div style={{ borderTop: "1px solid " + line, marginTop: 10, paddingTop: 10 }}>
                  <div style={{ fontWeight: 700, marginBottom: 4 }}>Native app</div>
                  <div style={{ fontSize: 12, color: muted, lineHeight: 1.55, marginBottom: 8,
                    wordBreak: "break-all" }}>
                    {tauriInfo.logFolder
                      ? "Auto-found: " + tauriInfo.logFolder + " (scanned each launch, never remembered)"
                      : "Scanning common Neverwinter locations… if nothing is found, pick the folder manually (this session only)."}
                    <br />Status: {status}{pastStatus ? " · " + pastStatus : ""}{tauriInfo.scanStatus ? <><br />{tauriInfo.scanStatus}</> : null}
                  </div>
                  <button className="dps-pill" style={{ ...actionBtn, width: "100%" }}
                    title="Rescan this PC for the Neverwinter log folder"
                    aria-label="Rescan for log folder" onClick={rescanLogFolder}>
                    🔍 Rescan for log folder</button>
                  <button className="dps-pill" style={{ ...actionBtn, width: "100%", marginTop: 8 }}
                    title="Manually choose the GameClient log folder (this session only, not remembered)"
                    aria-label="Choose log folder manually" onClick={chooseLogFolder}>
                    📁 Choose manually…</button>
                  <button className="dps-pill" style={{ ...actionBtn, width: "100%", marginTop: 8 }}
                    title={tauriInfo.pastPaused
                      ? "Resume Past Log live updates — lines written while paused are caught up, nothing lost"
                      : "Pause Past Log live updates — Live keeps recording; Resume catches up every line"}
                    aria-label={tauriInfo.pastPaused ? "Resume Past Log updates" : "Pause Past Log updates"}
                    aria-pressed={tauriInfo.pastPaused} onClick={togglePastPaused}>
                    {tauriInfo.pastPaused ? "▶ Resume Past updates" : "⏸ Pause Past updates"}</button>
                  {settingRow("Overlay (always-on-top mini window)", tauriInfo.overlay,
                    e => setOverlay(e.target.checked))}
                  <label style={{ display: "block", padding: "7px 0" }}>
                    <span style={{ display: "block", marginBottom: 6 }}>Startup mode — old log + live</span>
                    <select value={tauriInfo.startupMode} aria-label="Startup mode"
                      title="Startup mode — how the existing log is handled when DPSPULSE starts"
                      onChange={e => setStartupMode(e.target.value)}
                      style={{ width: "100%", fontFamily: "Inter, sans-serif", fontSize: 13,
                        borderRadius: 8, padding: "8px 10px", border: "1px solid " + line,
                        background: surface, color: ink }}>
                      {STARTUP_MODES.map(([v, label]) =>
                        <option key={v} value={v}>{label}</option>)}
                    </select>
                  </label>
                  <button className="dps-pill" style={{ ...actionBtn, width: "100%", marginTop: 4 }}
                    title="Open dpspulse.vercel.app in your browser, synced live to this app"
                    aria-label="Open Web Sync" onClick={openWebSync}>
                    🌐 Open Web Sync</button>
                </div>)}
              {snap && sessionMode === "history" && (
                <button className="dps-pill" title="Clear the uploaded Past Log" aria-label="Clear Past Log"
                  style={{ ...actionBtn, width: "100%", marginTop: 8 }}
                  onClick={() => { pastUploadedRef.current = false; setHistorySnap(null); setFileName("");
                    ipcRef.current.sentHist = -2; ipcRef.current.sentGen = -2; ipcRef.current.fp = ""; resetViews();
                    setStatus("Drop a combat log to parse it locally."); setSettingsOpen(false); }}>
                  Clear Past Log</button>)}
              <div style={{ borderTop: "1px solid " + line, marginTop: 10, paddingTop: 10,
                color: muted, fontSize: 13, lineHeight: 1.55 }}>
                Diagnostics and exports live under Advanced in the left menu. Settings persist on this device. Shortcuts: Ctrl+1 Home · Ctrl+2 Players · Ctrl+3 Encounters · Ctrl+4 Compare · Ctrl+5 Rotation · Ctrl+6 Diagnostics (Alt+digit if your browser reserves Ctrl). Esc closes menus.
              </div>
            </div>)}
        </div>
      </header>
      <div style={{ display: "flex", alignItems: "flex-start" }}>
      {leftNav && leftNavEl()}
      <main id="dps-main" style={{ flex: 1, minWidth: 0 }} aria-label="DPSPULSE dashboard">
      <div style={{ margin: "0 auto", padding: "24px 32px" }}>
        <div role="status" aria-live="polite" className="dps-sr">{status}</div>
        {errorBanner && (
          <div role="alert" style={{ border: "1px solid " + (dark ? "#f87171" : "#dc2626"),
            borderRadius: 12, padding: "12px 16px", margin: "10px 0", background: dark ? "rgba(248,113,113,0.12)" : "#fef2f2",
            color: dark ? "#fecaca" : "#991b1b", fontSize: 14, lineHeight: 1.55 }}>
            <b>⚠ {errorBanner}</b>
            <div style={{ display: "flex", gap: 8, marginTop: 10, flexWrap: "wrap" }}>
              {isTauri && pill("📁 Choose log folder…", false, chooseLogFolder, { key: "err-folder" })}
              {isTauri && pill("🕘 Open Past Log…", false, openPastLog, { key: "err-past" })}
              {isTauri && pill("Export diagnostics (share)", false,
                () => tauriInvoke("export_diagnostics").then(r => setStatus(s(r)))
                  .catch(e => setStatus("Diagnostics export failed — " + s(e && e.message || e))),
                { key: "err-diag", title: "Save a redacted diagnostics file to share" })}
              {pill("Dismiss", false, () => setErrorBanner(""), { key: "err-x" })}
            </div>
          </div>)}

        {!snap && liveUrl && (
          <div role="status" style={{ border: "1px solid " + line, borderRadius: 16,
            padding: 24, marginTop: 16, background: surface }}>
            <div style={{ fontSize: 17, fontWeight: 700 }}>Scanning for your Neverwinter log…</div>
            <div style={{ fontSize: 13, color: muted, margin: "8px 0 16px", lineHeight: 1.65 }}>
              {tauriInfo.logFolder
                ? <>Auto-found: <code>{tauriInfo.logFolder}</code>. </>
                : null}
              Parsing runs in the background — Home appears as soon as the first
              snapshot arrives. If this stays over ~10 seconds, use Open Past Log
              above or Choose log folder in Settings.
            </div>
            <div className="dps-skel" style={{ height: 72, marginBottom: 12 }} />
            <div className="dps-skel" style={{ height: 180 }} />
          </div>)}
        {!snap && !liveUrl && (
          <div>
            <div style={{ display: "flex", gap: 12, flexWrap: "wrap", marginTop: 12 }}>
              <div role="region" aria-label="Drop combat log here" title="Drop your combat .log file here"
                style={{ flex: "1 1 320px", border: "1.5px dashed " + (drag ? accent : line), borderRadius: 16,
                padding: "24px", textAlign: "center", background: drag ? subtle : surface,
                transition: "background .24s ease, border-color .24s ease" }}>
                <div style={{ fontSize: 26 }}>🕘</div>
                <div style={{ fontSize: 17, fontWeight: 700, marginTop: 4 }}>Past Log — analyse a finished fight</div>
                <div style={{ fontSize: 13, color: muted, margin: "8px 0 16px", lineHeight: 1.65 }}>
                  {isTauri
                    ? <>Choose a combat <code>.log</code> with the native picker — it is watched,
                        so new lines update Past Log live.</>
                    : <>Drop your combat <code>.log</code> here, or choose it below.<br />
                        Parsed in your browser — your file never leaves this device. No upload, no server.</>}
                </div>
                {blackBtn("Choose combat log", openPastLog, { key: "choose" })}
                {pct !== null && (
                  <div style={{ marginTop: 16, textAlign: "left" }}>
                    {progressBar(pct, "Parsing in your browser…")}
                    <div style={{ marginTop: 8 }}>{pill("Cancel parse", false, () => { workerRef.current && workerRef.current.terminate(); setPct(null); setStatus("Parse cancelled."); }, { key: "cancel", title: "Cancel parsing" })}</div>
                  </div>
                )}
                <div style={{ fontSize: 12, color: muted, marginTop: 16, lineHeight: 1.6 }}>
                  How to get a log: type <code>/combatlog 1</code> in game chat, play, then <code>/combatlog 0</code>.<br />
                  File: <code>Neverwinter/Live/logs/GameClient/combatlog_YYYY-MM-DD_HH-MM-SS.log</code>
                </div>
              </div>
              <div style={{ flex: "1 1 320px", border: "1px solid " + line, borderRadius: 16,
                padding: "24px", textAlign: "center", background: surface }}>
                <div style={{ fontSize: 26 }}>🔴</div>
                <div style={{ fontSize: 17, fontWeight: 700, marginTop: 4 }}>Live — watch numbers as you fight</div>
                <div style={{ fontSize: 13, color: muted, margin: "8px 0 16px", lineHeight: 1.65 }}>
                  {isTauri
                    ? "DPSPULSE auto-scans this PC for your Neverwinter log folder every launch — nothing to pick, nothing remembered. Manual pick in Settings if scan misses."
                    : "Run the DPSPULSE companion on your PC, then open the live link it shows you. This page then streams your current fight in real time."}
                </div>
                {isTauri
                  ? blackBtn("🔍 Rescan for log folder", rescanLogFolder, { key: "live-folder" })
                  : pill("Live needs the companion app", false, () => setHelpId("live-vs-past"),
                      { key: "live-how", title: "How Live works" })}
                <div style={{ fontSize: 12, color: muted, marginTop: 16, lineHeight: 1.6 }}>
                  {isTauri ? "Browser opens only if you click Open Web Sync in Settings."
                    : "No companion yet? A Past Log gives you the exact same dashboard — start there."}
                </div>
              </div>
            </div>
          </div>
        )}
        {!snap && liveUrl && <div>{flowSteps(2)}{skeleton(isTauri ? "Waiting for native app — dashboard loading…" : "Waiting for companion — dashboard loading…")}
          {emptyState("🔴", isTauri ? "Waiting for combat…" : "Waiting for the DPSPULSE companion…",
            isTauri
              ? "In game type /combatlog 1 and start fighting (or Open Past Log). As soon as combat lines arrive, your Home dashboard appears here automatically."
              : "Keep companion.exe running and allow Local Network if your browser asks. As soon as combat lines arrive, your Home dashboard appears here automatically.",
            pill("? Take the 30-second tour", false, () => setTourStep(0), { key: "live-tour" }))}</div>}
        {snap && pct !== null && <div style={{ margin: "12px 0" }}>{progressBar(pct, "Parsing new log…")}</div>}
        {isTauri && snap && !players.length && !nativeParse && (
          <div role="status" style={{ border: "1px solid " + line, borderRadius: 16,
            padding: "20px 24px", margin: "12px 0", background: surface }}>
            <div style={{ fontSize: 17, fontWeight: 700 }}>No combat data yet — check the log source</div>
            <div style={{ fontSize: 13, color: muted, margin: "8px 0 16px", lineHeight: 1.65 }}>
              {tauriInfo.scanStatus || status}
              <br />In game type <code>/combatlog 1</code> and fight, or pick the folder / a Past Log manually.
            </div>
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
              {blackBtn("🔍 Rescan for log folder", rescanLogFolder, { key: "src-rescan" })}
              {pill("📁 Choose log folder…", false, chooseLogFolder, { key: "src-folder" })}
              {pill("📂 Open Past Log…", false, openPastLog, { key: "src-past" })}
            </div>
          </div>)}
        {nativeParse && (
          <div role="status" style={{ border: "1px solid " + line, borderRadius: 16, padding: "16px 20px", margin: "12px 0", background: surface }}>
            <div style={{ fontWeight: 700, marginBottom: 8 }}>Parsing Past Log in the background{nativeParse.file ? " — " + nativeParse.file : ""}</div>
            {progressBar(nativeParse.pct, "Parsing… " + nativeParse.lines.toLocaleString() + " lines · Live keeps recording, you can keep using the app")}
            {isTauri && <div style={{ marginTop: 10 }}>{pill("Cancel parse", false, () => { tauriInvoke("cancel_parse").catch(() => {}); setStatus("Cancelling Past Log parse…"); }, { key: "native-cancel", title: "Cancel background Past Log parsing" })}</div>}
          </div>)}

        {snap && (
          <div>
            <div role="tablist" aria-label="Analysis" className="dps-toptabs">
              {[["players", "Players (" + players.length + ")"], ["encounters", "Encounters (" + encounters.length + ")"],
                ...(!fewer || moreTabs ? [["diagnostics", "Diagnostics"]] : [])].map(([k, label]) => (
                <button key={k} role="tab" aria-selected={activeTab === k}
                  className={"dps-toptab" + (activeTab === k ? " dps-toptab-on" : "")}
                  title={label} aria-label={label}
                  onClick={() => { if (k === "players") { setTab("players"); if (view === "player" || view === "pet") setView("party"); }
                    else setTab(k); }}>{label}</button>))}
              <span style={{ flex: 1 }} />
              <button className="dps-toptab" title={fewer && !moreTabs ? "Show niche analysis tabs" : "Hide the niche analysis tabs"}
                aria-label={fewer && !moreTabs ? "Show more tabs" : "Fewer tabs"}
                onClick={() => { if (fewer && !moreTabs) { setMoreTabs(true); } else { setFewer(true); setMoreTabs(false); } }}>
                {fewer && !moreTabs ? "+7 more" : "Fewer tabs"}</button>
            </div>
            <h1 style={{ fontSize: 28, fontWeight: 800, margin: "14px 0 2px", letterSpacing: "-0.02em" }}>
              {activeTab === "dashboard" ? (sessionMode === "live" ? "Live combat" : "Past Log — session summary")
                : activeTab === "encounters" ? "Encounters"
                : activeTab === "diagnostics" ? "Diagnostics · Advanced"
                : view === "compare" ? "Compare players"
                : view === "rotation" ? "Party Rotation"
                : view === "player" ? "Player detail"
                : view === "pet" ? "Pet detail" : "Players"}
            </h1>
            <p style={{ margin: "0 0 6px", color: muted, fontSize: 14 }}>
              {activeTab === "dashboard" ? "Who won, which fight, what changed — click any graph point to filter to that fight."
                : activeTab === "encounters" ? "Every fight segmented. Click a fight to filter the whole parser to it; tick to combine."
                : activeTab === "diagnostics" ? "Parse health, evidence and exports — only when numbers look wrong."
                : view === "compare" ? "Same fight, side by side. Legend toggles series; drag the graph to zoom."
                : view === "rotation" ? "Every cast as an icon lane. Drag to pan, scroll to zoom, hover a cast."
                : view === "player" ? "Full attack breakdown for one player — every power, cast and raw hit."
                : "Ranked party table, rotation below — exactly like NW Hub. Click a row to analyse."}
            </p>
            {!leftNav && bar([
              pill("⌂ Home", activeTab === "dashboard", goHome, { key: "t-dash" }),
              pill("Players (" + players.length + ")", activeTab === "players" && view === "party",
                () => { setTab("players"); setView("party"); }, { key: "t-players" }),
              pill("Encounters (" + encounters.length + ")", activeTab === "encounters",
                () => setTab("encounters"), { key: "t-enc" }),
              pill("Compare", activeTab === "players" && view === "compare",
                () => { setTab("players"); setView("compare"); }, { key: "t-compare" }),
              pill("Party Rotation", activeTab === "players" && view === "rotation",
                () => { setTab("players"); setView("rotation"); }, { key: "t-rot" }),
              pill("Diagnostics", activeTab === "diagnostics",
                () => { setMoreTabs(true); setTab("diagnostics"); }, { key: "t-diag" }),
            ])}
            {!data.hasDetail && emptyState("⏳", "Waiting for combat data…",
              "Connected, but no fight lines yet. In game type /combatlog 1 and start fighting — Players, Encounters, Compare and Rotation fill in as lines arrive.")}
            {data.hasDetail && !players.length && emptyState("👥", "No players in this log yet",
              "The log parsed, but no player damage was found. Check you picked a combatlog file (not chat), or keep fighting in Live mode.",
              pill("Choose another log", false, openPastLog, { key: "empty-choose" }))}
            {activeTab === "players" && view === "party" && partyControls()}
            {activeTab === "players" && view === "compare" && compareControls()}
            {activeTab === "players" && view === "player" && playerControls()}
            {activeTab === "players" && view === "rotation" && (
              <div style={{ margin: "0 auto" }}>{rotationControls()}</div>)}
            {activeTab === "players" && view === "compare" && compareSel.length < 2 &&
              emptyState("⚖️", "Pick 2+ players to compare",
                "Tick the checkbox next to two or more players below, then hit Compare. You get DPS timeline, category totals, every cast, and per-encounter splits side by side.",
                helpBtn("compare-empty", "What does Compare show?",
                  "Summary stats, DPS over time, damage by category, an activation-by-activation cast list, top powers and per-encounter damage — for exactly the players you ticked."))}
            {activeTab === "players" && view === "compare" && compareSel.length < 2 && partyControls()}
            {activeTab === "encounters" && encountersControls()}
            {activeTab === "diagnostics" && bar([
              label13("Diagnostics · Advanced"),
              helpBtn("diagnostics", "Diagnostics · Advanced",
                "For when numbers look wrong: parse health, dropped-line samples, unknown powers, entity list. Exports: JSON, players CSV, or the improvement bundle to send with a bug report. Normal analysis never needs this tab."),
              blackBtn("Export JSON", exportJson, { key: "xj" }),
              blackBtn("Download improvement bundle", exportBundle, { key: "xb" }),
              ...(isTauri ? [blackBtn("Export diagnostics (safe to share)", exportDiagnostics, { key: "xdiag" })] : []),
              blackBtn("Copy JSON", () => copy(JSON.stringify({ parse_health: data.parse_health,
                unknown_powers: data.unknown_powers, entities: data.entities,
                encounters: encounters.map(e => ({ id: e.id, name: e.name, class: e.class, outcome: e.outcome })) }, null, 2),
                "Diagnostics JSON"), { key: "xcj" }),
              blackBtn("Players CSV", () => download("dpspulse-players.csv", toCsv([
                ["Player", "Handle", "Class", "Damage", "DPS", "CombatDPS", "Hits", "Crit%", "CA%", "Deaths", "Healing"],
                ...[...players].sort((a, b) => b.damage - a.damage).map(pl => [pl.name, pl.handle, pl.class,
                  Math.round(pl.damage), Math.round(pl.dps), Math.round(pl.combat_dps), pl.hits,
                  (100 * pl.crit_rate).toFixed(1), (100 * pl.ca_rate).toFixed(1), pl.deaths, Math.round(pl.healing)]),
              ]), "text/csv"), { key: "xpc" }),
              copied && <span key="xcp" style={{ fontSize: 12, color: muted }}>Copied {copied} ✓</span>,
              <span key="xn" style={{ fontSize: 12, color: muted }}>bundle = single JSON with dropped samples + unknown powers</span>,
            ])}
          </div>
        )}
      </div>

      {snap && activeTab === "dashboard" && players.length > 0 && homeAlive()}
      {snap && activeTab === "dashboard" && players.length > 0 && dashRenderer(dashboardLang(), "dashboard")}
      {snap && activeTab === "players" && view === "party" && partyIconTable()}
      {snap && activeTab === "players" && view === "party" && players.length > showRows && (
        <div style={{ textAlign: "center", margin: "12px 0" }}>
          <button className="dps-pill" style={actionBtn} title="Show more players"
            aria-label="Show more players" onClick={() => setShowRows(showRows + 100)}>
            Show more players ({showRows} of {players.length})</button>
        </div>)}
      {snap && activeTab === "players" && view === "party" && data.hasDetail && (
        <div>
          <div style={{ margin: "0 auto", padding: "0 32px" }}>{rotationControls()}</div>
          <RotationLanes />
        </div>
      )}
      {snap && activeTab === "players" && view === "rotation" && data.hasDetail && (
        <div><RotationLanes /></div>
      )}
      {snap && activeTab === "players" && view === "rotation" && !data.hasDetail && (
        <div style={{ margin: "0 auto", padding: "0 32px" }}>
          {emptyState("🔁", "No rotation data yet", "Cast-by-cast lanes need detailed combat lines. They appear automatically once fighting starts (Live) or a full Past Log is parsed.")}
        </div>
      )}
      {snap && activeTab === "players" && view === "compare" && compareSel.length >= 2 &&
        compareSub === "Activations" && compareActBars()}
      {snap && activeTab === "players" && view === "compare" && compareSel.length >= 2 &&
        dashRenderer(compareLang(), "compare-" + compareSub)}
      {snap && activeTab === "players" && view === "compare" && compareSel.length >= 2 &&
        compareSub === "DPS Timeline" && compareAlive()}
      {snap && activeTab === "players" && view === "compare" && compareSel.length < 2 && partyIconTable()}
      {snap && activeTab === "players" && view === "player" && playerIconBreakdown()}
      {snap && activeTab === "players" && view === "player" && playerTab === "Timeline & Powers" && playerAlive()}
      {snap && activeTab === "players" && view === "player" && playerTab === "Timeline & Powers" && timelineDrill()}
      {snap && activeTab === "players" && view === "player" && dashRenderer(playerLang(), "player-" + playerTab)}
      {snap && activeTab === "players" && view === "pet" && petDetail()}
      {snap && activeTab === "encounters" && encountersGrouped()}
      {snap && activeTab === "encounters" && dashRenderer(encountersLang(), "encounters")}
      {snap && activeTab === "diagnostics" && (
        <div>
          {dashRenderer(diagnosticsLang(), "diagnostics")}
          <div style={{ margin: "0 auto", padding: "0 32px" }}>
            {uiRenderer(diagnosticsAccordionLang(), "diag-acc")}
          </div>
        </div>
      )}

      <div style={{ margin: "0 auto", padding: "24px 32px 32px", fontSize: 12, color: muted, lineHeight: 1.7 }}>
        DPS = damage / wall-clock duration (idle included) · Combat DPS = damage / sum of encounter durations
        the player was active in — one denominator everywhere. 🔥 boss · 🐾 pet · 🔵 Combat Advantage ·
        🟡 Crit · ⚪ Deflected · 🟣/🟩 approx debuff glow/window (debuffs not in log). DPSPULSE is an unofficial fan tool, not affiliated with Cryptic Studios or
        Perfect World. Power/class icons via Official Neverwinter Wiki; layout inspired by NW Hub (nw-hub.com). Logs are parsed locally in your browser.
      </div>
      </main>
      </div>
      {tourOverlay()}
    </div>
  );
}
createRoot(document.getElementById("app")).render(<App />);
