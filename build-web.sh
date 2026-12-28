#!/usr/bin/env bash
# DPSPULSE web bundle: WASM core -> OpenUI bundle -> identical copies for
# Vercel (web-dist-openui, 75k parts) and companion embed (companion/assets).
set -euo pipefail
cd "$(dirname "$0")"
export PATH="$HOME/.cargo/bin:$PATH"
(cd core && cargo build --release --target wasm32-unknown-unknown)
python3 - <<'PY'
import base64, pathlib
wasm = pathlib.Path("core/target/wasm32-unknown-unknown/release/nw_core.wasm").read_bytes()
pathlib.Path("openui/wasm-base64.js").write_text(
    'export default "' + base64.b64encode(wasm).decode() + '";\n')
print("wasm", len(wasm))
PY
(cd openui && ./node_modules/.bin/esbuild m4.jsx --bundle --minify \
  --outfile=m4-bundle.js --loader:.woff2=dataurl --loader:.woff=dataurl \
  --loader:.ttf=dataurl --log-level=error)
python3 - <<'PY'
import pathlib, shutil
js = pathlib.Path("openui/m4-bundle.js").read_bytes()
css = pathlib.Path("openui/m4-bundle.css").read_bytes()
# companion embed: identical app.js/app.css + 3 char-safe JS parts
pathlib.Path("companion/assets/app.js").write_bytes(js)
pathlib.Path("companion/assets/app.css").write_bytes(css)
text = js.decode("utf-8"); n = len(text); step = (n + 2) // 3
for i in range(3):
    pathlib.Path(f"companion/assets/app-{i}.js.part").write_text(text[i*step:(i+1)*step], encoding="utf-8")
assert "".join(pathlib.Path(f"companion/assets/app-{i}.js.part").read_text(encoding="utf-8") for i in range(3)) == text
# vercel dist: 75k byte parts (loader concatenates ArrayBuffers)
dist = pathlib.Path("web-dist-openui")
for old in dist.glob("*.part"): old.unlink()
def parts(name, data):
    count = (len(data) + 74999) // 75000
    for i in range(count):
        (dist / f"{name}-{i}.part").write_bytes(data[i*75000:(i+1)*75000])
    return count
nc, nj = parts("appcss", css), parts("app", js)
(dist / "index.html").write_text(f'''<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>DPSPULSE — Live combat, exact numbers</title><style>body{{font-family:Inter,sans-serif;margin:0}}</style></head><body><div id="app"><p style="padding:24px">Loading DPSPULSE…</p></div><script>
async function load(name,count){{const ps=await Promise.all(Array.from({{length:count}},(_,i)=>fetch("/"+name+"-"+i+".part").then(r=>r.arrayBuffer())));const t=ps.reduce((a,p)=>a+p.byteLength,0);const b=new Uint8Array(t);let o=0;for(const p of ps){{b.set(new Uint8Array(p),o);o+=p.byteLength}}return new TextDecoder().decode(b)}}
(async()=>{{try{{const css=await load("appcss",{nc});const st=document.createElement("style");st.textContent=css;document.head.appendChild(st);const js=await load("app",{nj});const sc=document.createElement("script");sc.textContent=js;document.body.appendChild(sc)}}catch(e){{document.getElementById("app").innerHTML="<p style='padding:24px'>Failed to load DPSPULSE: "+e+"</p>"}}}})();
</script></body></html>
''')
print("bundle js", len(js), "css", len(css), "parts", nj, nc)
PY
echo "web bundle rebuilt: web-dist-openui + companion/assets identical"
