// Draw one MusicXML score with Verovio (a local file, no internet).
// Gets the MusicXML from Rust, returns [milliseconds, verovio version].
const xml = await dioxus.recv();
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
const box = document.getElementById("mm-score");
const scale = 40;
tk.setOptions({
  scale,
  pageWidth: Math.round(((box.clientWidth || 800) * 100) / scale),
  adjustPageHeight: true,
  breaks: "auto",
});
const start = performance.now();
if (!tk.loadData(xml)) return [-1, tk.getVersion()];
box.innerHTML = tk.renderToSVG(1);
return [performance.now() - start, tk.getVersion()];
