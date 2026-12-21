// T2.3: draw MusicXML fixtures as page pictures (SVG) with the app's Verovio,
// so the scanner can be tested on pages we may share (our own CC0 fixtures).
// Run: node scripts/render-pages.cjs <out-dir> <fixture.musicxml>...
const fs = require("node:fs");
const path = require("node:path");
const verovio = require("../apps/app/assets/verovio/verovio-toolkit-wasm.js");

const [out, ...files] = process.argv.slice(2);
verovio.module.onRuntimeInitialized = () => {
  const tk = new verovio.toolkit();
  // A4 portrait at a normal print size, white page, no page header clutter.
  tk.setOptions({ pageWidth: 2100, pageHeight: 2970, scale: 50, adjustPageHeight: true, header: "none", footer: "none" });
  fs.mkdirSync(out, { recursive: true });
  for (const file of files) {
    if (!tk.loadData(fs.readFileSync(file, "utf8"))) {
      console.error(`could not load ${file}`);
      process.exit(1);
    }
    const name = path.basename(file, path.extname(file));
    fs.writeFileSync(path.join(out, `${name}.svg`), tk.renderToSVG(1));
    console.log(`${name}: ${tk.getPageCount()} page(s), page 1 drawn`);
  }
};
