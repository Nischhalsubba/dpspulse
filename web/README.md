# M4 Web — upload WASM + live mode
- Core compiled wasm32-unknown-unknown, raw C ABI (nw_alloc/nw_feed/nw_finish/nw_snapshot_*), zero deps, 123KB wasm.
- openui/m4.jsx: drag-drop .log, Web Worker chunked parse with progress + cancel (terminate), privacy line, how-to + log path, OpenUI dashboard from snapshot, ?live=ws://127.0.0.1:17321/?code=XXXX live mode, ?src= fetch mode for testing.
- demo-m4.html single-file (WASM base64 inline).
- Verify: node web/verify-wasm.mjs <log>
