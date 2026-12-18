// T0.5: every MusicXML fixture loads in the app's own Verovio file and draws
// the right number of notes. Run: node scripts/check-scores.cjs
const fs = require("node:fs");
const path = require("node:path");
const verovio = require("../apps/app/assets/verovio/verovio-toolkit-wasm.js");

const root = path.join(__dirname, "..");
const expected = {
  "piano.musicxml": 25, // right hand 4+4+4+1, left hand 4 chords of 3
  "string-quartet-violin1.musicxml": 21, // 8 bars: 3+3+3+1+3+4+3+1
  "clarinet-bb.musicxml": 13, // 4+4+4+1
};

verovio.module.onRuntimeInitialized = () => {
  const tk = new verovio.toolkit();
  console.log(`Verovio ${tk.getVersion()}`);
  let failed = false;
  for (const [file, notes] of Object.entries(expected)) {
    const xml = fs.readFileSync(path.join(root, "fixtures/musicxml", file), "utf8");
    const start = performance.now();
    const ok = tk.loadData(xml);
    const svg = ok ? tk.renderToSVG(1) : "";
    const ms = performance.now() - start;
    const drawn = (svg.match(/class="note"/g) || []).length;
    const good = ok && tk.getPageCount() >= 1 && drawn === notes;
    console.log(`${good ? "ok  " : "FAIL"} ${file}: ${drawn}/${notes} notes, ${tk.getPageCount()} page(s), ${ms.toFixed(1)} ms`);
    failed ||= !good;
  }
  process.exit(failed ? 1 : 0);
};
