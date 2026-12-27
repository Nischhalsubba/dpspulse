# nw-overlay (M3)
egui overlay, dark OpenUI-spec mirror: Inter embedded, radius 16/12/8, spacing 8/12/16/20/24, indigo accent, ember self/artifact.
300px compact: encounter+timer+LIVE pill, artifact-call banner (placeholder burst trigger, labelled detected), rank/name/bar/Combat DPS/total rows, self highlight (--self), dead dim, footer party DPS/crit/CA/lines-sec/parse-health, pairing code, opacity slider, click-through toggle (ViewportCommand::MousePassthrough; Windows M5 WS_EX_TRANSPARENT), always-on-top (winit; Windows WS_EX_TOPMOST), waiting/idle/live/ended states, 4Hz repaint.
Modes: --demo | --replay <log> --speed N | --folder <logs> ; --code XXXX --screenshot out.png
Tests: 5/5. Binary 7.5MB release (eframe/glow+Inter). Screenshot headless blocked in VM: libxkbcommon-x11.so missing under Xvfb; --screenshot mode implemented for Windows/real desktop.
