import React from "react";
import { createRoot } from "react-dom/client";
import { ThemeProvider, library } from "@openuidev/dashboard-library";
import { Renderer } from "@openuidev/react-lang";
import { openuiLibrary, ThemeProvider as UITheme } from "@openuidev/react-ui";
import "@openuidev/react-ui/styles/index.css";
import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/inter/700.css";
import WASM_B64 from "./wasm-base64.js";
import ICONS from "./icons.js";

/* DPSPULSE — NW Hub clone, OpenUI-only components.
   Host chrome = minimal black-pill buttons/inputs (Inter). Every chart,
   table, KPI, card, accordion below is OpenUI Lang rendered by
   dashboard-library / react-ui. State lives in React; Lang is generated
   per view from the detailed snapshot (CLONE-SCHEMA.md), defensively. */

const params = new URLSearchParams(location.search);
const liveUrl = params.get("live") || (typeof window !== "undefined" ? window.__DPSPULSE_LIVE__ : null);
// OpenUI dashboard-library tokens (installed defaultThemes, indigo-led):
// series1 indigo drives area/bar/donut/segmented/leaderboard + hover tooltips.
const themeBase = { radius: "16px", radiusMd: "12px", radiusSm: "8px",
  spaceXs: "8px", spaceSm: "12px", spaceMd: "16px", spaceLg: "20px", spaceXl: "24px", space2xl: "36px" };
const lightTheme = { ...themeBase, page: "#ffffff", surface: "#ffffff",
  surfaceSubtle: "rgba(97,85,232,0.04)", border: "rgba(13,13,13,0.08)", borderStrong: "rgba(13,13,13,0.14)",
  ink: "#0d0d0d", inkSecondary: "rgba(13,13,13,0.64)", inkMuted: "rgba(13,13,13,0.52)", grid: "#f1f1f4",
  accent: "#6155e8", accentInk: "#ffffff",
  series1: "#6155e8", series2: "#16b76f", series3: "#ffc700", series4: "#df507b",
  series5: "#3894ff", series6: "#ff8000", series7: "#a0522d", series8: "#00cbd9",
  areaWash: "0.14", areaDot: "0.45",
  shadow: "0 3px 8px -3px rgba(13,13,13,0.06), 0 1px 2px -2px rgba(13,13,13,0.04)",
  shadowPop: "0 6px 12px -6px rgba(97,85,232,0.18), 0 10px 40px -8px rgba(13,13,13,0.10)" };
const darkTheme = { ...themeBase, page: "#141414", surface: "#151515",
  surfaceSubtle: "rgba(123,114,242,0.08)", border: "rgba(255,255,255,0.08)", borderStrong: "rgba(255,255,255,0.16)",
  ink: "#fafafa", inkSecondary: "rgba(250,250,250,0.62)", inkMuted: "rgba(250,250,250,0.5)",
  grid: "rgba(255,255,255,0.05)", accent: "#7b72f2", accentInk: "#ffffff",
  series1: "#7b72f2", series2: "#16b76f", series3: "#ffc700", series4: "#df507b",
  series5: "#3894ff", series6: "#ff8000", series7: "#b8693a", series8: "#00cbd9",
  areaWash: "0.06", areaDot: "0.16",
  shadow: "0 2px 6px -2px rgba(0,0,0,0.28), 0 3px 10px -3px rgba(0,0,0,0.20)",
  shadowPop: "0 10px 28px -8px rgba(0,0,0,0.5), 0 20px 56px -12px rgba(0,0,0,0.35)" };
// Host chrome follows the same tokens + Inter scale (12/13/14/16/20/28).
const HOST_CSS = `
*{box-sizing:border-box} body{margin:0;-webkit-font-smoothing:antialiased;text-rendering:optimizeLegibility}
::selection{background:rgba(97,85,232,.28)}
.dps-root{font-family:Inter,system-ui,sans-serif;font-feature-settings:"cv11","ss01";letter-spacing:-0.011em}
.dps-num{font-variant-numeric:tabular-nums}
.dps-pill{transition:transform .16s ease,box-shadow .16s ease,background .16s ease,color .16s ease,border-color .16s ease}
.dps-pill:hover:not(:disabled){transform:translateY(-1px);box-shadow:0 4px 14px -6px rgba(97,85,232,.45);border-color:#6155e8!important}
.dps-pill:active:not(:disabled){transform:translateY(0)}
.dps-pill:focus-visible,.dps-root input:focus-visible,.dps-root select:focus-visible{outline:2px solid #6155e8;outline-offset:2px}
@keyframes dpsFadeUp{from{opacity:0;transform:translateY(14px)}to{opacity:1;transform:none}}
@keyframes dpsPulse{0%,100%{opacity:1}50%{opacity:.35}}
.dps-stream>*{animation:dpsFadeUp .55s cubic-bezier(.22,1,.36,1) both}
.dps-stream>*:nth-child(2){animation-delay:.07s}.dps-stream>*:nth-child(3){animation-delay:.14s}
.dps-stream>*:nth-child(4){animation-delay:.21s}.dps-stream>*:nth-child(5){animation-delay:.28s}
.dps-stream>*:nth-child(6){animation-delay:.35s}.dps-stream>*:nth-child(n+7){animation-delay:.42s}
.dps-card{box-shadow:0 3px 8px -3px rgba(13,13,13,.06),0 1px 2px -2px rgba(13,13,13,.04);transition:box-shadow .2s ease,transform .2s ease}
.dps-card:hover{box-shadow:0 6px 12px -6px rgba(97,85,232,.18),0 10px 40px -8px rgba(13,13,13,.10)}
.dps-row{transition:background .14s ease}
.dps-row:hover{background:rgba(97,85,232,.07)!important}
.dps-row:hover img{transform:scale(1.08)}
.dps-row img{transition:transform .18s ease}
.dps-th{cursor:pointer;user-select:none}.dps-th:hover{color:#6155e8!important}
.dps-live-dot{display:inline-block;width:8px;height:8px;border-radius:50%;background:#16b76f;animation:dpsPulse 1.6s ease-in-out infinite}
@media (prefers-reduced-motion:reduce){.dps-stream>*,.dps-pill,.dps-card,.dps-row img{animation:none!important;transition:none!important}}
`;
// Animated number: eases from previous value (live ticks + first build-in).
function AnimatedNumber({ value, format }) {
  const [shown, setShown] = React.useState(0);
  const prev = React.useRef(0);
  React.useEffect(() => {
    const from = prev.current, to = Number.isFinite(+value) ? +value : 0;
    if (from === to) { setShown(to); return; }
    let raf; const t0 = performance.now(), dur = from === 0 ? 900 : 550;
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
const CAT_COLOR = {"At-Wills":"#38bdf8","Encounters":"#6366f1","Dailies":"#f59e0b","Artifacts":"#ff6e28","Mount":"#a855f7","Belt":"#ec4899","Pet":"#22c55e","Proc":"#94a3b8","DoT":"#14b8a6","Unknown":"#cbd5e1"};
function PowerIcon({name, category, pet, size}) {
  const src = powerIconSrc(name); const sz = size || 28;
  if (src) return <img src={src} alt="" title={name} width={sz} height={sz}
    style={{width:sz,height:sz,borderRadius:6,objectFit:"cover",flex:"0 0 auto",border:"1px solid rgba(0,0,0,.12)"}} />;
  const initials = s(name).split(/\s+/).filter(Boolean).slice(0,2).map(w=>w[0]).join("").toUpperCase() || "?";
  return <span title={name} style={{width:sz,height:sz,borderRadius:6,flex:"0 0 auto",display:"inline-flex",
    alignItems:"center",justifyContent:"center",fontSize:Math.max(9,sz*0.36),fontWeight:700,color:"#fff",
    background:CAT_COLOR[catKey(category)]||"#94a3b8"}}>{pet?"🐾":initials}</span>;
}
function ClassIcon({cls, size}) {
  const src = classIconSrc(cls); const sz = size || 24;
  if (src) return <img src={src} alt="" title={cls} width={sz} height={sz}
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
const ROT_CATS = ["At-Wills", "Encounters", "Dailies", "Artifacts", "Mount", "Belt", "DoT"];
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
  return s(c) || "Unknown";
}
const encLabel = e =>
  "#" + n(e.id) + " " + (s(e.name) || "Encounter") + (n(e.extra) ? " +" + n(e.extra) : "") +
  (s(e.class).toLowerCase() === "boss" ? " 🔥" : "");
const isBoss = e => s(e.class).toLowerCase() === "boss";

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
    })),
  };
}
function normalize(snap) {
  snap = O(snap);
  const d = O(snap.detail);
  const hasDetail = A(d.players).length > 0;
  const players = (hasDetail ? A(d.players) : A(snap.players)).map(p => normPlayer(p, hasDetail));
  let encounters = A(hasDetail ? d.encounters : snap.encounters).map(e => ({
    id: n(e.id), name: s(e.name), extra: n(e.extra), class: s(e.class) || "—",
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
      crit_rate: n(p.crit_rate), ca_rate: n(p.ca_rate), duration_s: n(p.duration_s) })),
    span_s: n(d.span_s), combat_time_s: n(d.combat_time_s) || n(snap.combat_time_s),
    idle_s: n(d.idle_s), bucket_s: n(d.bucket_s) || 5,
    types: O(d.types), flags: O(d.flags),
    dropped_samples: A(d.dropped_samples).map(s),
    unknown_powers: A(d.unknown_powers).map(u => ({ name: s(u.name), hits: n(u.hits) })),
    pet_attribution: A(d.pet_attribution).map(u => ({ owner: s(u.owner), pet: s(u.pet), damage: n(u.damage), hits: n(u.hits) })),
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
      powers, healing_powers: [], taken_by_source: [], taken_by_type: [], shielding_powers: [],
      death_log: base.death_log.filter(dl => dl.encounter === s(enc.id) || dl.encounter === encLabel(enc) ||
        (dl.encounter && enc.name && (enc.name.startsWith(dl.encounter) || dl.encounter.startsWith(enc.name)))),
      activations: base.activations.filter(a => a.t_rel >= enc.start_rel && a.t_rel <= enc.start_rel + enc.duration_s),
      _focus: enc };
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
  a.download = name; a.click(); setTimeout(() => URL.revokeObjectURL(a.href), 2000);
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

function App() {
  const [snap, setSnap] = React.useState(null);
  const [fileName, setFileName] = React.useState("");
  const [status, setStatus] = React.useState(liveUrl ? "Connecting live…" : "Drop a combat log to parse it locally.");
  const [pct, setPct] = React.useState(null);
  const [drag, setDrag] = React.useState(false);
  const [mode, setMode] = React.useState("light");
  const [tab, setTab] = React.useState("dashboard");         // dashboard | players | encounters | diagnostics
  const [fewer, setFewer] = React.useState(false);
  const [view, setView] = React.useState("party");           // party | compare | player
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
  const [rotCats, setRotCats] = React.useState(ROT_CATS.filter(c => c !== "At-Wills"));
  const [zoom, setZoom] = React.useState(100);
  const [rotStart, setRotStart] = React.useState(0);
  const [copied, setCopied] = React.useState("");
  const workerRef = React.useRef(null);
  const fileRef = React.useRef(null);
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
        setSnap(m.snap); setPct(null); setFileName(name); resetViews();
        setStatus("Done · " + name + " · " + m.snap.parse_health.parsed.toLocaleString() + " parsed, " +
          m.snap.parse_health.dropped + " dropped · parsed in your browser, file never leaves this device.");
      } else if (m.type === "error") { setPct(null); setStatus("Parse failed: " + m.message); }
    };
    w.onerror = e => { setPct(null); setStatus("Worker failed: " + e.message); };
    w.postMessage({ type: "parse", b64: WASM_B64, buf }, [buf]);
  }, []);

  const onFile = f => { if (f) f.arrayBuffer().then(buf => parseBuffer(buf, f.name)); };

  React.useEffect(() => {
    if (liveUrl) {
      let ws, timer, closed = false, tries = 0;
      const connect = () => {
        setStatus(tries ? "Reconnecting to DPSPULSE companion…" : "Connecting to DPSPULSE companion…");
        ws = new WebSocket(liveUrl);
        ws.onopen = () => { tries = 0; setStatus("● Connected · Syncing live — keep companion window open"); };
        ws.onmessage = e => { const m = JSON.parse(e.data); if (m.type === "snapshot") { setSnap(m); setStatus("● Connected · Synced live · " + (m.live_status || "") + " · " + (m.parse_health?.parsed || 0).toLocaleString() + " lines parsed"); } };
        ws.onerror = () => { try { ws.close(); } catch {} };
        ws.onclose = () => { if (!closed) { tries++; setStatus("○ Companion disconnected — retrying automatically… (is companion.exe running? Allow Local Network if asked)"); timer = setTimeout(connect, Math.min(5000, 500 * tries)); } };
      };
      connect();
      return () => { closed = true; clearTimeout(timer); if (ws) ws.close(); };
    }
    if (params.get("demo")) { fetch("/snap.json").then(r=>r.json()).then(m=>{setSnap(m);setFileName("demo log");setStatus("Demo · real log snapshot");}); return; }
    const src = params.get("src");
    if (src) {
      setStatus("Fetching " + src + " …");
      fetch(src).then(r => r.arrayBuffer()).then(buf => parseBuffer(buf, src.split("/").pop()))
        .catch(e => setStatus("Fetch failed: " + e.message));
    }
  }, []);

  const data = React.useMemo(() => (snap ? normalize(snap) : null), [snap]);
  const players = data ? data.players : [];
  const encounters = data ? data.encounters : [];
  const span = data ? (data.span_s || Math.max(0, ...encounters.map(e => e.start_rel + e.duration_s),
    ...players.map(p => p.timeline.length * data.bucket_s))) : 0;
  const lines = data ? n(data.parse_health.parsed) + n(data.parse_health.dropped) : 0;
  const shownName = fileName || (snap && snap.log_file ? s(snap.log_file).split(/[\\/]/).pop() : liveUrl ? "Live companion" : "");

  // ---------- host chrome (black pills, Inter) ----------
  const ink = dark ? "#fafafa" : "#0d0d0d", paper = dark ? "#141414" : "#fff";
  const surface = dark ? "#151515" : "#fff";
  const muted = dark ? "rgba(250,250,250,0.55)" : "rgba(13,13,13,0.58)";
  const line = dark ? "rgba(255,255,255,0.10)" : "rgba(13,13,13,0.10)";
  const accent = dark ? "#7b72f2" : "#6155e8";
  const pill = (label, active, onClick, opts) => (
    <button key={(opts && opts.key) || label} className="dps-pill" onClick={onClick} disabled={opts && opts.disabled}
      title={opts && opts.title}
      style={{ background: active ? (dark ? "#fafafa" : "#111") : surface,
        color: active ? (dark ? "#111" : "#fff") : ink,
        border: "1px solid " + (active ? (dark ? "#fafafa" : "#111") : line), borderRadius: 999,
        padding: "7px 16px", cursor: opts && opts.disabled ? "default" : "pointer",
        opacity: opts && opts.disabled ? 0.45 : 1, fontFamily: "Inter, sans-serif", fontSize: 14,
        fontWeight: active ? 600 : 500, whiteSpace: "nowrap" }}>{label}</button>
  );
  const blackBtn = (label, onClick, opts) => (
    <button key={(opts && opts.key) || label} className="dps-pill" onClick={onClick} disabled={opts && opts.disabled}
      style={{ background: accent, color: "#fff", border: "1px solid " + accent, borderRadius: 999,
        padding: "8px 20px", cursor: opts && opts.disabled ? "default" : "pointer",
        opacity: opts && opts.disabled ? 0.45 : 1, fontFamily: "Inter, sans-serif", fontSize: 14,
        fontWeight: 600 }}>{label}</button>
  );
  const bar = children => (
    <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center", margin: "16px 0 4px" }}>{children}</div>
  );
  const label13 = text => <span style={{ fontSize: 13, color: muted, fontWeight: 600, letterSpacing: "0.01em" }}>{text}</span>;
  const note = text => <div style={{ fontSize: 13, color: muted, margin: "10px 0", lineHeight: 1.65 }}>{text}</div>;
  const toggleIn = (list, setList, v) => setList(list.includes(v) ? list.filter(x => x !== v) : [...list, v]);
  const copy = (text, what) => {
    if (navigator.clipboard) navigator.clipboard.writeText(text).then(() => setCopied(what));
    else setCopied("");
  };

  const openPlayer = key => { setDetailKey(key); setView("player"); setPlayerTab("Overview"); setPlayerFocus(null); setDmgCat("All"); };
  const focusChips = (focus, setFocus) => bar([
    label13("Focus"),
    pill("All", focus == null, () => setFocus(null), { key: "all" }),
    ...encounters.filter(isBoss).map(e =>
      pill("🔥 " + encLabel(e).replace(" 🔥", ""), focus === e.id, () => setFocus(focus === e.id ? null : e.id), { key: "b" + e.id })),
    pill(showNonBoss ? "Hide non-boss" : "Show " + encounters.filter(e => !isBoss(e)).length + " non-boss",
      showNonBoss, () => setShowNonBoss(!showNonBoss), { key: "nb" }),
    ...(showNonBoss ? encounters.filter(e => !isBoss(e)).map(e =>
      pill(encLabel(e), focus === e.id, () => setFocus(focus === e.id ? null : e.id), { key: "e" + e.id })) : []),
  ]);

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
    const rows = partyRows();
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
      "full", "DPS = damage / wall-clock (idle included) · Combat DPS = damage / sum of encounter durations active · party total " + fmtC(total))])],
      splitPets ? "Split Pets on — 🐾 companion rows shown separately, owners reduced" : "Pets folded into owner")];
    return dash(sections);
  }

  // ---------- small OpenUI dashboard (default view, v15 clean style) ----------
  function dashboardLang() {
    const rows = [...players].sort((a,b)=>b.damage-a.damage);
    const total = sum(rows, r=>r.damage);
    const top = rows.slice(0,5);
    const healTop = [...players].sort((a,b)=>b.healing-a.healing)[0] || {};
    const partyTl = [];
    players.forEach(pl=>A(pl.timeline).forEach((v,i)=>{ partyTl[i]=(partyTl[i]||0)+n(v); }));
    const ds = downsample(partyTl, data.bucket_s||5, 60, 0);
    const boss = encounters.filter(isBoss);
    const recent = [...encounters].slice(-6).reverse();
    const pwMap = new Map();
    players.forEach(pl=>pl.powers.forEach(w=>pwMap.set(w.name,(pwMap.get(w.name)||0)+w.damage)));
    const partyPowers = [...pwMap.entries()].map(([name,damage])=>({name,damage})).sort((a,b)=>b.damage-a.damage);
    const partyCats = catTotals(players.flatMap(pl=>pl.powers));
    return dash([
      section("", [kpis([
        kpi("Party damage", total, FC, encounters.length+" encounters · "+boss.length+" boss"),
        kpi("Combat time", data.combat_time_s, FD, "of "+fmtDur(span)+" logged"),
        kpi("Top Combat DPS", top[0]?top[0].combat_dps:0, FC, top[0]?top[0].name+" · "+top[0].class:"—"),
        kpi("Top healing", healTop.healing||0, FC, healTop.name||"—"),
      ])]),
      section("Party", [row([
        card("Damage leaderboard", [leaderboard(top.map(r=>r.name), top.map(r=>r.damage))], "half", "Pets folded into owner · full table in Players tab"),
        card("Damage share", [segBar(top.map(r=>r.name), top.map(r=>r.damage))], "half"),
      ])]),
      section("Fight", [row([
        card("Party DPS", [timeSeries(ds.labels.length?ds.labels:["0:00"], [series("Party", ds.values.length?ds.values:[0])], "area")], "two-thirds", "Live graph · artifact windows in Players → Rotation"),
        card("Parse health", [keyVals([
          ["Lines parsed", data.parse_health.parsed, FN],["Dropped", data.parse_health.dropped, FN],
          ["Encounters", encounters.length, FN],["Boss", boss.length, FN],
          ["Idle", fmtDur(data.idle_s), null],
        ])], "third"),
      ])]),
      section("Powers", [row([
        card("Top party powers", [bars(partyPowers.slice(0,10).map(w=>w.name), [series("Damage", partyPowers.slice(0,10).map(w=>w.damage))], "horizontal")], "two-thirds", "Hover a bar for exact damage · full attack breakdown in Players"),
        card("Damage by category", [donut(partyCats.map(c=>c.cat), partyCats.map(c=>c.damage), "Damage")], "third"),
      ])]),
      section("Encounters", [row([card("Recent segments", [tbl([
        {label:"Encounter", values:recent.map(encLabel), kind:"primary"},
        {label:"Class", values:recent.map(e=>e.class), kind:"badge"},
        {label:"Duration", values:recent.map(e=>e.duration_s), kind:"number", fmt:FD},
        {label:"Damage", values:recent.map(e=>e.damage), kind:"bar", fmt:FC},
      ], Math.max(recent.length,1), false)], "full", "Segment by Encounter / Boss / 1m / 5m / 15m / Session in Encounters tab")])]),
    ]);
  }
  const rotationLang = () => dash([rotationSection()]);

  // ---------- party rotation (lanes approximation) ----------
  function rotationSection() {
    const vis = span > 0 ? span / (zoom / 100) : 0;
    const start = Math.min(rotStart, Math.max(0, span - vis)), end = start + vis;
    const BINS = 60, binS = vis > 0 ? vis / BINS : 1;
    const lanes = players.map(p => {
      const acts = p.activations.filter(a => rotCats.includes(catKey(a.category)) && a.t_rel >= start && a.t_rel < end);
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
      row([card("Lanes — activation damage per player", [
        smallMultiples(labels, lanes.map(l => series(l.p.name, l.bins)), 2)],
        "full", "OpenUI lane approximation of NW Hub rotation · bigger = more damage · " + fmtClock(start) + "–" + fmtClock(end))]),
      row([card("Lane summary", [tbl([
        { label: "Player", values: lanes.map(l => l.p.name), kind: "primary" },
        { label: "Activations", values: lanes.map(l => l.acts.length), kind: "number", fmt: FN, total: "sum" },
        { label: "Damage in window", values: lanes.map(l => l.damage), kind: "bar", fmt: FC, total: "sum" },
        { label: "🔵 CA casts", values: lanes.map(l => l.ca), kind: "number", fmt: FN },
        { label: "🟡 Crit casts", values: lanes.map(l => l.crit), kind: "number", fmt: FN },
        { label: "⚪ Deflected", values: lanes.map(l => l.defl), kind: "number", fmt: FN },
        { label: "Biggest cast", values: lanes.map(l => l.top) },
      ], Math.max(lanes.length, 1), true)], "full")]),
    ], "Legend: 🔵 Combat Advantage · 🟡 Crit · ⚪ Deflected (pale) · debuff glow/window not in snapshot data");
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
      ...sel.map(p => section(p.name, [kpis([
        kpi("DPS", p.dps, FC, "wall-clock"), kpi("Combat DPS", p.combat_dps, FC, "encounter time"),
        kpi("Total", p.damage, FC, fmtN(p.hits) + " hits"), kpi("Duration", p.duration_s, FD, "in-combat " + fmtDur(p.in_combat_s)),
        kpi("Crit", 100 * p.crit_rate, FP), kpi("Flank", 100 * p.ca_rate, FP, "avg mult " + p.avg_mult.toFixed(2) + "x"),
      ])])),
    ])];
    if (compareSub === "DPS Timeline") {
      const sliced = sel.map(p => {
        if (!enc) return p.timeline;
        const a = Math.floor(enc.start_rel / data.bucket_s), b = Math.ceil((enc.start_rel + enc.duration_s) / data.bucket_s);
        return p.timeline.slice(a, b);
      });
      const ds = sliced.map(v => downsample(v, data.bucket_s, 160, enc ? enc.start_rel : 0));
      const labels = ds.reduce((m, d) => (d.labels.length > m.length ? d.labels : m), []);
      sections.push(section("DPS Timeline", [row([card("DPS over time (" + data.bucket_s + "s buckets)",
        [timeSeries(labels.length ? labels : ["0:00"],
          sel.map((p, i) => series(p.name, ds[i] ? ds[i].values : [0])), "line")],
        "full", data.hasDetail ? "per-" + data.bucket_s + "s bucket DPS" : "live snapshot has no timeline yet")])]));
    } else if (compareSub === "Category Totals") {
      const cats = [...new Set(sel.flatMap(p => catTotals(p.powers).map(c => c.cat)))];
      sections.push(section("Category Totals", [row([card("Damage by category",
        [bars(cats.length ? cats : ["—"], sel.map(p => series(p.name,
          cats.map(c => (catTotals(p.powers).find(x => x.cat === c) || {}).damage || 0))), "horizontal", true)],
        "full")])]));
    } else if (compareSub === "Activations") {
      const acts = sel.flatMap(p => p.activations.map(a => ({ ...a, player: p.name })))
        .filter(a => compareActCat === "All" || catKey(a.category) === compareActCat)
        .filter(a => compareActPower === "All" || a.power === compareActPower)
        .sort((a, b) => a.t_rel - b.t_rel);
      const shown = acts.slice(0, 200);
      sections.push(section("Activations", [
        kpis(sel.map(p => kpi(p.name + " casts",
          p.activations.filter(a => compareActCat === "All" || catKey(a.category) === compareActCat).length, FN))),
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
    ], (enc ? "Focus: " + encLabel(enc) + " — all tabs rescoped" : "Whole log") +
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
          card("Top 8 powers", [leaderboard(
            top8.map(w => (w.pet ? "🐾 " : "") + w.name + " · " + fmtShare(w.damage, total)),
            top8.map(w => w.damage))], "two-thirds", "share of own damage"),
          card("Taken / shielded", [keyVals([
            ["Damage taken", p.incoming, FC], ["Shielded", p.shielded, FC],
            ["Healing done", p.healing, FC], ["Kills", p.kills, FN],
            ["Class", p.class], ["Handle", p.handle || "—"],
          ])], "third"),
        ]),
        row([card("Damage by category", [segBar(cats.map(c => c.cat), cats.map(c => c.damage))], "full")]),
      ]));
    } else if (tab === "Timeline & Powers") {
      const slice = enc
        ? p.timeline.slice(Math.floor(enc.start_rel / data.bucket_s), Math.ceil((enc.start_rel + enc.duration_s) / data.bucket_s))
        : p.timeline;
      const ds = downsample(slice, data.bucket_s, 160, enc ? enc.start_rel : 0);
      const acts = p.activations.filter(a => tlCats.includes("All") || tlCats.includes(catKey(a.category)) ||
        (tlCats.includes("Pets") && catKey(a.category) === "Pet"));
      const usage = new Map();
      acts.forEach(a => {
        const u = usage.get(a.power) || { power: a.power, cat: catKey(a.category), casts: 0, damage: 0 };
        u.casts++; u.damage += a.damage; usage.set(a.power, u);
      });
      const usageRows = [...usage.values()].sort((a, b) => b.casts - a.casts).slice(0, 30);
      // heatmap approx: top 15 powers x 12 time windows, activation counts
      const heatPowers = [...usage.values()].sort((a, b) => b.damage - a.damage).slice(0, 15);
      const W = 12, t0 = enc ? enc.start_rel : 0, t1 = enc ? enc.start_rel + enc.duration_s : Math.max(span, 1);
      const heatVals = [];
      heatPowers.forEach(u => {
        for (let i = 0; i < W; i++) {
          const a0 = t0 + (t1 - t0) * i / W, a1 = t0 + (t1 - t0) * (i + 1) / W;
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
        kpis([kpi("Activations", acts.length, FN, "categorized casts shown"),
          kpi("All activations", p.activations.length, FN), kpi("Hits (raw events)", p.hits, FN),
          kpi("Peak bucket DPS", Math.max(0, ...slice), FC, data.bucket_s + "s buckets")]),
        row([card(tlMode === "buff" ? "Buff timeline — CA / Crit cast rate (approx)" : "DPS timeline",
          [tlMode === "buff"
            ? timeSeries(buffDs.labels, [series("🔵 CA %", buffDs.ca), series("🟡 Crit %", buffDs.crit)], "line")
            : timeSeries(ds.labels, [series(p.name, ds.values)], "area")], "full",
          tlMode === "buff" ? "% of categorized casts with Combat Advantage / Crit per window (debuff uptime not in snapshot)"
            : data.hasDetail ? "per-" + data.bucket_s + "s bucket · hover for exact DPS" : "live snapshot has no timeline yet")]),
        row([card("Usage frequency", [tbl([
          { label: "Power", values: usageRows.map(u => u.power), kind: "primary" },
          { label: "Category", values: usageRows.map(u => u.cat), kind: "chip" },
          { label: "Activations", values: usageRows.map(u => u.casts), kind: "number", fmt: FN, total: "sum" },
          { label: "Damage", values: usageRows.map(u => u.damage), kind: "bar", fmt: FC, total: "sum" },
          { label: "Avg interval", values: usageRows.map(u => div(p.duration_s, u.casts)), kind: "number", fmt: FD },
        ], Math.max(usageRows.length, 1), true)], "full")]),
        row([card("Rotation heatmap (approx)", [
          heatmap(heatPowers.map(u => u.power),
            Array.from({ length: W }, (_, i) => fmtClock(t0 + (t1 - t0) * i / W)), heatVals)],
          "full", "activations per time window · top 15 powers")]),
        row([card("Biggest casts (raw drilldown approx)", [tbl([
          { label: "Time", values: recent.map(a => fmtClock(a.t_rel)) },
          { label: "Power", values: recent.map(a => a.power), kind: "primary" },
          { label: "Category", values: recent.map(a => catKey(a.category)), kind: "chip" },
          { label: "Damage", values: recent.map(a => a.damage), kind: "bar", fmt: FC },
          { label: "Base", values: recent.map(a => a.base), kind: "number", fmt: FC },
          { label: "Flags", values: recent.map(a => [a.flank ? "🔵 CA" : "", a.crit ? "🟡 Crit" : "", a.deflected ? "⚪ Deflected" : ""].filter(Boolean).join(" ") || "—") },
        ], Math.max(recent.length, 1), false)], "full")]),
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
          enc ? "per-power healing not rescoped by focus in snapshot" : "")]),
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
          enc ? "taken breakdown not rescoped by focus in snapshot" : "")]),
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
          [series("Shielded", rows.slice(0, 10).map(w => w.amount))], "horizontal")], "full")]),
        row([card("Shielding powers", [tbl([
          { label: "Power", values: rows.map(w => w.name), kind: "primary" },
          { label: "Amount", values: rows.map(w => w.amount), kind: "bar", fmt: FC, total: "sum" },
          { label: "%", values: rows.map(w => p.shielded ? 100 * w.amount / p.shielded : 0), kind: "number", fmt: FP, total: "sum" },
          { label: "Hits", values: rows.map(w => w.hits), kind: "number", fmt: FN, total: "sum" },
          { label: "Max", values: rows.map(w => w.max), kind: "number", fmt: FC },
        ], Math.max(rows.length, 1), true)], "full")]),
      ]));
    } else if (tab === "Timing") {
      // Approx: potential = base x best observed multiplier for that power.
      const acts = p.activations.filter(a => timingEnc || catKey(a.category) !== "Encounters");
      const best = new Map();
      acts.forEach(a => { if (a.base > 0) best.set(a.power, Math.max(best.get(a.power) || 0, a.damage / a.base)); });
      const byPower = new Map();
      acts.forEach(a => {
        const pot = a.base > 0 ? a.base * (best.get(a.power) || 1) : a.damage;
        const r = byPower.get(a.power) || { power: a.power, cat: catKey(a.category), casts: 0,
          first: a.t_rel, damage: 0, potential: 0, multSum: 0, multN: 0 };
        r.casts++; r.damage += a.damage; r.potential += Math.max(pot, a.damage);
        r.first = Math.min(r.first, a.t_rel);
        if (a.base > 0) { r.multSum += a.damage / a.base; r.multN++; }
        byPower.set(a.power, r);
      });
      const rows = [...byPower.values()].sort((a, b) => (b.potential - b.damage) - (a.potential - a.damage));
      const actual = sum(rows, r => r.damage), potential = sum(rows, r => r.potential);
      S.push(section("Timing (approx)", [
        kpis([kpi("Efficiency", potential ? 100 * actual / potential : 0, FP, "actual / potential"),
          kpi("Actual", actual, FC), kpi("Potential", potential, FC),
          kpi("Missed", Math.max(0, potential - actual), FC),
          kpi("Casts scored", acts.length, FN, timingEnc ? "incl. Encounters" : "Encounter powers excluded")]),
        row([card("Per-power timing", [tbl([
          { label: "Power", values: rows.map(r => r.power), kind: "primary" },
          { label: "Category", values: rows.map(r => r.cat), kind: "chip" },
          { label: "First cast", values: rows.map(r => fmtClock(r.first)) },
          { label: "Casts", values: rows.map(r => r.casts), kind: "number", fmt: FN, total: "sum" },
          { label: "Mult", values: rows.map(r => div(r.multSum, r.multN)), kind: "number", fmt: FM },
          { label: "Best mult", values: rows.map(r => best.get(r.power) || 0), kind: "number", fmt: FM },
          { label: "Damage", values: rows.map(r => r.damage), kind: "bar", fmt: FC, total: "sum" },
          { label: "Potential", values: rows.map(r => r.potential), kind: "number", fmt: FC, total: "sum" },
          { label: "Missed", values: rows.map(r => Math.max(0, r.potential - r.damage)), kind: "number", fmt: FC, total: "sum" },
        ], Math.max(rows.length, 1), true)], "full",
          "Approximation from activation base damage (flank/crit vs best observed multiplier) — not NW Hub's ±15s debuff-window model")]),
      ]));
    } else if (tab === "Positioning") {
      const caDamage = sum(p.powers, w => w.damage * w.ca_rate);
      const worst = [...p.powers].filter(w => w.hits > 20).sort((a, b) => a.ca_rate - b.ca_rate).slice(0, 20);
      S.push(section("Positioning — Combat Advantage", [
        kpis([kpi("CA rate", 100 * p.ca_rate, FP, "of counted hits"),
          kpi("Flank hits (approx)", p.ca_rate * p.hits, FN),
          kpi("CA damage (approx)", caDamage, FC, fmtShare(caDamage, total) + " of damage"),
          kpi("Non-CA damage (approx)", Math.max(0, total - caDamage), FC),
          kpi("Crit rate", 100 * p.crit_rate, FP)]),
        row([card("CA vs non-CA damage (approx)", [
          donut(["With CA", "Without CA"], [caDamage, Math.max(0, total - caDamage)], "Damage")], "half"),
          card("Notes", [keyVals([["CA-eligible basis", "powers with CA data"],
            ["Pet powers", petsIncluded ? "included" : "excluded"],
            ["Avg Mult", p.avg_mult, FM], ["Class", p.class]])], "half")]),
        row([card("Lowest CA powers (>20 hits)", [tbl([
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
          card("Incoming deaths timeline (cumulative)", [timeSeries(
            log.length ? log.map(d => fmtClock(d.t_rel)) : ["0:00"],
            [series("Deaths", log.length ? log.map((d, i) => i + 1) : [0])], "area")], "half",
            "each step = one death · killer in log below")]),
        row([card("Death log", [tbl([
          { label: "#", values: log.map((d, i) => i + 1), kind: "number", fmt: FN },
          { label: "Time", values: log.map(d => fmtClock(d.t_rel) + " (" + fmtDur(d.t_rel) + ")") },
          { label: "Encounter", values: log.map(d => d.encounter || "—"), kind: "primary" },
          { label: "Killer", values: log.map(d => d.killer || "—") },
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
        ["Class", (isBoss(e) ? "🔥 " : "") + e.class],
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
      { id: "classes", title: "Class detection (" + players.length + " players)",
        content: uiTable([{ label: "Player", values: players.map(p => p.name + (p.handle ? " @" + p.handle : "")) },
          { label: "Class", values: players.map(p => p.class) }]) },
      { id: "encounters", title: "Encounter summary (" + encounters.length + ")",
        content: uiTable([{ label: "Encounter", values: encounters.map(encLabel) },
          { label: "Class", values: encounters.map(e => e.class) },
          { label: "Duration", values: encounters.map(e => fmtDur(e.duration_s)) },
          { label: "Damage", values: encounters.map(e => Math.round(e.damage)), numeric: true }]) },
      { id: "parse", title: "Parse health",
        content: uiTable([{ label: "Field", values: ["Parsed", "Dropped", "Span", "Combat", "Idle", "Bucket"] },
          { label: "Value", values: [fmtN(data.parse_health.parsed), fmtN(data.parse_health.dropped),
            fmtDur(span), fmtDur(data.combat_time_s), fmtDur(data.idle_s), data.bucket_s + "s"] }]) },
    ];
    return accordionLang(items);
  }
  const exportJson = () => download("dpspulse-diagnostics.json",
    JSON.stringify({ file: shownName, parse_health: data.parse_health, detail: snap.detail || null,
      players: players.map(p => ({ name: p.name, handle: p.handle, class: p.class, damage: p.damage,
        dps: p.dps, combat_dps: p.combat_dps, hits: p.hits, deaths: p.deaths })) }, null, 2), "application/json");
  const exportBundle = () => download("dpspulse-improvement-bundle.json",
    JSON.stringify({ bundle: "dpspulse-improvement", file: shownName, parse_health: data.parse_health,
      span_s: span, combat_time_s: data.combat_time_s, idle_s: data.idle_s,
      dropped_samples: data.dropped_samples, unknown_powers: data.unknown_powers,
      types: data.types, flags: data.flags, pet_attribution: data.pet_attribution,
      encounters: encounters.map(e => ({ id: e.id, name: e.name, extra: e.extra, class: e.class,
        duration_s: e.duration_s, damage: e.damage })),
      note: "Single-JSON improvement bundle (no zip dependency)." }, null, 2), "application/json");

  // ---------- render ----------
  // Streaming build-in: each view remounts (key) and sections fade-up staggered
  // (OpenUI streaming feel); charts/tables/KPIs animate + hover via dashboard-library.
  const dashRenderer = (lang, key) => (
    <ThemeProvider key={key + "-" + mode} mode={mode} lightTheme={lightTheme} darkTheme={darkTheme}>
      <div className="dps-stream" style={{maxWidth:"1240px",margin:"0 auto",padding:"0 40px"}}>
        <Renderer response={lang} library={library} />
      </div>
    </ThemeProvider>
  );
  const uiRenderer = (lang, key) => (
    <UITheme key={key} mode={mode}><Renderer response={lang} library={openuiLibrary} /></UITheme>
  );
  const sortPill = (label, key) => pill(label + (sort.key === key ? (sort.dir === -1 ? " ↓" : " ↑") : ""),
    sort.key === key, () => setSort(sort.key === key ? { key, dir: -sort.dir } : { key, dir: key === "name" || key === "class" ? 1 : -1 }),
    { key: "sort-" + key, title: "Sort by " + label });

  const partyControls = () => {
    const rows = partyRows();
    return (
      <div>
        {encFilter.length > 0 && bar([
          <span key="b" style={{ fontSize: 13, fontWeight: 600, color: "#e8590c" }}>
            🔶 Filtered to {encFilter.map(id => { const e = encounters.find(x => x.id === id); return e ? encLabel(e) : "#" + id; }).join(", ")}
          </span>,
          pill("Clear filter", false, () => setEncFilter([]), { key: "clearf" }),
        ])}
        {bar([
          pill("Split Pets" + (splitPets ? " ✓" : ""), splitPets, () => setSplitPets(!splitPets),
            { key: "split", title: data.pets.length ? data.pets.length + " pet rows" : "no pet rows in snapshot" }),
          label13("Sort"),
          sortPill("# / Damage", "damage"), sortPill("Player", "name"), sortPill("Class", "class"),
          sortPill("DPS", "dps"), sortPill("Combat DPS", "combat_dps"), sortPill("Hits", "hits"),
          sortPill("Duration", "duration_s"),
          blackBtn("Compare (" + compareSel.length + ")", () => setView("compare"),
            { key: "cmp", disabled: compareSel.length < 2 }),
          compareSel.length < 2 && <span key="hint" style={{ fontSize: 12, color: muted }}>tick 2+ players to compare</span>,
        ])}
        {bar([label13("Open player / tick to compare"),
          ...rows.map(r => (
            <span key={r.key} style={{ display: "inline-flex", gap: 4, alignItems: "center" }}>
              {!r.pet && <input type="checkbox" checked={compareSel.includes(r.key)}
                onChange={() => toggleIn(compareSel, setCompareSel, r.key)}
                title={"Compare " + r.name} style={{ accentColor: "#6155e8", width: 16, height: 16 }} />}
              {pill(r.name, false, () => { const k = r.pet ? r.ownerKey : r.key; if (k) openPlayer(k); },
                { key: "open-" + r.key, title: r.pet ? "Pet of " + r.handle + " — opens owner" : "Open " + r.name })}
            </span>
          )),
        ])}
      </div>
    );
  };

  const rotationControls = () => {
    return bar([
          label13("Party Rotation · SHOW"),
          ...ROT_CATS.map(c => pill(c, rotCats.includes(c), () => toggleIn(rotCats, setRotCats, c), { key: "rot-" + c })),
          label13("Zoom"),
          pill("−", false, () => setZoom(Math.max(100, Math.round(zoom / 1.5))), { key: "z-" }),
          <span key="zp" style={{ fontSize: 13, fontWeight: 600 }}>{zoom}%</span>,
          pill("+", false, () => setZoom(Math.min(1600, Math.round(zoom * 1.5))), { key: "z+" }),
          pill("Fit", zoom === 100 && rotStart === 0, () => { setZoom(100); setRotStart(0); }, { key: "zfit" }),
          zoom > 100 && <input key="pan" type="range" min="0" max={Math.max(0, Math.round(span - span / (zoom / 100)))}
            value={Math.min(rotStart, Math.max(0, span - span / (zoom / 100)))}
            onChange={e => setRotStart(+e.target.value)} style={{ width: 160 }} title="Pan rotation window" />,
          <span key="legend" style={{ fontSize: 12, color: muted }}>
            <span style={{ color: "#3b82f6" }}>●</span> CA{" "}
            <span style={{ color: "#eab308" }}>●</span> Crit{" "}
            <span style={{ color: "#d6d3d1" }}>●</span> Deflected
          </span>,
        ]);
  };

  const compareControls = () => {
    const sel = comparePlayers();
    const actPowers = [...new Set(sel.flatMap(p => p.activations.map(a => a.power)))].sort();
    return (
      <div>
        {bar([pill("← Players", false, () => setView("party"), { key: "back" }),
          pill("Pets Included" + (comparePets ? " ✓" : ""), comparePets, () => setComparePets(!comparePets), { key: "pets" }),
          blackBtn("Export CSV", () => download("dpspulse-compare.csv", compareCsv(), "text/csv"), { key: "csv" }),
          label13(sel.map(p => p.name).join(" vs "))])}
        {focusChips(compareFocus, setCompareFocus)}
        {bar([label13("Compare"),
          ...["DPS Timeline", "Category Totals", "Activations", "Powers", "Per-Encounter"].map(t =>
            pill(t, compareSub === t, () => setCompareSub(t), { key: "sub-" + t }))])}
        {compareSub === "Activations" && bar([
          label13("Category"),
          ...["All", ...ROT_CATS, "Pet", "Proc"].map(c =>
            pill(c, compareActCat === c, () => setCompareActCat(c), { key: "ac-" + c })),
          <select key="pow" value={compareActPower} onChange={e => setCompareActPower(e.target.value)}
            style={{ fontFamily: "Inter, sans-serif", fontSize: 13, borderRadius: 999, padding: "6px 12px",
              border: "1px solid " + line, background: dark ? "#16161d" : "#fff", color: ink }}>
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
          pill("Pets Included" + (petsIncluded ? " ✓" : ""), petsIncluded, () => setPetsIncluded(!petsIncluded),
            { key: "pets", title: "Off = pet powers filtered out (approx)" }),
          blackBtn("Open in Simulator (copy powers)", () => copy(JSON.stringify({
            player: base.name, handle: base.handle, class: base.class,
            powers: p.powers.map(w => ({ name: w.name, category: catKey(w.category), pet: w.pet,
              hits: w.hits, damage: Math.round(w.damage), crit_rate: w.crit_rate, ca_rate: w.ca_rate })),
          }, null, 2), "Simulator powers"), { key: "sim" }),
          copied === "Simulator powers" && <span key="simok" style={{ fontSize: 12, color: muted }}>Copied — paste into Simulator Power Matching import ✓</span>,
          fewer && pill("+7 more", false, () => setFewer(false), { key: "more" })])}
        {focusChips(playerFocus, setPlayerFocus)}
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
          label13("Show"),
          ...["All", "Activated", ...ROT_CATS, "Pet", "Proc", "Pets"].map(c =>
            pill(c, tlCats.includes(c), () => {
              if (c === "All") setTlCats(["All"]);
              else if (c === "Activated") setTlCats(ROT_CATS);
              else toggleIn(tlCats.filter(x => x !== "All"), setTlCats, c);
            }, { key: "tl-" + c })),
        ])}
        {playerTab === "Timing" && bar([
          pill("Include Encounter powers" + (timingEnc ? " ✓" : ""), timingEnc, () => setTimingEnc(!timingEnc), { key: "te" }),
          <span key="tn" style={{ fontSize: 12, color: muted }}>approx — see note in table</span>,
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
          () => { setEncFilter(encChecked); setTab("dashboard"); setView("party"); },
          { key: "apply", disabled: !encChecked.length }),
        encFilter.length > 0 && pill("Clear filter", false, () => setEncFilter([]), { key: "cf" }),
      ])}
      {bar([label13("Segment by"),
        ...[["encounter", "Encounter (5s gap)"], ["boss", "Boss pull"], ["1m", "Time 1m"], ["5m", "Time 5m"], ["15m", "Time 15m"], ["session", "Session"]]
          .map(([k, l]) => pill(l, segMode === k, () => setSegMode(k), { key: "seg-" + k })),
        <span key="segn" style={{ fontSize: 12, color: muted }}>24h /combatlog 1: every fight segmented, idle gaps shown, click segment to filter</span>,
      ])}
      {bar(segments().map((g, i) => pill(
        (g.boss ? "🔥 " : "") + g.label + " · " + fmtDur(g.duration_s) + " combat · " + fmtC(g.damage) +
          (g.idle_before_s > 5 ? " · idle " + fmtDur(g.idle_before_s) + " before" : ""),
        encFilter.length === g.ids.length && g.ids.every(id => encFilter.includes(id)),
        () => { setEncFilter(g.ids); setTab("dashboard"); setView("party"); },
        { key: "segm-" + i, title: "Filter party to this segment" })))}
      {note("Click an encounter to filter the whole parser to it (banner + Clear on Players). Tick several, then “Filter party to checked” for multi-select. 🔥 = boss.")}
      {bar(encounters.map(e => (
        <span key={e.id} style={{ display: "inline-flex", gap: 4, alignItems: "center" }}>
          <input type="checkbox" checked={encChecked.includes(e.id)}
            onChange={() => toggleIn(encChecked, setEncChecked, e.id)}
            title={"Select " + encLabel(e)} style={{ accentColor: "#6155e8", width: 16, height: 16 }} />
          {pill(encLabel(e) + " · " + fmtDur(e.duration_s) + " · " + fmtC(e.damage),
            encFilter.length === 1 && encFilter[0] === e.id,
            () => { setEncFilter([e.id]); setTab("dashboard"); setView("party"); },
            { key: "enc-" + e.id, title: e.class + " · DPS " + fmtC(e.dps || div(e.damage, e.duration_s)) })}
        </span>
      )))}
    </div>
  );


  // NW Hub exact attack breakdown with power/class icons (host table, OpenUI tokens)
  const iconTable = (title, cols, rows, foot) => (
    <div style={{maxWidth:"1240px",margin:"16px auto 0",padding:"0 40px"}}>
      <div className="dps-card" style={{border:"1px solid "+line,borderRadius:16,overflow:"hidden",background:surface}}>
        <div style={{padding:"18px 20px 6px",fontWeight:700,fontSize:16,letterSpacing:"-0.015em"}}>{title}</div>
        <div style={{overflowX:"auto"}}><table style={{width:"100%",borderCollapse:"collapse",fontSize:14}}>
          <thead><tr>{cols.map(c=>{const label=typeof c==="string"?c:c.label;const sk=typeof c==="string"?null:c.sort;
            return <th key={label} className={sk?"dps-th":""} title={sk?"Sort by "+label:undefined}
              onClick={sk?()=>setSort(sort.key===sk?{key:sk,dir:-sort.dir}:{key:sk,dir:sk==="name"||sk==="class"?1:-1}):undefined}
              style={{textAlign:label==="Power"||label==="Player"||label==="Source"?"left":"right",padding:"10px 14px",color:sk&&sort.key===sk?accent:muted,fontWeight:600,fontSize:13,borderBottom:"1px solid "+line,whiteSpace:"nowrap"}}>{label}{sk&&sort.key===sk?(sort.dir===-1?" ↓":" ↑"):""}</th>;})}</tr></thead>
          <tbody>{rows}</tbody>
          {foot && <tfoot><tr>{foot.map((c,i)=><td key={i} style={{textAlign:i===0?"left":"right",padding:"12px 14px",fontWeight:700,borderTop:"2px solid "+line,whiteSpace:"nowrap"}}>{c}</td>)}</tr></tfoot>}
        </table></div>
      </div>
    </div>
  );
  const tdL={padding:"9px 14px",whiteSpace:"nowrap"}, tdR={padding:"9px 14px",textAlign:"right",whiteSpace:"nowrap",fontVariantNumeric:"tabular-nums"};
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
      <div style={{maxWidth:"1240px",margin:"16px auto 0",padding:"0 40px"}}>
        <div className="dps-card" style={{display:"flex",gap:16,alignItems:"center",border:"1px solid "+line,borderRadius:16,padding:"20px",background:surface}}>
          <ClassIcon cls={p.class} size={56}/>
          <div style={{flex:1}}><div style={{fontSize:24,fontWeight:700,letterSpacing:"-0.02em"}}>{p.name}{p.handle?" @"+p.handle:""}</div>
          <div style={{fontSize:14,color:muted,marginTop:2}}>{p.class} · <AnimatedNumber value={p.damage} format={fmtC}/> damage · <AnimatedNumber value={p.combat_dps} format={fmtC}/> Combat DPS · <AnimatedNumber value={p.hits}/> hits · {p.deaths} deaths</div></div>
          <span style={{background:accent,color:"#fff",borderRadius:999,padding:"7px 16px",fontSize:13,fontWeight:600}}>{p.class}</span>
        </div>
      </div>);
    let table=null;
    if(tab==="Damage Out"||tab==="Overview"){
      const rows=[...p.powers].sort((a,b)=>b.damage-a.damage).filter(w=>tab==="Overview"||dmgCat==="All"||catKey(w.category)===dmgCat);
      const shown=tab==="Overview"?rows.slice(0,8):rows;
      table=iconTable((tab==="Overview"?"Top 8 powers — attack breakdown":"Damage Out — "+rows.length+" powers"),
        ["Power","Category","Hits","Damage","%","Avg","Max","Crit","CA","Base"],
        shown.map((w,i)=>(<tr key={i} className="dps-row" title={w.name+" · "+catKey(w.category)+" · base "+fmtN(w.base)} style={{background:i%2?(dark?"#121218":"#fafafa"):"transparent"}}>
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
    return iconTable("Players — click a row for full attack breakdown · click a header to sort",
      [{label:"#",sort:"damage"},{label:"Player",sort:"name"},{label:"Class",sort:"class"},
       {label:"Damage",sort:"damage"},{label:"DPS",sort:"dps"},{label:"Combat DPS",sort:"combat_dps"},
       {label:"Hits",sort:"hits"},"Crit","CA",{label:"Duration",sort:"duration_s"}],
      rows.map((r,i)=>(<tr key={r.key} className="dps-row" onClick={()=>{const k=r.pet?r.ownerKey:r.key; if(k)openPlayer(k);}}
        style={{cursor:"pointer",background:i%2?(dark?"#121218":"#fafafa"):"transparent"}} title="Click to analyse">
        <td style={tdR}>{i+1}</td>
        <td style={tdL}><span style={{display:"inline-flex",gap:10,alignItems:"center"}}><ClassIcon cls={r.class} size={30}/>
          <span><span style={{fontWeight:600}}>{r.name}</span>{r.handle&&<span style={{display:"block",fontSize:11,color:muted}}>{r.pet?"→ ":"@"}{r.handle}</span>}</span></span></td>
        <td style={tdR}><span style={{border:"1px solid "+line,borderRadius:999,padding:"3px 10px"}}>{r.class}</span></td>
        <td style={{...tdR,fontWeight:700}}>{fmtC(r.damage)}</td><td style={tdR}>{fmtC(r.dps)}</td>
        <td style={tdR}>{fmtC(r.combat_dps)}</td><td style={tdR}>{fmtN(r.hits)}</td>
        <td style={tdR}>{fmtPct(r.crit_rate)}</td><td style={tdR}>{fmtPct(r.ca_rate)}</td><td style={tdR}>{fmtDur(r.duration_s)}</td></tr>)),
      ["","Total","",fmtC(sum(rows.filter(r=>!r.pet),r=>r.damage)),"","",fmtN(sum(rows.filter(r=>!r.pet),r=>r.hits)),"","",""]);
  }

  function compareIconTables() {
    const sel = comparePlayers();
    if (!sel.length) return null;
    return <div>{sel.map(p => {
      const rows = [...p.powers].sort((a,b)=>b.damage-a.damage).slice(0,8);
      return <div key={pkey(p)}>
        <div style={{maxWidth:"1240px",margin:"20px auto 0",padding:"0 40px",display:"flex",gap:12,alignItems:"center"}}>
          <ClassIcon cls={p.class} size={36}/>
          <div><div style={{fontSize:18,fontWeight:700}}>{p.name}{p.handle?" @"+p.handle:""}</div>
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
  const activeTab = fewer && tab === "diagnostics" ? "players" : tab;

  return (
    <div className="dps-root" style={{ background: paper, color: ink, minHeight: "100vh", fontSize: 14, lineHeight: 1.55 }}
      onDragOver={e => { if (!liveUrl) { e.preventDefault(); setDrag(true); } }}
      onDragLeave={() => setDrag(false)}
      onDrop={e => { if (!liveUrl) { e.preventDefault(); setDrag(false); onFile(e.dataTransfer.files[0]); } }}>
      <style>{HOST_CSS}</style>
      <div style={{ maxWidth: "1240px", margin: "0 auto", padding: "40px 40px 32px" }}>
        <div style={{ display: "flex", gap: 12, flexWrap: "wrap", alignItems: "center" }}>
          <div style={{ fontSize: 28, fontWeight: 700, letterSpacing: "-0.03em" }}>DPSPULSE</div>
          <div style={{ fontSize: 14, color: muted }}>Live combat, exact numbers{liveUrl ? <> · <span className="dps-live-dot"/> LIVE</> : ""}</div>
          <div style={{ flex: 1 }} />
          {snap && <span style={{ fontSize: 13, color: muted }}>
            {shownName} · {fmtN(lines)} lines · {fmtN(data.parse_health.parsed)} parsed, {fmtN(data.parse_health.dropped)} dropped
          </span>}
          {snap && !liveUrl && pill("Clear", false, () => {
            setSnap(null); setFileName(""); resetViews();
            setStatus("Drop a combat log to parse it locally.");
          }, { key: "clear" })}
          {pill(dark ? "☀ Light" : "🌙 Dark", false, () => setMode(dark ? "light" : "dark"), { key: "mode" })}
        </div>
        <div style={{ fontSize: 13, color: muted, padding: "8px 0 4px" }}>{status}</div>

        {!snap && !liveUrl && (
          <div style={{ border: "1.5px dashed " + (drag ? ink : line), borderRadius: 16, padding: "24px",
            margin: "16px 0", textAlign: "center", background: drag ? (dark ? "#16161d" : "#fafafa") : paper }}>
            <div style={{ fontSize: 16, fontWeight: 600 }}>Drop your .log here</div>
            <div style={{ fontSize: 13, color: muted, margin: "8px 0 16px" }}>
              Parsed in your browser — your file never leaves this device. No upload, no server.
            </div>
            {blackBtn("Choose combat log", () => fileRef.current.click(), { key: "choose" })}
            <input ref={fileRef} type="file" accept=".log,.txt" style={{ display: "none" }}
              onChange={e => onFile(e.target.files[0])} />
            {pct !== null && (
              <span style={{ marginLeft: 12, fontSize: 13 }}>
                Parsing… {pct}%{" "}
                {pill("Cancel", false, () => { workerRef.current && workerRef.current.terminate(); setPct(null); setStatus("Parse cancelled."); }, { key: "cancel" })}
              </span>
            )}
            <div style={{ fontSize: 12, color: muted, marginTop: 16, lineHeight: 1.6 }}>
              How to get a log: type <code>/combatlog 1</code> in game chat, play, then <code>/combatlog 0</code>.
              File: <code>Neverwinter/Live/logs/GameClient/combatlog_YYYY-MM-DD_HH-MM-SS.log</code>
            </div>
          </div>
        )}
        {!snap && liveUrl && note("Waiting for the DPSPULSE companion… keep companion.exe running and allow Local Network if asked.")}
        {snap && pct !== null && note("Parsing… " + pct + "%")}

        {snap && (
          <div>
            {bar([
              pill("Dashboard", activeTab === "dashboard",
                () => { setTab("dashboard"); }, { key: "t-dash" }),
              pill("Players (" + players.length + ")", activeTab === "players",
                () => { setTab("players"); }, { key: "t-players" }),
              pill("Encounters (" + encounters.length + ")", activeTab === "encounters",
                () => setTab("encounters"), { key: "t-enc" }),
              !fewer && pill("Diagnostics", activeTab === "diagnostics",
                () => setTab("diagnostics"), { key: "t-diag" }),
              fewer && pill("+7 more", false, () => setFewer(false), { key: "t-more" }),
              pill("Fewer tabs" + (fewer ? " ✓" : ""), fewer, () => setFewer(!fewer),
                { key: "t-fewer", title: "Hides Healing, Damage Taken, Shielding, Timing, Positioning, Other, Diagnostics" }),
              !liveUrl && pill("Choose another log", false, () => fileRef.current.click(), { key: "t-choose" }),
              <input key="file" ref={fileRef} type="file" accept=".log,.txt" style={{ display: "none" }}
                onChange={e => onFile(e.target.files[0])} />,
            ])}
            {!data.hasDetail && note("Waiting for combat data — full Players / Encounters / Diagnostics / Compare / Rotation views appear as lines arrive. In game: /combatlog 1")}
            {activeTab === "players" && view === "party" && partyControls()}
            {activeTab === "players" && view === "compare" && compareControls()}
            {activeTab === "players" && view === "player" && playerControls()}
            {activeTab === "encounters" && encountersControls()}
            {activeTab === "diagnostics" && bar([
              blackBtn("Export JSON", exportJson, { key: "xj" }),
              blackBtn("Download improvement bundle", exportBundle, { key: "xb" }),
              <span key="xn" style={{ fontSize: 12, color: muted }}>bundle = single JSON with dropped samples + unknown powers</span>,
            ])}
          </div>
        )}
      </div>

      {snap && activeTab === "dashboard" && dashRenderer(dashboardLang(), "dashboard")}
      {snap && activeTab === "players" && view === "party" && partyIconTable()}
      {snap && activeTab === "players" && view === "party" && dashRenderer(partyLang(), "party")}
      {snap && activeTab === "players" && view === "party" && data.hasDetail && (
        <div>
          <div style={{ maxWidth: "1240px", margin: "0 auto", padding: "0 32px" }}>{rotationControls()}</div>
          {dashRenderer(rotationLang(), "rotation")}
        </div>
      )}
      {snap && activeTab === "players" && view === "compare" && compareIconTables()}
      {snap && activeTab === "players" && view === "compare" && dashRenderer(compareLang(), "compare-" + compareSub)}
      {snap && activeTab === "players" && view === "player" && playerIconBreakdown()}
      {snap && activeTab === "players" && view === "player" && dashRenderer(playerLang(), "player-" + playerTab)}
      {snap && activeTab === "encounters" && dashRenderer(encountersLang(), "encounters")}
      {snap && activeTab === "diagnostics" && (
        <div>
          {dashRenderer(diagnosticsLang(), "diagnostics")}
          <div style={{ maxWidth: "1240px", margin: "0 auto", padding: "0 32px" }}>
            {uiRenderer(diagnosticsAccordionLang(), "diag-acc")}
          </div>
        </div>
      )}

      <div style={{ maxWidth: "1240px", margin: "0 auto", padding: "28px 40px", fontSize: 12, color: muted, lineHeight: 1.7 }}>
        DPS = damage / wall-clock duration (idle included) · Combat DPS = damage / sum of encounter durations
        the player was active in — one denominator everywhere. 🔥 boss · 🐾 pet · 🔵 Combat Advantage ·
        🟡 Crit · ⚪ Deflected. DPSPULSE is an unofficial fan tool, not affiliated with Cryptic Studios or
        Perfect World. Power/class icons via Official Neverwinter Wiki; layout inspired by NW Hub (nw-hub.com). Logs are parsed locally in your browser.
      </div>
    </div>
  );
}
createRoot(document.getElementById("app")).render(<App />);
