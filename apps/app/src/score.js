// Draw one MusicXML score with Verovio (a local file, no internet), every page.
// Gets [MusicXML, id of the box to draw in] from Rust, returns [milliseconds, verovio version].
const [xml, boxId] = await dioxus.recv();
while (typeof verovio === "undefined") {
  await new Promise((r) => setTimeout(r, 50)); // the 7 MB script is still loading
}
if (!window.mmVerovio) {
  // The toolkit throws until its WebAssembly has started; this build has no "ready" flag.
  window.mmVerovio = (async () => {
    for (;;) {
      try { return new verovio.toolkit(); } catch (_) { await new Promise((r) => setTimeout(r, 50)); }
    }
  })();
}
const tk = await window.mmVerovio;
const box = document.getElementById(boxId);
const scale = 40;
tk.setOptions({
  scale,
  pageWidth: Math.round(((box.clientWidth || 800) * 100) / scale),
  adjustPageHeight: true,
  breaks: "auto",
});
const start = performance.now();
if (!tk.loadData(xml)) return [-1, tk.getVersion()];
let svg = "";
for (let p = 1; p <= tk.getPageCount(); p++) svg += tk.renderToSVG(p);
box.innerHTML = svg;
return [performance.now() - start, tk.getVersion()];
