// Draw the shared score with Verovio, served by this server.
(async () => {
  const box = document.getElementById("score");
  const res = await fetch(box.dataset.src);
  if (!res.ok) throw new Error(res.status);
  const xml = await res.text();
  while (typeof verovio === "undefined") await new Promise((r) => setTimeout(r, 50));
  let tk;
  for (;;) {
    // The toolkit throws until its WebAssembly has started.
    try { tk = new verovio.toolkit(); break; } catch (_) { await new Promise((r) => setTimeout(r, 50)); }
  }
  tk.setOptions({ scale: 40, pageWidth: Math.round((box.clientWidth * 100) / 40), adjustPageHeight: true });
  if (!tk.loadData(xml)) throw new Error("bad score");
  let svg = "";
  for (let p = 1; p <= tk.getPageCount(); p++) svg += tk.renderToSVG(p);
  box.innerHTML = svg;
})().catch(() => {
  document.getElementById("score").textContent = "This score could not be shown.";
});
