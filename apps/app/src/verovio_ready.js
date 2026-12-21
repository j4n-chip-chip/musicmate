// Wait for Verovio and make its one toolkit, `tk`. score.js and pages.js start with this.
// Dioxus loses the answer if `dioxus` is garbage-collected before Rust has read it: keep it.
window.mmVerovioEval = dioxus;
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
