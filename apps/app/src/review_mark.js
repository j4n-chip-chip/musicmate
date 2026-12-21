// Colour the bars to check, unplayable notes (T2.7) and the chosen note.
const [boxId, selected, bars, red, scrollTo] = await dioxus.recv();
const box = document.getElementById(boxId);
if (!box) return;
for (const g of box.querySelectorAll('g.note[id^="mm-"], g.rest[id^="mm-"]')) {
  // Blue and orange are Okabe-Ito colours; what each colour means is also written in words.
  const color = g.id === selected ? "#0072B2"
    : red.includes(g.id) ? "#C00000"
    : bars.some((b) => g.id.startsWith(b)) ? "#E69F00" : "";
  g.style.color = g.style.fill = g.style.stroke = color;
}
if (scrollTo) box.querySelector(`[id^="${scrollTo}"]`)?.scrollIntoView({ block: "center" });
