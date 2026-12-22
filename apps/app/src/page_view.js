// The score in pages as big as the screen (T4.6), one shown at a time.
// Gets [MusicXML with note ids, box id]; returns the number of pages, 0 for a bad file.
const [xml, boxId] = await dioxus.recv();
const box = document.getElementById(boxId);
const scale = 40;
const size = (px) => Math.round((px * 100) / scale);
tk.setOptions({
  scale,
  pageWidth: size(box.clientWidth),
  pageHeight: size(box.clientHeight),
  adjustPageHeight: false,
  breaks: "auto",
});
try {
  box.innerHTML = "";
  if (!tk.loadData(xml)) return 0;
  for (let p = 1; p <= tk.getPageCount(); p++) {
    const page = document.createElement("div");
    page.innerHTML = tk.renderToSVG(p);
    box.appendChild(page);
  }
  return box.children.length;
} finally {
  tk.setOptions({ pageHeight: 2970 }); // score.js counts on the usual height
}
