// Draw every page of a PDF with pdf.js (local files, no internet).
// Gets [pdf.js url, worker url, PDF as base64, box id]; returns [page count, ""] or [-1, error].
window.mmPdfEval = dioxus; // keep it: see verovio_ready.js
const [lib, worker, b64, boxId] = await dioxus.recv();
try {
  // Web views refuse import() from the app's own file scheme: load the code as a blob instead.
  const blobUrl = async (url) =>
    URL.createObjectURL(new Blob([await (await fetch(url)).text()], { type: "text/javascript" }));
  const pdfjs = await import(await blobUrl(lib));
  pdfjs.GlobalWorkerOptions.workerSrc = await blobUrl(worker);
  const bin = atob(b64);
  const data = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) data[i] = bin.charCodeAt(i);
  const pdf = await pdfjs.getDocument({ data }).promise;
  const box = document.getElementById(boxId);
  box.innerHTML = "";
  const width = box.clientWidth || 800;
  for (let n = 1; n <= pdf.numPages; n++) {
    const page = await pdf.getPage(n);
    const scale = (width / page.getViewport({ scale: 1 }).width) * (window.devicePixelRatio || 1);
    const viewport = page.getViewport({ scale });
    const canvas = document.createElement("canvas");
    canvas.width = viewport.width;
    canvas.height = viewport.height;
    canvas.style.width = "100%";
    canvas.setAttribute("role", "img");
    canvas.setAttribute("aria-label", "Page " + n);
    box.appendChild(canvas);
    await page.render({ canvas, canvasContext: canvas.getContext("2d"), viewport }).promise;
  }
  return [pdf.numPages, ""];
} catch (e) {
  return [-1, String(e)];
}
