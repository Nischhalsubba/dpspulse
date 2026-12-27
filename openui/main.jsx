import React from "react";
import { createRoot } from "react-dom/client";
import { ThemeProvider, library } from "@openuidev/dashboard-library";
import { Renderer } from "@openuidev/react-lang";
import { openuiLibrary, ThemeProvider as UITheme, createTheme } from "@openuidev/react-ui";
import "@openuidev/react-ui/styles/index.css";
import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/inter/700.css";

const profile = `
root = Stack([title, callout, tabs])
title = TextContent("Combat Log Parser", "large-heavy")
callout = Callout("success", "LIVE paired", "Overlay connected · parse health good · 155,198 lines parsed, 22 dropped")
tabs = Tabs([tabProfile, tabPowers])
tabProfile = TabItem("profile", "Player profile", [radar, tags])
radar = RadarChart(["Crit %", "CA %", "Damage share %", "Survival", "Healing"], [Series("PlayerOne (YOU)", [46, 45, 35, 40, 10]), Series("PlayerTwo", [70, 63, 32, 80, 5])])
tags = TagBlock(["Ranger", "Combat DPS 2.2M", "Deaths 16", "Max hit 34.8M"])
tabPowers = TabItem("powers", "Top powers", [powers])
powers = TagBlock(["Infernal Pounce 12.4%", "Hindering Strike 10.2%", "Thorn Strike 9.2%", "Throw Caution 8.6%", "Thorn Ward 8.0%"])
`;


const web = `
root = Dashboard([filters, lead, main, detail, bosses])
$view = "all"
filters = FilterBar([ChipFilter($view, [{value: "all", label: "Party"}, {value: "boss", label: "Encounters"}, {value: "pets", label: "Party Rotation"}, {value: "compare", label: "Compare"}, {value: "diag", label: "Diagnostics"}]), CompareToggle("LIVE paired", true)])
lead = Section("", [Kpis([Kpi("Party damage (B)", 14.6, "number", null, null, "37 encounters · 9 boss"), Kpi("Combat time (min)", 43.45, "number", null, null, "of 68m 09s logged"), Kpi("Your Combat DPS (M)", 2.2, "number", null, null, "damage / encounter time"), Kpi("Top healing (B)", 1.21, "number", null, null, "PlayerSix · Bard")])])
main = Section("Party", [Row([Card("Players", [Table([Column("Player", ["PlayerOne (YOU)", "PlayerTwo", "PlayerThree", "PlayerFour", "PlayerTen"], "primary"), Column("Class", ["Ranger", "Wizard", "Ranger", "Warlock", "Rogue"], "chip"), Column("Damage (B)", [5.09, 4.63, 2.68, 1.14, 1.04], "bar", "number"), Column("Combat DPS (M)", [2.2, 2.6, 1.4, 0.9, 0.8], "number", "number"), Column("Crit %", [46, 70, 0, 0, 0], "number", "percent"), Column("Deaths", [16, 0, 0, 0, 0], "number", "number", null, "down")], 10, false)], "two-thirds", "Pets folded into owner"), Card("Damage leaderboard", [Leaderboard(["PlayerOne", "PlayerTwo", "PlayerThree", "PlayerFour", "PlayerTen"], [5.09, 4.63, 2.68, 1.14, 1.04], "number")], "third", "Damage (B)")])])
detail = Section("Party Rotation", [Row([Card("Party DPS (M)", [TimeSeries(["0:00", "1:00", "2:00", "3:00", "4:00", "5:00", "6:00"], [Series("Party", [4.1, 6.8, 5.2, 9.4, 6.1, 8.9, 5.5])], "area", "number", null, [Reference("Target", 8)], null, [Marker("Artifact call", "3:00"), Marker("Artifact call", "5:00")])], "two-thirds", "Artifact-call windows marked"), Card("Your damage by category", [Donut(["Encounter", "Mount", "At-Will", "Pet", "Other"], [35, 23, 18, 14, 10], "percent", "Share")], "third")]), Row([Card("Damage share", [SegmentedBar(["PlayerOne", "PlayerTwo", "PlayerThree", "PlayerFour", "PlayerTen"], [5.09, 4.63, 2.68, 1.14, 1.04], "number")], "half", "Damage (B)"), Card("Diagnostics", [KeyValues([KeyValue("Lines parsed", 155198, "number"), KeyValue("Dropped lines", 22, "number"), KeyValue("Encounters", 37, "number"), KeyValue("Boss encounters", 9, "number")])], "half", "Parse health")])])
bosses = Section("Encounters", [Row([Card("Encounters", [Table([Column("Boss", ["Herleifr the Everlasting", "Hunang", "Oddgeir", "Illithilich"], "primary"), Column("Duration", ["6m 48s", "6m 06s", "3m 05s", "11s"]), Column("Result (detected)", ["BOSS", "WIPE?", "KILL", "BOSS"], "badge")], 10, false)], "full")])])
`;

const overlay = `
root = Dashboard([head, meter])
head = Section("Herleifr the Everlasting · 04:12 · LIVE", [Kpis([Kpi("Party DPS (M)", 8.9, "number"), Kpi("Your crit %", 46, "percent"), Kpi("Your CA %", 45, "percent")])])
meter = Section("Artifact call active", [Row([Card("Meter — Combat DPS (M)", [Leaderboard(["PlayerTwo", "PlayerOne (YOU)", "PlayerThree", "PlayerFour (dead)", "PlayerTen"], [2.6, 2.2, 1.4, 0.9, 0.8], "number")], "full")])])
`;

// OpenUI streaming build-in
function StreamingProfile(){
  const [n,setN]=React.useState(0);
  const lines=profile.trim().split("\n");
  React.useEffect(()=>{const t=setInterval(()=>setN(v=>{if(v>=lines.length){clearInterval(t);return v;}return v+2;}),350);return ()=>clearInterval(t);},[]);
  return <UITheme mode="light"><Renderer response={lines.slice(0,n).join("\n")} library={openuiLibrary} isStreaming={n<lines.length} /></UITheme>;
}
createRoot(document.getElementById("profile")).render(<div style={{maxWidth:"1400px",margin:"0 auto",padding:"24px 48px 0"}}><StreamingProfile/></div>);
function StreamingWeb(){
  const [n,setN]=React.useState(0);
  const lines=web.trim().split("\n");
  React.useEffect(()=>{const t=setInterval(()=>setN(v=>{if(v>=lines.length){clearInterval(t);return v;}return v+1;}),450);return ()=>clearInterval(t);},[]);
  return <ThemeProvider mode="light" lightTheme={{radius:"16px",radiusMd:"12px",radiusSm:"8px",spaceXs:"8px",spaceSm:"12px",spaceMd:"16px",spaceLg:"20px",spaceXl:"24px"}}><Renderer response={lines.slice(0,n).join("\n")} library={library} isStreaming={n<lines.length} /></ThemeProvider>;
}
createRoot(document.getElementById("web")).render(<StreamingWeb/>);
createRoot(document.getElementById("overlay")).render(
  <ThemeProvider mode="dark" darkTheme={{radius:"16px",radiusMd:"12px",radiusSm:"8px",spaceXs:"8px",spaceSm:"12px",spaceMd:"16px",spaceLg:"20px",spaceXl:"24px"}}><Renderer response={overlay} library={library} /></ThemeProvider>
);
