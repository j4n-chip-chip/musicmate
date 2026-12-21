// The whole score as A4 pages (SVG), for the PDF (T2.8).
// Gets [MusicXML], returns the pages; none means a bad file.
const [xml] = await dioxus.recv();
// Units are tenths of a millimetre. No web font: the PDF has its own fonts.
tk.setOptions({
  scale: 100,
  pageWidth: 2100,
  pageHeight: 2970,
  adjustPageHeight: false,
  breaks: "auto",
  smuflTextFont: "none",
  svgFormatRaw: true, // with line breaks inside, the PDF maker loses the title's place
});
const pages = [];
try {
  if (tk.loadData(xml)) {
    for (let p = 1; p <= tk.getPageCount(); p++) pages.push(tk.renderToSVG(p));
  }
} finally {
  tk.setOptions({ smuflTextFont: "embedded", svgFormatRaw: false }); // the screen needs the web font again
}
return pages;
