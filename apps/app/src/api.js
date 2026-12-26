// One request to the MusicMate server.
// Gets [method, address, token, body or null]; returns [status, answer], with
// status 0 when the server could not be reached.
const [method, url, token, body] = await dioxus.recv();
const kept = (window.mmApi ??= new Set()).add(dioxus); // keep it: see verovio_ready.js
try {
  const headers = {};
  if (token) headers.Authorization = `Bearer ${token}`;
  if (body) headers["Content-Type"] = "application/json";
  const res = await fetch(url, {
    method,
    headers,
    body: body && JSON.stringify(body),
    signal: AbortSignal.timeout(120000), // a sleeping server needs about a minute
  });
  return [res.status, await res.json().catch(() => null)];
} catch (_) {
  return [0, null];
} finally {
  kept.delete(dioxus);
}
