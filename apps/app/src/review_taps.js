// Send [note id, steps] for each tap (0 steps) on the drawn score (T2.6) and
// each drag of the chosen note up (+) or down (-) (T3.2).
const [boxId] = await dioxus.recv();
const box = document.getElementById(boxId);
if (!box) return;

const nearest = (x, y) => {
  let best = null, bestGap = 30; // a fingertip, in screen pixels
  for (const g of box.querySelectorAll('g.note[id^="mm-"], g.rest[id^="mm-"]')) {
    const r = (g.querySelector(".notehead") || g).getBoundingClientRect();
    const gap = Math.hypot(x - (r.left + r.right) / 2, y - (r.top + r.bottom) / 2);
    if (gap < bestGap) [best, bestGap] = [g, gap];
  }
  return best;
};
// The chosen note, if the finger is on it. Rests can't be dragged.
const chosen = (x, y) => {
  const g = nearest(x, y);
  return g && g.id === box.dataset.selected && g.classList.contains("note") ? g : null;
};
// Half the space between two staff lines, in screen pixels.
const stepSize = (g) => {
  const lines = [...(g.closest("g.staff")?.children ?? [])].filter((c) => c.tagName === "path");
  const top = (p) => p.getBoundingClientRect().top;
  const gap = lines.length > 1 ? (top(lines.at(-1)) - top(lines[0])) / (lines.length - 1) : 0;
  return gap > 0 ? gap / 2 : 5;
};

let drag = null, dragged = false;
// Without this the page scrolls instead.
box.addEventListener("touchstart", (e) => {
  const t = e.touches[0];
  if (e.touches.length === 1 && chosen(t.clientX, t.clientY)) e.preventDefault();
}, { passive: false });
box.onpointerdown = (e) => {
  dragged = false;
  const g = chosen(e.clientX, e.clientY);
  if (!g) return;
  drag = { g, y: e.clientY, size: stepSize(g), steps: 0 };
  box.setPointerCapture(e.pointerId);
};
box.onpointermove = (e) => {
  if (!drag) return;
  drag.steps = Math.max(-30, Math.min(30, Math.round((drag.y - e.clientY) / drag.size)));
  dragged ||= drag.steps !== 0;
  const scale = drag.g.getScreenCTM().d || 1;
  drag.g.style.transform = `translateY(${(-drag.steps * drag.size) / scale}px)`;
};
box.onpointerup = () => {
  if (drag?.steps) dioxus.send([drag.g.id, drag.steps]);
  else if (drag) drag.g.style.transform = "";
  drag = null;
};
box.onpointercancel = () => {
  if (drag) drag.g.style.transform = "";
  drag = null;
};
box.onclick = (e) => {
  if (dragged) return; // the end of a drag, not a tap
  const g = nearest(e.clientX, e.clientY);
  if (g) dioxus.send([g.id, 0]);
};
await new Promise(() => {}); // keep listening
