# OpenUI — Learned & Installed (2026-12-27)

User asked Muse to learn everything about OpenUI and install its MCP
server if it has one.

## Install result

- **No official OpenUI MCP server for agents.** OpenUI's own docs page
  "Coding Agent Setup" (openui.com/docs/mcp) offers an **Agent Skill**
  instead. MCP in OpenUI means the opposite direction: dashboards can
  *consume* MCP servers' tools (`defineDashboard({ mcp })`, read-only
  tools offered by default).
- **Installed the official Agent Skill**: `thesysdev/skills` →
  `~/workspace/custom-skills/openui/` (SKILL.md + 24 reference files,
  4,799 lines, markdown only — inspected, no scripts). Verified
  discoverable via skill search. Canonical install command:
  `npx skills add thesysdev/skills --skill openui`.
- Third-party MCP wrappers exist (mcp.ai OpenUI Cloud, gitmcp docs) —
  not official, not installed.

## What OpenUI is

Full-stack generative UI framework (Thesys, MIT core). Model writes
**OpenUI Lang** — compact line-oriented language, ~67% fewer tokens than
JSON — using only components in a registered **component library**
(Zod-typed props). A streaming **renderer** draws it as tokens arrive.
Server generates the system prompt from the library spec.

Renderers: React (most mature), Vue 3, Svelte 5, Angular, SwiftUI,
Jetpack Compose, plus channels (Slack/Teams/Discord/Telegram/WhatsApp
interactive cards), email templates, assistant-ui/CopilotKit/LangChain
integrations, A2UI protocol support.

Packages: `@openuidev/lang-core` (parser/prompt/runtime, framework-free),
`react-lang` / `vue-lang` / `svelte-lang` / `angular-lang`,
`react-ui` (AgentInterface chat + default components), `react-headless`,
`dashboard-library` (46 dashboard components), `server` (+ Python
`openui-server`), `cli` (create/generate/deploy/generate-api-key),
`devtools`, `observability-cloud`, `channels`, `langchain`, `a2ui`.

## OpenUI Cloud / Gateway

- Gateway `https://api.thesys.dev/v1`, OpenAI-compatible, hundreds of
  models, provider failover, **Autofix** repairs invalid OpenUI Lang
  while streaming, no markup on token pricing, BYOK supported, free
  models for dev (e.g. `google/gemini-4-neon-free`), free web/image
  search quotas. Credits pay for paid models/Autofix/tools.
- API key `THESYS_API_KEY` server-side only; browser gets per-user token.
  Only the user creates keys (CLI `generate-api-key` or Console).
- Reliability console: monitor/debug/Autofix tabs, suggested fixes,
  observability SDK for real failure rates.

## Dashboards (the part we care about)

- Agent builds a dashboard once from a prompt; user reopens/filters/
  refreshes with **no further model call** — queries re-run data tools.
- Two models: chat agent decides when; dashboard model (in
  `defineDashboard`) writes queries/layout/filters, explores data via
  tool rounds (default cap 20) before saving.
- Data tools = server functions returning JSON (description, parameters,
  example output, execute); or MCP client passed as `mcp`. OpenUI never
  connects to your DB itself. Generated scripts run in a sandboxed JS
  interpreter (no network/file access) on your server.
- Stored in OpenUI Cloud, shareable/editable, `appId` separates apps.
- Requires `@openuidev/server` + `react-ui` + `react-lang` +
  `dashboard-library`, spec generated via CLI before dev/build.

## Fit for Neverwinter tracker

- v1: design language + component taxonomy only (prototype v2).
  Runtime generative dashboards need API key + server + model — against
  local-only/low-RAM/exact-numbers.
- Phase 2 "Ask mode": defineDashboard with our component library +
  data tools over local log aggregates (encounters, players, powers),
  instructions encoding DPS definitions; or expose our parser as an
  MCP server that OpenUI dashboards (and any MCP client) can call —
  read-only tools: list_encounters, player_stats, power_breakdown.
- Skill now installed, so future OpenUI work follows official playbook:
  trust installed package types > repo > docs llms.txt.

## Full site sweep (2026-12-27, user asked if ALL pages seen)

Nav: OpenUI OSS, OpenUI Cloud (Reliability, Review; + Gateway, Pricing),
Demos, Dashboards, Resources mega-menu, Documentation, GitHub.
Resources: Demos (Sales Dashboard, Open Intelligent UI, F1 Dashboard,
Trip Planner), Labs (One-shot assistants, AppLess, OUI-1, OpenClaw OS),
Integrations, Benchmarks, Pricing, Blogs, Champions.
Demos page: 22 cards — 5 featured first-party (+ HN Times), 2 playgrounds,
13 community (Curio, Windshift, AI Native Dashboard, OpenUI Sports, Learnify).
Cookbooks (4): Conversational analytics, Document comparison,
Booking assistant, Nebius Token Factory.
Docs sections: OpenUI Lang, Build Agents/Agent Interface, Dashboards,
Surfaces, Gateway, Reliability, Review, API Reference, Integrations.
No changelog page; community = Discord/GitHub/X/YouTube/Champions.
Relevant missed patterns: One-shot assistants (respond-as-you-type,
overlay UX), Agent Interface SDK (ready streaming surface),
dashboard freshness "Updated" + Export + period picker affordances.
Not exhaustively opened: individual blog posts, every docs leaf,
inside-demo interactions.

## Design v5 (2026-12-27) — best UI from full dig
All 46 dashboard components catalogued with exact props. v5 uses:
FilterBar chips, Kpis with hints, Table bar+chip+badge columns,
Leaderboard, TimeSeries area + Marker artifact calls + Reference target,
Donut categories, SegmentedBar share, KeyValues diagnostics,
badge KILL/WIPE/BOSS. Screenshot design-v5-openui-best.png.
Next layer available: @openuidev/react-ui (Tabs, Accordion, RadarChart,
RadialChart, Steps, Callout, Tag, EditableTable) — still 100% OpenUI;
intelligent-ui Timer/SegmentedControl patterns for overlay (young pkg);
browser-bundle for embed demo only; AgentInterface phase-2 Ask mode.
Live mode pattern: Query("live_snapshot", {}, {rows: []}, 30).

## UI approved 2026-12-27
v15 approved by user ("ok nice i like UI now lets move to another stage"): NW Hub layout, OpenUI library only, Inter everywhere (host must load Inter; dashboard lib inherits page font), streaming build-in, aligned containers. Demo demo-v15.html.
