// A file input that opens the web view's own file list. Dioxus' own way does
// nothing on Android (its native dialog is missing there).
// Gets [input id, most bytes to read of a file]. For each choice sends
// ["start", "", ""], then per file ["part", name, base64] and ["end", name, error], then ["done", "", ""].
const [id, most] = await dioxus.recv();
(window.mmPickers ??= {})[id] = dioxus; // keep it: see verovio_ready.js
const input = document.getElementById(id);
const PART = 768 * 1024; // a multiple of 3, so the parts of the base64 can be joined
const base64 = (blob) =>
  new Promise((ok, bad) => {
    const reader = new FileReader();
    reader.onload = () => ok(reader.result.slice(reader.result.indexOf(",") + 1));
    reader.onerror = () => bad(reader.error);
    reader.readAsDataURL(blob);
  });
input.addEventListener("click", (e) => e.stopPropagation()); // hide the tap from Dioxus
input.addEventListener("change", async () => {
  const files = [...input.files];
  if (!files.length) return;
  dioxus.send(["start", "", ""]);
  for (const file of files) {
    let error = "";
    try {
      for (let at = 0; at < Math.min(file.size, most); at += PART) {
        dioxus.send(["part", file.name, await base64(file.slice(at, Math.min(at + PART, most)))]);
      }
    } catch (e) {
      error = String(e);
    }
    dioxus.send(["end", file.name, error]);
  }
  input.value = ""; // so the same file can be chosen again
  dioxus.send(["done", "", ""]);
});
await new Promise(() => {}); // the input stays connected
