# DPSPULSE — one exe for everything

Zip contains ONLY: **DPSPULSE.exe** + this README.
GUI + companion (live log tailer + sync server) + overlay + local dashboard
are all inside the single exe. No console/cmd window. No backend.
Local mode needs no internet. Nothing is uploaded.

## Steps (1 minute)
1. Extract the zip first (don't run from inside zip preview).
2. If Windows blocks it: right-click DPSPULSE.exe → Properties →
   tick **Unblock** (bottom) → OK. SmartScreen: **More info → Run anyway**.
   Antivirus may quarantine unsigned exe — allow/restore DPSPULSE.exe.
3. Double-click **DPSPULSE.exe** — GUI window opens (no black cmd flash).
4. Click **Choose Log Folder…** → pick
   `Neverwinter\Live\logs\GameClient`
   (folder containing `combatlog_*.log`; usually under
   `C:\Users\Public\Games\Cryptic Studios\Neverwinter\Live\logs\GameClient`).
   Remembered for next time — next launch auto-starts live.
5. Press **Start Live** (auto if folder remembered).
   Tick **Show Overlay** for the always-on-top meter window.
6. In Neverwinter (Borderless Windowed): type `/combatlog 1`, then fight.
7. **Open Local Dashboard** = everything locally at http://127.0.0.1:17321/
   **Open Web Sync** = optional https://dpspulse.vercel.app paired view
   (browser may ask Local Network — Allow).

## How Neverwinter logs work
`/combatlog 1` makes the game append every combat event live to
`Neverwinter\Live\logs\GameClient\combatlog_YYYY-MM-DD_HH-MM-SS.log`.
DPSPULSE reads only new lines from the newest file, aggregates in-process,
streams snapshots 4x/sec to local dashboard / overlay / optional web sync.

## If something is wrong
- Errors show in the GUI window (red banner) — screenshot it.
- `dpspulse.log` is written next to DPSPULSE.exe (and %APPDATA%\DPSPULSE\).
- "Already running" = close the other DPSPULSE window, press Start Live again.
- Keep DPSPULSE window open while playing; Stop button ends live sync.
