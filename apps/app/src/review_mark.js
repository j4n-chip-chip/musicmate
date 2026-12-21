// Colour the bars to check and the chosen note (T2.6).
const [boxId, selected, bars, scrollTo] = await dioxus.recv();
const box = document.getElementById(boxId);
if (!box) return;
for (const g of box.querySelectorAll('g.note[id^="mm-"], g.rest[id^="mm-"]')) {
  // Okabe-Ito blue and vermilion: easy to tell apart for colour-blind eyes.
  const color = g.id === selected ? "#0072B2" : bars.some((b) => g.id.startsWith(b)) ? "#D55E00" : "";
  g.style.color = g.style.fill = g.style.stroke = color;
}
if (scrollTo) box.querySelector(`[id^="${scrollTo}"]`)?.scrollIntoView({ block: "center" });
