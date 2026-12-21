// Send the id of the note nearest to each tap on the drawn score (T2.6).
const [boxId] = await dioxus.recv();
const box = document.getElementById(boxId);
if (!box) return;
box.onclick = (e) => {
  let best = null, bestGap = 30; // a fingertip, in screen pixels
  for (const g of box.querySelectorAll('g.note[id^="mm-"], g.rest[id^="mm-"]')) {
    const r = (g.querySelector(".notehead") || g).getBoundingClientRect();
    const gap = Math.hypot(e.clientX - (r.left + r.right) / 2, e.clientY - (r.top + r.bottom) / 2);
    if (gap < bestGap) [best, bestGap] = [g.id, gap];
  }
  if (best) dioxus.send(best);
};
await new Promise(() => {}); // keep listening
