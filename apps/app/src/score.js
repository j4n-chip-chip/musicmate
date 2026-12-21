// Draw one MusicXML score with Verovio (a local file, no internet), every page.
// Gets [MusicXML, id of the box to draw in] from Rust, returns [milliseconds, verovio version].
const [xml, boxId] = await dioxus.recv();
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
