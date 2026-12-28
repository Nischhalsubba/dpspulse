// DPSPULSE Tauri boot — EXTERNAL file on purpose: inline <script>/<style>
// in index.html makes Tauri inject a CSP nonce, which nullifies
// style-src 'unsafe-inline' and blocks OpenUI's runtime <style> tags
// (unstyled cards). Keep index.html free of inline script/style.
// Overlay route: lightweight always-on-top mini meter (Tauri IPC snapshot poll).
// Main route: the real OpenUI bundle (app.js, built from openui/m4.jsx).
if (location.hash.includes('overlay')) {
  document.body.style.background = 'rgba(11,18,32,0.92)';
  document.getElementById('app').innerHTML =
    '<div style="color:#f1f5f9;padding:14px;font-size:13px">' +
    '<div style="font-weight:700;letter-spacing:.04em">DPSPULSE <span style="color:#818cf8">● LIVE</span></div>' +
    '<div id="ov-status" style="color:#94a3b8;margin:6px 0">Connecting…</div><div id="ov-rows"></div></div>';
  const fmt = n => n>=1e9?(n/1e9).toFixed(1)+'B':n>=1e6?(n/1e6).toFixed(1)+'M':n>=1e3?(n/1e3).toFixed(1)+'K':Math.round(n);
  const esc = s => String(s).replace(/[&<>"]/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
  // Overlay data over Tauri IPC snapshot poll — NO websocket in exe.
  let since = '';
  const poll = () => window.__TAURI__.core.invoke('snapshot',
      { detail: 'none', includePast: false, since })
    .then(res => { if (!res) return; const d = JSON.parse(res);
      if (d.fingerprint) since = String(d.fingerprint);
      if (d.type !== 'snapshot') return;
      const players = (d.players || []).slice().sort((a,c)=>c.damage-a.damage).slice(0,8);
      const top = players[0] ? players[0].damage : 1;
      document.getElementById('ov-status').textContent = d.live_status || 'Live';
      document.getElementById('ov-rows').innerHTML = players.map(p =>
        '<div style="margin:7px 0"><div style="display:flex;justify-content:space-between"><span>'+esc(p.name)+
        '</span><b>'+fmt(p.combat_dps)+'</b></div><div style="height:4px;background:rgba(148,163,184,.25);border-radius:2px">'+
        '<div style="height:4px;border-radius:2px;background:#818cf8;width:'+(100*p.damage/top)+'%"></div></div></div>').join('')
        || '<div style="color:#94a3b8">Waiting for combat… /combatlog 1</div>'; })
    .catch(e => { document.getElementById('ov-status').textContent = 'IPC snapshot failed: ' + e; });
  poll(); setInterval(poll, 500);
} else {
  const sc = document.createElement('script'); sc.src = 'app.js'; document.body.appendChild(sc);
}
