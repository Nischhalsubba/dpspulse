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
import FRAMES from "./frames.json";

const q = s => JSON.stringify(String(s ?? ""));
const arr = a => "[" + a.join(", ") + "]";
const strs = a => arr(a.map(q));
const nums = a => arr(a.map(v => Math.round(v * 1000) / 1000));
const B = v => v / 1e9, M = v => v / 1e6;
const mmss = s => Math.floor(s / 60) + "m " + String(Math.floor(s % 60)).padStart(2, "0") + "s";

function profileLang(f) {
  const me = f.players.find(p => p.name === "PlayerOne") || f.players[0] || {};
  const powers = (me.top_powers || []).map(p =>
    p.name + " " + (me.damage ? (100 * p.damage / me.damage).toFixed(1) : "0") + "%");
  return `
root = Stack([title, callout, tabs])
title = TextContent("Combat Log Parser", "large-heavy")
callout = Callout("success", ${q("LIVE replay · " + (f.encounter.name || "idle") + " · encounter " + f.encounter.id + "/" + f.encounter.count)}, ${q("Parse health · " + f.parse_health.parsed.toLocaleString() + " lines parsed, " + f.parse_health.dropped + " dropped · " + Math.round(f.parse_health.lines_per_sec) + " lines/sec")})
tabs = Tabs([tabProfile, tabPowers])
tabProfile = TabItem("profile", "Player profile", [tags])
tags = TagBlock(${strs(["PlayerOne (YOU)", "Damage " + B(me.damage || 0).toFixed(2) + "B", "Combat DPS " + M(me.combat_dps || 0).toFixed(2) + "M", "Crit " + Math.round(100 * (me.crit_rate || 0)) + "%", "CA " + Math.round(100 * (me.ca_rate || 0)) + "%", "Deaths " + (me.deaths || 0), "Hits " + (me.hits || 0).toLocaleString()])})
tabPowers = TabItem("powers", "Top powers", [powers])
powers = TagBlock(${strs(powers.length ? powers : ["—"])})
`;
}

function webLang(f, history) {
  const top = f.players.slice(0, 8);
  const party = f.players.reduce((a, p) => a + p.damage, 0);
  const me = f.players.find(p => p.name === "PlayerOne") || {};
  const heal = [...f.players].sort((a, b) => b.healing - a.healing)[0] || {};
  const labels = history.map((_, i) => String(i));
  const dpsHist = history.map(h => M(h.players.reduce((a, p) => a + p.combat_dps, 0)));
  return `
root = Dashboard([filters, lead, main, detail, bosses])
$view = "all"
filters = FilterBar([ChipFilter($view, [{value: "all", label: "Party"}, {value: "boss", label: "Encounters"}, {value: "pets", label: "Party Rotation"}, {value: "compare", label: "Compare"}, {value: "diag", label: "Diagnostics"}]), CompareToggle("LIVE paired", true)])
lead = Section("", [Kpis([Kpi("Party damage (B)", ${B(party).toFixed(2)}, "number", null, null, ${q(f.encounter.count + " encounters so far")}), Kpi(${q("Encounter · " + (f.encounter.name || "—"))}, ${f.encounter.id}, "number", null, null, ${q(mmss(f.encounter.elapsed_s) + " · " + f.encounter.state)}), Kpi("Your Combat DPS (M)", ${M(me.combat_dps || 0).toFixed(2)}, "number", null, null, "damage / encounter time"), Kpi("Top healing (B)", ${B(heal.healing || 0).toFixed(2)}, "number", null, null, ${q(heal.name || "")})])])
main = Section("Party", [Row([Card("Players", [Table([Column("Player", ${strs(top.map(p => p.name === "PlayerOne" ? "PlayerOne (YOU)" : p.name))}, "primary"), Column("Damage (B)", ${nums(top.map(p => B(p.damage)))}, "bar", "number"), Column("Combat DPS (M)", ${nums(top.map(p => M(p.combat_dps)))}, "number", "number"), Column("Crit %", ${nums(top.map(p => Math.round(100 * p.crit_rate)))}, "number", "percent"), Column("CA %", ${nums(top.map(p => Math.round(100 * p.ca_rate)))}, "number", "percent"), Column("Deaths", ${nums(top.map(p => p.deaths))}, "number", "number", null, "down")], 10, false)], "two-thirds", "Pets folded into owner · live"), Card("Damage leaderboard", [Leaderboard(${strs(top.slice(0, 5).map(p => p.name))}, ${nums(top.slice(0, 5).map(p => B(p.damage)))}, "number")], "third", "Damage (B)")])])
detail = Section("Party Rotation", [Row([Card("Party Combat DPS (M)", [TimeSeries(${strs(labels)}, [Series("Party", ${nums(dpsHist)})], "area", "number")], "two-thirds", "Replay history"), Card("Diagnostics", [KeyValues([KeyValue("Lines parsed", ${f.parse_health.parsed}, "number"), KeyValue("Dropped lines", ${f.parse_health.dropped}, "number"), KeyValue("Lines / sec", ${Math.round(f.parse_health.lines_per_sec)}, "number"), KeyValue("Encounters", ${f.encounter.count}, "number"), KeyValue("Snapshot seq", ${f.seq}, "number")])], "third", "Parse health")]), Row([Card("Damage share", [SegmentedBar(${strs(top.slice(0, 5).map(p => p.name))}, ${nums(top.slice(0, 5).map(p => B(p.damage)))}, "number")], "full", "Damage (B)")])])
bosses = Section("Encounters", [Row([Card("Current encounter", [Table([Column("Boss", ${strs([f.encounter.name || "—"])}, "primary"), Column("Elapsed", ${strs([mmss(f.encounter.elapsed_s)])}), Column("State", ${strs([(f.encounter.state || "idle").toUpperCase()])}, "badge")], 10, false)], "full")])])
`;
}

function overlayLang(f) {
  const top = f.players.slice(0, 5);
  const me = f.players.find(p => p.name === "PlayerOne") || {};
  const partyDps = f.players.reduce((a, p) => a + p.combat_dps, 0);
  return `
root = Dashboard([head, meter])
head = Section(${q((f.encounter.name || "Idle") + " · " + mmss(f.encounter.elapsed_s) + " · LIVE")}, [Kpis([Kpi("Party DPS (M)", ${M(partyDps).toFixed(1)}, "number"), Kpi("Your crit %", ${Math.round(100 * (me.crit_rate || 0))}, "percent"), Kpi("Your CA %", ${Math.round(100 * (me.ca_rate || 0))}, "percent")])])
meter = Section("Meter", [Row([Card("Meter — Combat DPS (M)", [Leaderboard(${strs(top.map(p => p.name === "PlayerOne" ? "PlayerOne (YOU)" : p.name))}, ${nums(top.map(p => M(p.combat_dps)))}, "number")], "full")])])
`;
}

const theme = { radius: "16px", radiusMd: "12px", radiusSm: "8px", spaceXs: "8px", spaceSm: "12px", spaceMd: "16px", spaceLg: "20px", spaceXl: "24px" };
const liveUrl = new URLSearchParams(location.search).get("live");

function App() {
  const [idx, setIdx] = React.useState(0);
  const [playing, setPlaying] = React.useState(true);
  const [liveFrame, setLiveFrame] = React.useState(null);
  const [streamed, setStreamed] = React.useState(0);
  const histRef = React.useRef([]);

  // streaming-in first (profile lines), then playback
  React.useEffect(() => {
    const t = setInterval(() => setStreamed(v => {
      if (v >= 12) { clearInterval(t); return v; } return v + 2;
    }), 300);
    return () => clearInterval(t);
  }, []);

  React.useEffect(() => {
    if (liveUrl) {
      const ws = new WebSocket(liveUrl);
      ws.onmessage = e => {
        const m = JSON.parse(e.data);
        if (m.type === "snapshot") setLiveFrame(m);
      };
      return () => ws.close();
    }
    if (!playing || streamed < 12) return;
    const t = setInterval(() => setIdx(v => (v >= FRAMES.length - 1 ? v : v + 1)), 250);
    return () => clearInterval(t);
  }, [playing, streamed]);

  const frame = liveUrl ? (liveFrame || FRAMES[0]) : FRAMES[idx];
  histRef.current = liveUrl ? [...histRef.current.slice(-40), frame] : FRAMES.slice(Math.max(0, idx - 40), idx + 1);
  const prof = profileLang(frame).trim().split("\n").slice(0, streamed).join("\n");

  return (
    <div>
      <div style={{ maxWidth: "1400px", margin: "0 auto", padding: "24px 48px 0" }}>
        <UITheme mode="light"><Renderer response={prof} library={openuiLibrary} isStreaming={streamed < 12} /></UITheme>
        {!liveUrl && (
          <div style={{ display: "flex", gap: 12, alignItems: "center", padding: "12px 0", fontFamily: "Inter, sans-serif", fontSize: 13 }}>
            <button onClick={() => { if (idx >= FRAMES.length - 1) setIdx(0); setPlaying(!playing); }}
              style={{ background: "#111", color: "#fff", border: 0, borderRadius: 999, padding: "6px 16px", cursor: "pointer", fontFamily: "Inter, sans-serif" }}>
              {playing && idx < FRAMES.length - 1 ? "Pause" : idx >= FRAMES.length - 1 ? "Replay" : "Play"}
            </button>
            <input type="range" min="0" max={FRAMES.length - 1} value={idx}
              onChange={e => { setIdx(+e.target.value); setPlaying(false); }} style={{ flex: 1 }} />
            <span>Frame {idx + 1}/{FRAMES.length} · 4/sec · replay 100×</span>
          </div>
        )}
        {liveUrl && <div style={{ fontFamily: "Inter, sans-serif", fontSize: 13, padding: "12px 0" }}>Live mode: {liveUrl}</div>}
      </div>
      <ThemeProvider mode="light" lightTheme={theme}>
        <Renderer response={webLang(frame, histRef.current)} library={library} />
      </ThemeProvider>
      <ThemeProvider mode="dark" darkTheme={theme}>
        <Renderer response={overlayLang(frame)} library={library} />
      </ThemeProvider>
    </div>
  );
}
createRoot(document.getElementById("app")).render(<App />);
