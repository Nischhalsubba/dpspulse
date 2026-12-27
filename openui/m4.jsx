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

const q = s => JSON.stringify(String(s ?? ""));
const arr = a => "[" + a.join(", ") + "]";
const strs = a => arr(a.map(q));
const nums = a => arr(a.map(v => Math.round(v * 1000) / 1000));
const B = v => v / 1e9, M = v => v / 1e6;
const mmss = s => Math.floor(s / 60) + "m " + String(Math.floor(s % 60)).padStart(2, "0") + "s";
const theme = { radius: "16px", radiusMd: "12px", radiusSm: "8px", spaceXs: "8px", spaceSm: "12px", spaceMd: "16px", spaceLg: "20px", spaceXl: "24px" };
const params = new URLSearchParams(location.search);
const liveUrl = params.get("live");

function profileLang(f, mode) {
  const me = f.players.find(p => p.name === "PlayerOne") || f.players[0] || {};
  const powers = (me.top_powers || []).map(p =>
    p.name + " " + (me.damage ? (100 * p.damage / me.damage).toFixed(1) : "0") + "%");
  const title = mode === "live" ? "LIVE paired" : "Parsed in your browser";
  const sub = (mode === "live"
    ? "Overlay connected · "
    : "Your file never leaves this device · ") +
    f.parse_health.parsed.toLocaleString() + " lines parsed, " + f.parse_health.dropped + " dropped · " +
    f.encounter.count + " encounters";
  return `
root = Stack([title, callout, tabs])
title = TextContent("Combat Log Parser", "large-heavy")
callout = Callout("success", ${q(title)}, ${q(sub)})
tabs = Tabs([tabProfile, tabPowers])
tabProfile = TabItem("profile", "Player profile", [tags])
tags = TagBlock(${strs([(me.name || "—") + (me.name === "PlayerOne" ? " (YOU)" : ""), "Damage " + B(me.damage || 0).toFixed(2) + "B", "Combat DPS " + M(me.combat_dps || 0).toFixed(2) + "M", "Crit " + Math.round(100 * (me.crit_rate || 0)) + "%", "CA " + Math.round(100 * (me.ca_rate || 0)) + "%", "Deaths " + (me.deaths || 0), "Hits " + (me.hits || 0).toLocaleString()])})
tabPowers = TabItem("powers", "Top powers", [powers])
powers = TagBlock(${strs(powers.length ? powers : ["—"])})
`;
}

function webLang(f) {
  const top = f.players.slice(0, 8);
  const party = f.players.reduce((a, p) => a + p.damage, 0);
  const me = f.players.find(p => p.name === "PlayerOne") || f.players[0] || {};
  const heal = [...f.players].sort((a, b) => b.healing - a.healing)[0] || {};
  const encs = (f.encounters && f.encounters.length ? f.encounters
    : [{ id: f.encounter.id, name: f.encounter.name, duration_s: f.encounter.elapsed_s, class: (f.encounter.state || "idle").toUpperCase() }]);
  const boss = encs.filter(e => e.class === "Boss").length;
  return `
root = Dashboard([filters, lead, main, detail, bosses])
$view = "all"
filters = FilterBar([ChipFilter($view, [{value: "all", label: "Party"}, {value: "boss", label: "Encounters"}, {value: "pets", label: "Party Rotation"}, {value: "compare", label: "Compare"}, {value: "diag", label: "Diagnostics"}]), CompareToggle(${q(liveUrl ? "LIVE paired" : "Upload · local WASM")}, true)])
lead = Section("", [Kpis([Kpi("Party damage (B)", ${B(party).toFixed(2)}, "number", null, null, ${q(f.encounter.count + " encounters · " + boss + " boss")}), Kpi("Combat time (min)", ${(f.combat_time_s ? f.combat_time_s / 60 : 0).toFixed(2)}, "number", null, null, "sum of encounter durations"), Kpi("Your Combat DPS (M)", ${M(me.combat_dps || 0).toFixed(2)}, "number", null, null, "damage / total encounter time"), Kpi("Top healing (B)", ${B(heal.healing || 0).toFixed(2)}, "number", null, null, ${q(heal.name || "")})])])
main = Section("Party", [Row([Card("Players", [Table([Column("Player", ${strs(top.map(p => p.name === "PlayerOne" ? "PlayerOne (YOU)" : p.name))}, "primary"), Column("Damage (B)", ${nums(top.map(p => B(p.damage)))}, "bar", "number"), Column("Combat DPS (M)", ${nums(top.map(p => M(p.combat_dps)))}, "number", "number"), Column("Crit %", ${nums(top.map(p => Math.round(100 * p.crit_rate)))}, "number", "percent"), Column("CA %", ${nums(top.map(p => Math.round(100 * p.ca_rate)))}, "number", "percent"), Column("Deaths", ${nums(top.map(p => p.deaths))}, "number", "number", null, "down")], 10, false)], "two-thirds", "Pets folded into owner"), Card("Damage leaderboard", [Leaderboard(${strs(top.slice(0, 5).map(p => p.name))}, ${nums(top.slice(0, 5).map(p => B(p.damage)))}, "number")], "third", "Damage (B)")])])
detail = Section("Party Rotation", [Row([Card("Diagnostics", [KeyValues([KeyValue("Lines parsed", ${f.parse_health.parsed}, "number"), KeyValue("Dropped lines", ${f.parse_health.dropped}, "number"), KeyValue("Encounters", ${f.encounter.count}, "number"), KeyValue("Boss encounters", ${boss}, "number")])], "half", "Parse health"), Card("Damage share", [SegmentedBar(${strs(top.slice(0, 5).map(p => p.name))}, ${nums(top.slice(0, 5).map(p => B(p.damage)))}, "number")], "half", "Damage (B)")])])
bosses = Section("Encounters", [Row([Card("Encounters", [Table([Column("Boss", ${strs(encs.map(e => "#" + e.id + " " + (e.name || "—")))}, "primary"), Column("Duration", ${strs(encs.map(e => mmss(e.duration_s || 0)))}), Column("Class", ${strs(encs.map(e => (e.class || "").toUpperCase()))}, "badge")], 10, false)], "full", "5s inactivity gap · Boss / Medium / Trash")])])
`;
}

function overlayLang(f) {
  const top = f.players.slice(0, 5);
  const me = f.players.find(p => p.name === "PlayerOne") || f.players[0] || {};
  const partyDps = f.players.reduce((a, p) => a + p.combat_dps, 0);
  return `
root = Dashboard([head, meter])
head = Section(${q((f.encounter.name || "Idle") + " · " + mmss(f.encounter.elapsed_s) + (liveUrl ? " · LIVE" : " · upload"))}, [Kpis([Kpi("Party DPS (M)", ${M(partyDps).toFixed(1)}, "number"), Kpi("Your crit %", ${Math.round(100 * (me.crit_rate || 0))}, "percent"), Kpi("Your CA %", ${Math.round(100 * (me.ca_rate || 0))}, "percent")])])
meter = Section("Meter", [Row([Card("Meter — Combat DPS (M)", [Leaderboard(${strs(top.map(p => p.name === "PlayerOne" ? "PlayerOne (YOU)" : p.name))}, ${nums(top.map(p => M(p.combat_dps)))}, "number")], "full")])])
`;
}

// Worker: WASM parse off main thread, chunked progress, terminate = cancel.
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

const emptySnap = { v: 1, seq: 0, type: "snapshot", encounter: { id: 0, name: "", elapsed_s: 0, state: "idle", count: 0 }, encounters: [], combat_time_s: 0, players: [], parse_health: { lines_per_sec: 0, parsed: 0, dropped: 0 } };

function App() {
  const [snap, setSnap] = React.useState(null);
  const [status, setStatus] = React.useState(liveUrl ? "Connecting live…" : "Drop a combat log to parse it locally.");
  const [pct, setPct] = React.useState(null);
  const [drag, setDrag] = React.useState(false);
  const workerRef = React.useRef(null);
  const fileRef = React.useRef(null);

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
        setSnap(m.snap); setPct(null);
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
        ws.onmessage = e => { const m = JSON.parse(e.data); if (m.type === "snapshot") { setSnap(m); setStatus("● Connected · Synced live · " + (m.parse_health?.parsed||0).toLocaleString() + " lines parsed"); } };
        ws.onerror = () => { try { ws.close(); } catch {} };
        ws.onclose = () => { if (!closed) { tries++; setStatus("○ Companion disconnected — retrying automatically… (is companion.exe running? Allow Local Network if asked)"); timer = setTimeout(connect, Math.min(5000, 500 * tries)); } };
      };
      connect();
      return () => { closed = true; clearTimeout(timer); if (ws) ws.close(); };
    }
    const src = params.get("src");
    if (src) {
      setStatus("Fetching " + src + " …");
      fetch(src).then(r => r.arrayBuffer()).then(buf => parseBuffer(buf, src.split("/").pop()))
        .catch(e => setStatus("Fetch failed: " + e.message));
    }
  }, []);

  const frame = snap || emptySnap;
  const btn = { background: "#111", color: "#fff", border: 0, borderRadius: 999, padding: "8px 18px", cursor: "pointer", fontFamily: "Inter, sans-serif", fontSize: 13 };
  const ghost = { ...btn, background: "#fff", color: "#111", border: "1px solid #ddd" };

  return (
    <div>
      <div style={{ maxWidth: "1400px", margin: "0 auto", padding: "24px 48px 0", fontFamily: "Inter, sans-serif" }}>
        <UITheme mode="light"><Renderer response={profileLang(frame, liveUrl ? "live" : "upload")} library={openuiLibrary} /></UITheme>
        {!liveUrl && (
          <div
            onDragOver={e => { e.preventDefault(); setDrag(true); }}
            onDragLeave={() => setDrag(false)}
            onDrop={e => { e.preventDefault(); setDrag(false); onFile(e.dataTransfer.files[0]); }}
            style={{ border: "1.5px dashed " + (drag ? "#111" : "#ccc"), borderRadius: 16, padding: "24px", margin: "16px 0", textAlign: "center", background: drag ? "#fafafa" : "#fff" }}>
            <div style={{ fontSize: 16, fontWeight: 600 }}>Drop your .log here</div>
            <div style={{ fontSize: 13, color: "#666", margin: "8px 0 16px" }}>
              Parsed in your browser — your file never leaves this device. No upload, no server.
            </div>
            <button style={btn} onClick={() => fileRef.current.click()}>Choose combat log</button>
            <input ref={fileRef} type="file" accept=".log,.txt" style={{ display: "none" }}
              onChange={e => onFile(e.target.files[0])} />
            {pct !== null && (
              <span style={{ marginLeft: 12, fontSize: 13 }}>
                Parsing… {pct}%{" "}
                <button style={ghost} onClick={() => { workerRef.current && workerRef.current.terminate(); setPct(null); setStatus("Parse cancelled."); }}>Cancel</button>
              </span>
            )}
            <div style={{ fontSize: 12, color: "#888", marginTop: 16, lineHeight: 1.6 }}>
              How to get a log: type <code>/combatlog 1</code> in game chat, play, then <code>/combatlog 0</code>.
              File: <code>Neverwinter/Live/logs/GameClient/combatlog_YYYY-MM-DD_HH-MM-SS.log</code>
            </div>
          </div>
        )}
        <div style={{ fontSize: 13, color: "#444", padding: "4px 0 12px" }}>{status}</div>
      </div>
      {snap && (
        <React.Fragment>
          <ThemeProvider mode="light" lightTheme={theme}>
            <Renderer response={webLang(frame)} library={library} />
          </ThemeProvider>
          <ThemeProvider mode="dark" darkTheme={theme}>
            <Renderer response={overlayLang(frame)} library={library} />
          </ThemeProvider>
        </React.Fragment>
      )}
    </div>
  );
}
createRoot(document.getElementById("app")).render(<App />);
