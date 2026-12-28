# DPSPULSE

Live combat, exact numbers.

Neverwinter live combat tracker: Rust parser core (native + WASM), localhost companion tailing the combat log and streaming snapshots, egui overlay, and OpenUI web dashboard (upload parsed in-browser, file never leaves device).

## Layout
- `core/` parser + aggregator, zero deps, WASM-safe
- `companion/` log tailer + localhost WebSocket snapshots + replay
- `overlay/` egui meter (add Inter font to overlay/assets/)
- `openui/` web UI source (OpenUI components, Inter)
- `web/` WASM verification
- Docs: PLAN.md, GAME-AND-LOG.md, NW-HUB-ENGINE.md, NW-HUB-CLONE-SPEC.md, BRANDING.md

Golden tests skip unless `DPSPULSE_GOLDEN_LOG=/path/to/combatlog.log` is set (logs are never committed).

Unofficial fan project, not affiliated with Cryptic Studios / Arc Games.

## License

DPSPULSE is released under the [MIT License](LICENSE).

## Code signing

Windows code signing is being set up through the SignPath Foundation free
open-source program. See [CODE_SIGNING.md](CODE_SIGNING.md) for the signing
policy and verification steps. Until signing is approved and configured,
release builds are unsigned.

## First open
DPSPULSE starts by itself from your remembered GameClient folder: past fights parse into **History**, new combat records in **Live**. Use **Open Past Log…** (or drag & drop a `.log`) for any older file.
Windows SmartScreen may show “More info → Run anyway” for a new unsigned build — that popup is from Windows, not DPSPULSE; only code-signing removes it fully.
