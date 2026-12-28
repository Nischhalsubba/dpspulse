# DPSPULSE Tauri app

Tauri v2 shell (`src-tauri/`, bin `DPSPULSE`, no console on Windows) around the
existing `nw-companion`: remembered log source auto-starts tailing, detailed
snapshots stream over `ws://127.0.0.1:17321/?code=…` (pairing code per launch,
port falls back +20 if busy). Config is shared with the egui GUI:
`%APPDATA%/DPSPULSE/config.txt` (`folder\t…`/`file\t…`, `mode\t…`, `config-v2`;
default mode `existing` = parse existing into Past Log + record live).
Failures are log-only (`%APPDATA%/DPSPULSE/dpspulse.log`), never a popup.
Second launch focuses the existing window (single-instance plugin).

## Frontend contract

Build output goes to `tauri-app/dist/` (`frontendDist: ../dist`, currently a
placeholder `index.html`). `withGlobalTauri: true`, so:

```js
const b = await window.__TAURI__.core.invoke('bootstrap');
// { live_url, port, code, source, source_kind, source_path, mode }
// source null = first run -> prompt choose_folder. port 0 = WS bind failed.
const ws = new WebSocket(b.live_url); // detailed snapshots at 1Hz, incl. past
```

Commands (mutators return the fresh bootstrap object):

| command | args | returns |
|---|---|---|
| `bootstrap` | — | bootstrap object |
| `choose_folder` | — | bootstrap (unchanged if picker cancelled) |
| `open_past_log` | — | bootstrap; parses file into Past Log + watches it, Live totals preserved |
| `set_mode` | `{mode: "live"\|"existing"\|"last-fight"}` | bootstrap / error string |
| `pause_past` | `{paused: bool}` | bootstrap; resume catches up missed lines |
| `reset_live` | — | bootstrap |
| `toggle_overlay` | — | `bool` new visibility; overlay window loads `index.html#overlay`, always-on-top, transparent, no decorations |
| `open_web_sync` | — | URL opened (`dpspulse.vercel.app/?live=…`); only place a browser opens |
| `quit` | — | — |

Live always records from EOF (existing content only ever lands in Past Log);
restarting the source preserves Live totals. CSP allows
`connect-src ws://127.0.0.1:*`.

## Build

```sh
# frontend first (must populate tauri-app/dist/), then:
cargo tauri build --manifest-path src-tauri/Cargo.toml   # or cargo build --release
```

Linux dev needs WebKitGTK 4.1 + GTK 3 dev packages for `cargo check`;
the shipping target is Windows (NSIS bundle, placeholder icons in
`src-tauri/icons/`).
