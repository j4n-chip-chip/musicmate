"""Audiveris scanner worker (T2.3).

Runs the unchanged Audiveris program (AGPL-3.0) as a separate process and
speaks the worker protocol the MusicMate server expects:

  POST /recognize   body = one page (PNG, JPEG or PDF)  ->  200 with .mxl bytes
                                                            422 if no music was found
  GET  /health      ->  200 "ok"

Settings (environment): AUDIVERIS (path of the Audiveris program),
PORT (default 8000), PAGE_SECONDS (time limit per page, default 240).
Only Python's standard library is used.
"""

import os
import shutil
import subprocess
import tempfile
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

AUDIVERIS = os.environ.get("AUDIVERIS", "/opt/audiveris/bin/Audiveris")
PAGE_SECONDS = int(os.environ.get("PAGE_SECONDS", "240"))
MAX_BYTES = 20 * 1024 * 1024
KINDS = {b"%PDF": "pdf", b"\x89PNG": "png", b"\xff\xd8\xff": "jpg"}


def kind_of(data):
    """The file type from its first bytes, or None."""
    for magic, ext in KINDS.items():
        if data.startswith(magic):
            return ext
    return None


def recognize(data, ext):
    """Run Audiveris on one page. Returns (.mxl bytes or None, log tail)."""
    work = tempfile.mkdtemp(prefix="omr-")
    try:
        page = os.path.join(work, f"page.{ext}")
        with open(page, "wb") as f:
            f.write(data)
        out = os.path.join(work, "out")
        run = subprocess.run(
            [AUDIVERIS, "-batch", "-export", "-output", out, "--", page],
            capture_output=True, text=True, timeout=PAGE_SECONDS,
        )
        found = sorted(n for n in os.listdir(out) if n.endswith(".mxl")) if os.path.isdir(out) else []
        if not found:
            return None, (run.stdout + run.stderr)[-300:]
        # One file per movement ("page.mvt1.mxl"): the first is the page's music.
        with open(os.path.join(out, found[0]), "rb") as f:
            return f.read(), ""
    finally:
        shutil.rmtree(work, ignore_errors=True)


class Handler(BaseHTTPRequestHandler):
    def reply(self, status, body, kind="text/plain; charset=utf-8"):
        self.send_response(status)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        if self.path == "/health":
            self.reply(200, b"ok")
        else:
            self.reply(404, b"not found")

    def do_POST(self):
        if self.path != "/recognize":
            return self.reply(404, b"not found")
        size = int(self.headers.get("Content-Length") or 0)
        if size <= 0 or size > MAX_BYTES:
            return self.reply(413, b"send one page, at most 20 MB")
        data = self.rfile.read(size)
        ext = kind_of(data)
        if ext is None:
            return self.reply(415, b"send a PNG, JPEG or PDF page")
        try:
            mxl, log = recognize(data, ext)
        except subprocess.TimeoutExpired:
            return self.reply(504, b"the page took too long")
        if mxl is None:
            return self.reply(422, f"no music found on the page. {log}".encode())
        self.reply(200, mxl, "application/vnd.recordare.musicxml")


if __name__ == "__main__":
    port = int(os.environ.get("PORT", "8000"))
    print(f"audiveris worker on port {port}", flush=True)
    ThreadingHTTPServer(("0.0.0.0", port), Handler).serve_forever()
