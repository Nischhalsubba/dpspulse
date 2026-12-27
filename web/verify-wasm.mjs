import fs from 'node:fs';
const wasm = fs.readFileSync(new URL('../core/target/wasm32-unknown-unknown/release/nw_core.wasm', import.meta.url));
const log = fs.readFileSync(process.argv[2]);
const { instance } = await WebAssembly.instantiate(wasm, {});
const e = instance.exports;
const t0 = Date.now();
e.nw_reset();
const CH = 1 << 20;
for (let off = 0; off < log.length; off += CH) {
  const chunk = log.subarray(off, Math.min(off + CH, log.length));
  const ptr = e.nw_alloc(chunk.length);
  new Uint8Array(e.memory.buffer, ptr, chunk.length).set(chunk);
  e.nw_feed(ptr, chunk.length);
  e.nw_free(ptr, chunk.length);
}
e.nw_finish();
const ptr = e.nw_snapshot_ptr(), len = e.nw_snapshot_len();
const snap = JSON.parse(new TextDecoder().decode(new Uint8Array(e.memory.buffer, ptr, len)));
console.log(JSON.stringify({ms: Date.now()-t0, parsed: snap.parse_health.parsed, dropped: snap.parse_health.dropped,
  encounters: snap.encounter.count, classes: snap.encounters.reduce((a,x)=>(a[x.class]=(a[x.class]||0)+1,a),{}),
  top: snap.players.slice(0,3).map(p=>({name:p.name,damage:p.damage,hits:p.hits}))}, null, 1));
