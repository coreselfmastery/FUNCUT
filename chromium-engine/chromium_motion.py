#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
"""
geneva-chromium — the Chromium motion engine for FUNCUT.

A drop-in replacement for the geneva sidecar that speaks the same CLI
protocol (timeline v1.1) but renders through headless Chromium, unlocking
the full web platform for motion design: complete CSS (gradients,
backdrop-filter, blend modes, clip-path, 3D transforms, variable fonts),
SVG, and deterministic JavaScript animation driven by an injected virtual
clock — the Remotion / HyperFrames authoring model.

Pure Python 3 standard library. Needs a chromium binary (chrome-headless-shell
preferred) and ffmpeg on PATH for encoded outputs.

Conventions:
  - Protocol replies are one JSON document on stdout; logs go to stderr.
  - Frames are deterministic: same document + same frame -> same PNG bytes.
  - Exit code 0 on success, 2 on a refused render (like the geneva binary).
"""

import base64
import http.server
import json
import mimetypes
import os
import re
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
import urllib.request
from pathlib import Path

ENGINE_VERSION = "1.12.0"          # major 1 -> passes concat-motion's gate
TIMELINE_VERSION = "1.1"
ENGINE_DIR = Path(__file__).resolve().parent
VENDOR_DIR = ENGINE_DIR / "vendor"


class BuildError(RuntimeError):
    """A deterministic build failure - the document is wrong, not the page.

    The render loop resurrects pages that die mid-render; a build that
    refuses is not a dead page, and retrying it forty times would only
    burn a minute before the same refusal. BuildError skips the loop.
    """


def log(*parts):
    print("[gc]", *parts, file=sys.stderr, flush=True)


def die(message, code="E500", path=None, help_=None, status=2):
    report = {
        "ok": False,
        "diagnostics": [{"severity": "error", "code": code, "message": message,
                         "path": path, "help": help_}],
        "summary": {},
    }
    print(json.dumps(report))
    sys.exit(status)


# --------------------------------------------------------------------------
# Chromium discovery and launch
# --------------------------------------------------------------------------

def find_chromium():
    env = os.environ.get("GC_CHROMIUM") or os.environ.get("CONCAT_CHROMIUM_BIN") or os.environ.get("CHROME_HEADLESS_SHELL")
    candidates = []
    if env:
        candidates.append(Path(env))
    # The installer stages the shell under the arch's own directory name
    # (install.sh's SYS: linux64 / linux-arm64); both are looked for, in
    # that order, so an arm64 machine's successful install is actually
    # found.
    for staged in ("chrome-headless-shell-linux64", "chrome-headless-shell-linux-arm64"):
        candidates.append(ENGINE_DIR / staged / "chrome-headless-shell")
    for name in ("chromium", "chromium-browser", "google-chrome", "google-chrome-stable",
                 "chrome-headless-shell", "headless_shell"):
        found = shutil.which(name)
        if found:
            candidates.append(Path(found))
    home = Path.home()
    candidates += [
        home / ".cache/puppeteer/chrome-headless-shell",
        Path("/usr/bin/chromium"),
        Path("/usr/bin/chromium-browser"),
        Path("/opt/google/chrome/chrome"),
    ]
    for candidate in candidates:
        try:
            if candidate.is_file() and os.access(candidate, os.X_OK):
                return str(candidate)
        except OSError:
            continue
    # puppeteer-style caches are versioned directories. Puppeteer has shipped
    # two layouts: the older <ver>/chrome-linux64/chrome-headless-shell and
    # the newer <ver>/chrome-headless-shell-linux64/chrome-headless-shell.
    # Playwright keeps its own cache beside it (chromium_headless_shell-<ver>
    # and chromium-<ver>), and container images stage it at /ms-playwright.
    # All are looked for, newest directory last.
    cache = home / ".cache/puppeteer"
    playwright = home / ".cache/ms-playwright"
    system_playwright = Path("/ms-playwright")
    layouts = [
        (cache, "chrome-headless-shell/*/chrome-linux64/chrome-headless-shell"),
        (cache, "chrome-headless-shell/*/chrome-headless-shell-linux64/chrome-headless-shell"),
        (cache, "chrome/*/chrome-linux64/chrome"),
        (playwright, "chromium_headless_shell-*/chrome-headless-shell-linux64/chrome-headless-shell"),
        (playwright, "chromium_headless_shell-*/chrome-headless-shell-linux-arm64/chrome-headless-shell"),
        (playwright, "chromium-*/chrome-linux64/chrome"),
        (playwright, "chromium-*/chrome-linux-arm64/chrome"),
        (system_playwright, "chromium_headless_shell-*/chrome-headless-shell-linux64/chrome-headless-shell"),
        (system_playwright, "chromium_headless_shell-*/chrome-headless-shell-linux-arm64/chrome-headless-shell"),
        (system_playwright, "chromium-*/chrome-linux64/chrome"),
        (system_playwright, "chromium-*/chrome-linux-arm64/chrome"),
    ]
    shells = []
    for base, pattern in layouts:
        if not base.is_dir():
            continue
        try:
            shells.extend(sorted(base.glob(pattern)))
        except OSError:
            continue
    if shells:
        return str(sorted(shells)[-1])
    return None


def chromium_version(binary):
    try:
        out = subprocess.run([binary, "--version"], capture_output=True, text=True, timeout=20)
        return (out.stdout or "").strip()
    except Exception:
        return "chromium (unknown)"


class Browser:
    """One chromium process; workers talk to their own page over CDP."""

    def __init__(self, width, height):
        self.binary = find_chromium()
        if not self.binary:
            die("no chromium binary found - set GC_CHROMIUM or install chrome-headless-shell",
                code="E504", help_="run chromium-engine/install.sh")
        self.width = width
        self.height = height
        self.user_data = tempfile.mkdtemp(prefix="gc-profile-")
        args = [
            self.binary,
            "--no-sandbox",
            "--disable-gpu",
            # Software WebGL/WebGPU: the deterministic raster. A machine
            # with a GPU raster is a machine whose frames can depend on the
            # driver - SwiftShader draws the same bytes everywhere, and it
            # is what three.js, pixi, curtains and every GLSL/WGSL shader
            # render through.
            "--enable-unsafe-swiftshader",
            "--disable-dev-shm-usage",
            "--hide-scrollbars",
            "--force-device-scale-factor=1",
            "--force-color-profile=srgb",
            "--disable-lcd-text",
            "--disable-features=LCDText,PreferCompositingToLCDText",
            "--font-render-hinting=none",
            "--disable-extensions",
            "--mute-audio",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-background-timer-throttling",
            "--disable-backgrounding-occluded-windows",
            "--disable-renderer-backgrounding",
            "--disable-ipc-flooding-protection",
            "--remote-debugging-port=0",
            "--user-data-dir=" + self.user_data,
        ]
        if "headless" not in os.path.basename(self.binary):
            args.insert(1, "--headless")
        self.proc = subprocess.Popen(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.port = None
        self.path = None
        for _ in range(120):
            try:
                port_file = Path(self.user_data) / "DevToolsActivePort"
                if port_file.is_file():
                    text = port_file.read_text().strip().splitlines()
                    self.port = int(text[0])
                    self.path = text[1] if len(text) > 1 else "/"
                    break
            except Exception:
                pass
            if self.proc.poll() is not None:
                die("chromium exited during startup", code="E504")
            time.sleep(0.25)
        if not self.port:
            self.close()
            die("chromium never opened a debugging port", code="E504")
        log("chromium", self.binary, "port", self.port)

    def new_page(self):
        """Create a target and return its direct websocket debugger url."""
        url = "http://127.0.0.1:%d/json/new" % self.port
        req = urllib.request.Request(url + "?about:blank", method="PUT")
        try:
            with urllib.request.urlopen(req, timeout=20) as resp:
                info = json.loads(resp.read().decode())
        except Exception:
            req = urllib.request.Request(url + "?about:blank")
            with urllib.request.urlopen(req, timeout=20) as resp:
                info = json.loads(resp.read().decode())
        return info["webSocketDebuggerUrl"]

    def close(self):
        try:
            self.proc.terminate()
            self.proc.wait(timeout=5)
        except Exception:
            try:
                self.proc.kill()
            except Exception:
                pass
        shutil.rmtree(self.user_data, ignore_errors=True)


# --------------------------------------------------------------------------
# A minimal RFC 6455 websocket client (text frames only, client masking)
# --------------------------------------------------------------------------

class WS:
    GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"

    def __init__(self, host, port, resource):
        self.sock = socket.create_connection((host, port), timeout=60)
        key = base64.b64encode(os.urandom(16)).decode()
        handshake = (
            "GET %s HTTP/1.1\r\n" % resource +
            "Host: %s:%d\r\n" % (host, port) +
            "Upgrade: websocket\r\n" +
            "Connection: Upgrade\r\n" +
            "Sec-WebSocket-Key: %s\r\n" % key +
            "Sec-WebSocket-Version: 13\r\n\r\n"
        )
        self.sock.sendall(handshake.encode())
        response = b""
        while b"\r\n\r\n" not in response:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise OSError("websocket handshake failed")
            response += chunk
        status = response.split(b"\r\n", 1)[0].decode(errors="replace")
        if "101" not in status:
            raise OSError("websocket handshake refused: " + status)
        self.buffer = b""

    def send_text(self, text):
        payload = text.encode()
        mask = os.urandom(4)
        header = bytearray([0x81])  # FIN + text
        n = len(payload)
        if n < 126:
            header.append(0x80 | n)
        elif n < 65536:
            header.append(0x80 | 126)
            header += struct.pack(">H", n)
        else:
            header.append(0x80 | 127)
            header += struct.pack(">Q", n)
        header += mask
        masked = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        self.sock.sendall(bytes(header) + masked)

    def _read_exact(self, n):
        while len(self.buffer) < n:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise OSError("websocket closed")
            self.buffer += chunk
        out, self.buffer = self.buffer[:n], self.buffer[n:]
        return out

    def recv_text(self):
        """Read one full text message; answers pings; ignores fragments' opcodes."""
        fragments = []
        while True:
            head = self._read_exact(2)
            fin = head[0] & 0x80
            opcode = head[0] & 0x0F
            masked = head[1] & 0x80
            length = head[1] & 0x7F
            if length == 126:
                length = struct.unpack(">H", self._read_exact(2))[0]
            elif length == 127:
                length = struct.unpack(">Q", self._read_exact(8))[0]
            if masked:
                mask = self._read_exact(4)
            payload = self._read_exact(length) if length else b""
            if masked:
                payload = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
            if opcode == 0x8:  # close
                try:
                    self.sock.close()
                except Exception:
                    pass
                raise OSError("websocket closed by peer")
            if opcode == 0x9:  # ping -> pong
                mask = os.urandom(4)
                masked = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
                header = bytearray([0x8A, 0x80 | len(payload)]) + mask
                self.sock.sendall(bytes(header) + masked)
                continue
            if opcode == 0xA:  # pong
                continue
            fragments.append(payload)
            if fin:
                return b"".join(fragments).decode("utf-8", errors="replace")

    def close(self):
        try:
            self.sock.close()
        except Exception:
            pass


class CDP:
    """Synchronous CDP client over a dedicated websocket."""

    def __init__(self, ws_url, timeout=120):
        parsed = urllib.parse.urlparse(ws_url)
        host = parsed.hostname or "127.0.0.1"
        port = parsed.port or 80
        self.ws = WS(host, port, parsed.path + ("?" + parsed.query if parsed.query else ""))
        self.id = 0
        self.timeout = timeout

    def call(self, method, params=None, timeout=None):
        self.id += 1
        cid = self.id
        message = {"id": cid, "method": method, "params": params or {}}
        self.ws.send_text(json.dumps(message))
        deadline = time.time() + (timeout or self.timeout)
        while time.time() < deadline:
            try:
                reply = json.loads(self.ws.recv_text())
            except OSError:
                raise OSError("cdp connection lost during " + method)
            if reply.get("id") == cid:
                if "error" in reply:
                    raise RuntimeError("cdp %s: %s" % (method, reply["error"].get("message")))
                return reply.get("result", {})
        raise TimeoutError("cdp call timed out: " + method)

    def evaluate(self, expression, await_promise=False):
        result = self.call("Runtime.evaluate", {
            "expression": expression,
            "returnByValue": True,
            "awaitPromise": await_promise,
        }, timeout=180)
        if result.get("exceptionDetails"):
            detail = result["exceptionDetails"]
            text = detail.get("exception", {}).get("description") or detail.get("text", "error")
            raise RuntimeError("page script error: " + text[:500])
        return result.get("result", {}).get("value")

    def close(self):
        self.ws.close()


# --------------------------------------------------------------------------
# The framework shelf: vendor manifest, the shell document, the stage server
# --------------------------------------------------------------------------

# What an author may call a framework, mapped to the shelf's own name.
FRAMEWORK_ALIASES = {
    "tailwind": "tailwindcss-play",
    "tailwindcss": "tailwindcss-play",
    "babel": "@babel/standalone",
    "typescript": "@babel/standalone",
    "r3f": "@react-three/fiber",
    "fiber": "@react-three/fiber",
    "drei": "@react-three/drei",
    "rapier": "@react-three/rapier",
    "curtains": "curtains.gl",
    "curtainsjs": "curtains.gl",
    "pixi": "pixi.js",
    "gsap-text": "gsap/TextPlugin",
    "gsap-motionpath": "gsap/MotionPathPlugin",
}


def vendor_manifest():
    """The pinned shelf, or None when this machine never fetched it."""
    path = VENDOR_DIR / "manifest.json"
    if not path.is_file():
        return None
    try:
        return json.loads(path.read_text())
    except Exception:
        return None


def shelf_rows(manifest=None):
    manifest = manifest or vendor_manifest()
    return (manifest or {}).get("shelf") or []


def resolve_framework(name):
    """An author's framework name -> the shelf row, or None."""
    wanted = FRAMEWORK_ALIASES.get((name or "").strip().lower(), (name or "").strip())
    for row in shelf_rows():
        if row.get("name") == wanted:
            return row
    return None


def frameworks_of(document, scene=False):
    """Every framework and language a document spends, for the shell.

    Timelines: html sources carrying module code. Scenes: code tracks.
    Returns (frameworks:set, needs_babel:bool).
    """
    frameworks = set()
    needs_babel = False

    def visit_source(src):
        nonlocal needs_babel
        if not isinstance(src, dict) or not src.get("module"):
            return
        if (src.get("lang") or "js").lower() in ("ts", "tsx", "jsx"):
            needs_babel = True
        for name in src.get("frameworks") or []:
            frameworks.add(str(name))

    if scene:
        for track in (document or {}).get("tracks") or []:
            if isinstance(track, dict) and track.get("code"):
                if (track.get("lang") or "js").lower() in ("ts", "tsx", "jsx"):
                    needs_babel = True
                for name in track.get("frameworks") or []:
                    frameworks.add(str(name))
    else:
        for layer in (document or {}).get("layers") or []:
            for clip in (layer or {}).get("clips") or []:
                visit_source((clip or {}).get("source"))
    return frameworks, needs_babel


def shell_document(frameworks, need_babel, base=""):
    """The page every render lives in: the runtime's home and the shelf.

    The import map names every ESM library the shelf pins (mapping is a
    lookup table - it costs nothing and lets any module import anything
    without pre-declaring it). The classic UMD scripts load only what the
    document asked for, so a plain timeline pays for none of them.
    """
    rows = shelf_rows()
    imports = {}
    umd_files = {}
    for row in rows:
        if row.get("kind") == "esm" and row.get("import"):
            imports[row["import"]] = base + "/gc-vendor/" + row["file"]
        elif row.get("kind") in ("umd", "umd-plugin"):
            if row.get("import") and row.get("global"):
                wrap = "/gc-wrap/" + urllib.parse.quote(row["import"], safe="")
                imports[row["import"]] = base + wrap
                umd_files[row["import"]] = row

    scripts = []
    wanted = set()
    umd_rows = []
    for name in frameworks:
        row = resolve_framework(name)
        if row is None:
            continue
        wanted.add(row["name"])
        if row.get("kind") in ("umd", "umd-plugin"):
            umd_rows.append(row)
    # Cores before plugins, files deduped: a plugin (gsap/TextPlugin) grabs
    # window.gsap the moment it evaluates and registers itself into it, and
    # a set's iteration order is not a promise anyone should render by -
    # a plugin that loads before its core registers into nothing.
    umd_rows.sort(key=lambda r: 0 if r.get("kind") == "umd" else 1)
    seen_files = set()
    for row in umd_rows:
        if row["file"] in seen_files:
            continue
        seen_files.add(row["file"])
        scripts.append('<script src="%s/gc-vendor/%s"></script>' % (base, row["file"]))
    if need_babel:
        babel = next((r for r in rows if r.get("name") == "@babel/standalone"), None)
        if babel:
            scripts.insert(0, '<script src="%s/gc-vendor/%s"></script>' % (base, babel["file"]))

    # An import map is raw JSON inside a script element - never HTML-escaped
    # (escaping turns it into unparseable text); library names cannot contain
    # a script-closing sequence, so the injection surface is the shelf itself.
    import_map = json.dumps({"imports": imports}, separators=(",", ":"))
    return (
        "<!doctype html><html><head><meta charset='utf-8'>"
        "<script type='importmap'>" + import_map + "</script>"
        + "".join(scripts) +
        "</head><body></body></html>"
    )


def wrap_module(entry):
    """The ESM wrapper a UMD library gets, so `import gsap from "gsap"`
    works beside the classic global. A UMD file cannot itself be imported
    as a module (its factory expects `this === window`; a module's top
    level `this` is undefined), so the wrapper injects the UMD as a
    classic script - where it does what it was built to do, set its
    global - and then re-exports that global. Re-exports are stable: if
    the shell already loaded the library the script tag is skipped."""
    row = umd_row(entry)
    if not row:
        return "export default undefined;"
    return (
        'const g = (typeof window !== "undefined" && window.%s) || null;\n' % row["global"] +
        'if (!g) {\n'
        '  const s = document.createElement("script");\n'
        '  s.src = "/gc-vendor/%s";\n' % row["file"] +
        '  await new Promise((res, rej) => { s.onload = res; s.onerror = rej; document.head.appendChild(s); });\n'
        '}\n'
        'const lib = window.%s;\n' % row["global"] +
        'export default lib;\nexport const %s = lib;\n' % row["global"]
    )


def umd_row(entry):
    for row in shelf_rows():
        if row.get("import") == urllib.parse.unquote(entry) and row.get("global"):
            return row
    return None


MIME = {
    ".js": "text/javascript", ".mjs": "text/javascript",
    ".css": "text/css", ".html": "text/html", ".json": "application/json",
    ".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg",
    ".webp": "image/webp", ".svg": "image/svg+xml", ".gif": "image/gif",
    ".mp4": "video/mp4", ".webm": "video/webm", ".mov": "video/quicktime",
    ".wav": "audio/wav", ".mp3": "audio/mpeg", ".m4a": "audio/mp4", ".ogg": "audio/ogg",
    ".flac": "audio/flac", ".aac": "audio/aac",
    ".ttf": "font/ttf", ".otf": "font/otf", ".woff": "font/woff", ".woff2": "font/woff2",
    ".wasm": "application/wasm", ".txt": "text/plain",
}


class StageServer:
    """One localhost origin for one render.

    ES modules refuse to load from file:// origins (CORS treats each file
    as its own opaque origin), and fetch() of local bytes is the same
    story. So the stage is served the way Remotion serves a bundle: from
    127.0.0.1, bound to the loopback only, from the very directories the
    engine already owns - the stage's own files at /, the engine's fonts
    at /gc-fonts/, the vendored shelf at /gc-vendor/ and its UMD wrappers
    at /gc-wrap/. Static files only; nothing here touches the network.
    """

    def __init__(self, stage_dir, frameworks=None, need_babel=False):
        self.stage_dir = Path(stage_dir).resolve()
        self.font_dirs = [ENGINE_DIR / "fonts"]
        self.shell = shell_document(frameworks or set(), need_babel).encode("utf-8")
        handler = self._make_handler()
        self.httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
        self.httpd.daemon_threads = True
        self.port = self.httpd.server_address[1]
        self.thread = threading.Thread(target=self.httpd.serve_forever, daemon=True)
        self.thread.start()

    @property
    def base(self):
        return "http://127.0.0.1:%d" % self.port

    def _make_handler(self):
        server = self

        class Handler(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def log_message(self, *args):
                pass

            def _send(self, data, mime, code=200):
                self.send_response(code)
                self.send_header("Content-Type", mime)
                self.send_header("Content-Length", str(len(data)))
                self.send_header("Cache-Control", "no-store")
                self.end_headers()
                self.wfile.write(data)

            def do_GET(self):
                parsed = urllib.parse.urlparse(self.path)
                route = urllib.parse.unquote(parsed.path)
                try:
                    if route == "/__gc_shell":
                        self._send(server.shell, "text/html")
                        return
                    if route.startswith("/gc-wrap/"):
                        self._send(wrap_module(route[len("/gc-wrap/"):]).encode("utf-8"), "text/javascript")
                        return
                    if route.startswith("/gc-vendor/"):
                        self._send_file(VENDOR_DIR, route[len("/gc-vendor/"):])
                        return
                    if route.startswith("/gc-fonts/"):
                        for d in server.font_dirs:
                            data = read_under(d, route[len("/gc-fonts/"):])
                            if data is not None:
                                self._send(data, MIME.get(Path(route).suffix, "application/octet-stream"))
                                return
                        self._send(b"missing font", "text/plain", 404)
                        return
                    data = read_under(server.stage_dir, route.lstrip("/"))
                    if data is not None:
                        self._send(data, MIME.get(Path(route).suffix, mimetypes.guess_type(route)[0] or "application/octet-stream"))
                        return
                    self._send(b"not found", "text/plain", 404)
                except BrokenPipeError:
                    pass
                except Exception as exc:  # a serving error must not kill the render silently
                    try:
                        self._send(("stage server error: %s" % exc).encode(), "text/plain", 500)
                    except Exception:
                        pass

            def _send_file(self, root, rel):
                data = read_under(root, rel)
                if data is None:
                    self._send(b"not found", "text/plain", 404)
                    return
                self._send(data, MIME.get(Path(rel).suffix, "application/octet-stream"))

        return Handler

    def close(self):
        try:
            self.httpd.shutdown()
            self.httpd.server_close()
        except Exception:
            pass


def read_under(root, rel):
    """Read `root/rel` but never escape the root: no .., no absolutes."""
    rel = (rel or "").lstrip("/")
    if not rel:
        return None
    path = (Path(root) / rel).resolve()
    root = Path(root).resolve()
    if not str(path).startswith(str(root) + os.sep) or not path.is_file():
        return None
    try:
        return path.read_bytes()
    except OSError:
        return None


# --------------------------------------------------------------------------
# Page worker
# --------------------------------------------------------------------------

RUNTIME_JS = (ENGINE_DIR / "runtime.js").read_text()
TEMPLATES_JS = (ENGINE_DIR / "templates.js").read_text() if (ENGINE_DIR / "templates.js").exists() else ""

# The scene-template ids templates.js registers, read statically so the
# `scene clip` verb can answer without a browser: the authoritative
# catalog is `scene list` (which renders the registry in a page), but
# resolving an id to its clip is a file read, not a render.
TEMPLATE_IDS = frozenset(
    re.findall(r"reg\(\{\s*id:\s*'([a-z0-9-]+)'", TEMPLATES_JS)
) if TEMPLATES_JS else frozenset()

# The module a scene template rides when it travels as a timeline html
# clip (the `module` door): the engine has already evaluated templates.js
# on the page, so the clip's module only looks the template up and builds
# it with this clip's own box, params and clock - the same ctx shape
# __GCS.build hands a scene track, so the template never knows which door
# it came through. The params merge mirrors the scene door's own
# (def.params first, the track's overrides second); the `{id!r}` marker
# is replaced with the id's JSON literal, never str.format (the JS's own
# braces are not format placeholders).
TEMPLATE_CLIP_MODULE = """// scene clip module: the template rides the timeline door.
const __def = window.__GCS && __GCS.templates && __GCS.templates[{id!r}];
if (!__def) throw new Error("unknown scene template " + {id!r});
const __p = Object.assign({}, __def.params || {}, (ctx && ctx.params) || {});
__def.build({
  root: ctx.root, params: __p,
  theme: (ctx && ctx.params && ctx.params.theme) || {},
  W: ctx.W, H: ctx.H, fps: ctx.fps, duration: ctx.duration,
  api: (ctx && ctx.api) || window.geneva,
});"""
FRAMEWORKS_JS = (ENGINE_DIR / "frameworks.js").read_text() if (ENGINE_DIR / "frameworks.js").exists() else ""


def font_faces(server=None, extra_dirs=None):
    """@font-face descriptors for every font the engine ships or stages.

    Under a stage server the URLs are loopback http (a file:// font in an
    http page is a mixed-content refusal); the legacy file:// form stays
    for pages without a server.
    """
    faces = []
    dirs = [ENGINE_DIR / "fonts"] + list(extra_dirs or [])
    for d in dirs:
        if not d or not Path(d).is_dir():
            continue
        engine_own = (Path(d).resolve() == (ENGINE_DIR / "fonts").resolve())
        for font in sorted(Path(d).glob("*")):
            if font.suffix.lower() in (".ttf", ".otf", ".woff", ".woff2"):
                if server is not None and engine_own:
                    url = "%s/gc-fonts/%s" % (server.base, urllib.parse.quote(font.name))
                elif server is not None:
                    rel = font.resolve().relative_to(Path(d).resolve())
                    url = "%s/%s" % (server.base, urllib.parse.quote(str(rel)))
                else:
                    url = "file://" + str(font.resolve())
                faces.append({"family": font.stem, "url": url})
    return faces


class Page:
    """One browser target: builds a document and renders frames from it."""

    def __init__(self, browser, stage_dir, width, height, extra_font_dirs=None, server=None):
        self.width = width
        self.height = height
        self.server = server
        self.cdp = CDP(browser.new_page())
        self.cdp.call("Page.enable")
        self.cdp.call("Emulation.setDeviceMetricsOverride", {
            "width": width, "height": height, "deviceScaleFactor": 1, "mobile": False,
        })
        self.cdp.call("Emulation.setDefaultBackgroundColorOverride", {
            "color": {"r": 0, "g": 0, "b": 0, "a": 0},
        })
        if server is not None:
            self.cdp.call("Page.navigate", {"url": server.base + "/__gc_shell"})
        else:
            shell = Path(stage_dir) / ".gc-shell.html"
            if not shell.exists():
                shell.write_text("<!doctype html><html><head><meta charset='utf-8'></head><body></body></html>")
            self.cdp.call("Page.navigate", {"url": "file://" + str(shell.resolve())})
        deadline = time.time() + 30
        while time.time() < deadline:
            try:
                state = self.cdp.evaluate("document.readyState")
                if state == "complete":
                    break
            except Exception:
                pass
            time.sleep(0.1)
        self.cdp.evaluate(RUNTIME_JS)
        if TEMPLATES_JS:
            self.cdp.evaluate(TEMPLATES_JS)
        if FRAMEWORKS_JS:
            self.cdp.evaluate(FRAMEWORKS_JS)
        self.font_faces = font_faces(server, extra_font_dirs)

    def build_timeline(self, document):
        payload = json.dumps({"text": json.dumps(document), "options": {"fontFaces": self.font_faces}})
        result = self.cdp.evaluate("__GC.build(%s.text, %s.options)" % (payload, payload), await_promise=True)
        if isinstance(result, dict) and result.get("ok") is False:
            diags = result.get("diagnostics") or []
            raise BuildError(diags[0].get("message", "the timeline build failed") if diags else "the timeline build failed")
        return result

    def build_scene(self, scene):
        payload = json.dumps({"text": json.dumps(scene), "options": {"fontFaces": self.font_faces}})
        result = self.cdp.evaluate("__GCS.build(%s.text, %s.options)" % (payload, payload), await_promise=True)
        if isinstance(result, dict) and result.get("ok") is False:
            diags = result.get("diagnostics") or []
            raise BuildError(diags[0].get("message", "the scene build failed") if diags else "the scene build failed")
        return result

    def wait_ready(self):
        return self.cdp.evaluate("__GC.ready()", await_promise=True)

    def frame(self, t):
        return self.cdp.evaluate("__GC.frame(%r)" % t)

    def scale(self, factor):
        self.cdp.evaluate("__GC.scale(%r)" % factor)

    def resize(self, width, height):
        """The page's own viewport, resized after the build.

        A smaller frame is a genuinely smaller PNG (the native engine's
        contract): the device metrics change AND the stage scales from
        its top-left origin, so the content fills the smaller viewport
        instead of sitting shrunk in the corner of a full-size capture.
        """
        self.cdp.call("Emulation.setDeviceMetricsOverride", {
            "width": int(width), "height": int(height),
            "deviceScaleFactor": 1, "mobile": False,
        })
        self.width, self.height = int(width), int(height)

    def screenshot(self):
        result = self.cdp.call("Page.captureScreenshot", {"format": "png"}, timeout=180)
        return base64.b64decode(result["data"])

    def render_frame_png(self, t, path):
        self.frame(t)
        data = self.screenshot()
        Path(path).write_bytes(data)

    def close(self):
        try:
            self.cdp.call("Target.closeTarget", {"targetId": ""})
        except Exception:
            pass
        self.cdp.close()


# --------------------------------------------------------------------------
# ffmpeg helpers
# --------------------------------------------------------------------------

def ffmpeg_or_none():
    """The ffmpeg this engine can shell out to, or None when there is
    not one. ``FUNCUT_FFMPEG`` wins (the same override the sense sidecar
    honours), then the pinned unpack a CI lane or an installer leaves in
    ``FFMPEG_DIR/bin``, then anything on PATH."""
    explicit = os.environ.get("FUNCUT_FFMPEG")
    if explicit:
        return explicit
    beside = os.environ.get("FFMPEG_DIR")
    if beside:
        candidate = Path(beside) / "bin" / "ffmpeg"
        if candidate.is_file() and os.access(candidate, os.X_OK):
            return str(candidate)
    return shutil.which("ffmpeg")


def ffmpeg_binary():
    """The encoder this engine shells out to.

    ``FUNCUT_FFMPEG`` wins (the same override the sense sidecar honours),
    then the pinned ``FFMPEG_DIR/bin`` unpack, then anything on PATH. With
    none, the render cannot encode: the honest answer is the refusal that
    names the fix - the exact shape the closed-source sidecar's own
    encoder hid, because it never left the process - rather than a
    FileNotFoundError at the encode step after every frame was already
    drawn.
    """
    found = ffmpeg_or_none()
    if found:
        return found
    die("no ffmpeg on this machine: the chromium engine shells out to one to encode - "
        "set FUNCUT_FFMPEG to an ffmpeg binary (or install one on PATH, or unpack one "
        "under FFMPEG_DIR)",
        code="E504")
    return "ffmpeg"


def gpu_count():
    """NVIDIA GPUs visible to this machine (0 when none)."""
    nvidia_smi = shutil.which("nvidia-smi")
    if not nvidia_smi:
        return 0
    try:
        out = subprocess.run([nvidia_smi, "-L"], capture_output=True, text=True, timeout=20)
        return len([line for line in out.stdout.splitlines() if "GPU " in line])
    except Exception:
        return 0


def pick_encoder(crf, codec="h264"):
    """Hardware encoder when the machine has one, else a tuned libx264."""
    ff = ffmpeg_binary()
    if gpu_count() > 0:
        candidate = ["-c:v", "h264_nvenc" if codec == "h264" else "hevc_nvenc",
                     "-rc", "vbr", "-cq", str(crf), "-b:v", "0", "-preset", "p5"]
        try:
            probe = subprocess.run(
                [ff, "-y", "-f", "lavfi", "-i", "color=black:size=64x64:rate=30:duration=0.1",
                 "-pix_fmt", "yuv420p"] + candidate + ["-f", "null", os.devnull],
                capture_output=True, timeout=60)
            ok = probe.returncode == 0
        except (subprocess.TimeoutExpired, OSError) as exc:
            # A hung or missing ffmpeg in the probe is the probe's own
            # failure, never the render's: the honest answer is the
            # software fallback, not a traceback.
            log("nvenc probe did not answer (%s), falling back to libx264" % type(exc).__name__)
            ok = False
        if ok:
            log("encoder: nvenc on", gpu_count(), "gpu(s)")
            return candidate
        log("nvenc probe failed, falling back to libx264")
    threads = max(1, (os.cpu_count() or 2) - 1)
    return ["-c:v", "libx264", "-crf", str(crf), "-preset", "veryfast",
            "-threads", str(threads)]


def encode_frames(frames_dir, out, fps, crf=18, codec="h264", start_number=1):
    ff = ffmpeg_binary()
    pattern = str(Path(frames_dir) / "%04d.png")
    cmd = [ff, "-y", "-framerate", "%g" % fps, "-start_number", str(start_number),
           "-i", pattern,
           "-pix_fmt", "yuv420p"] + pick_encoder(crf, codec) + \
          ["-movflags", "+faststart", str(out)]
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if proc.returncode != 0:
        die("ffmpeg encode failed: " + (proc.stderr or "")[-600:], code="E504")
    return out


def build_audio(timeline, stage_dir, out, duration):
    """The timeline's audio beds as one aac track, geneva's clip semantics.

    Every clip is placed at its own ``start`` (adelay), trimmed to its own
    ``duration`` (atrim), faded in and out over its own span - never the
    whole timeline's - and gained before the mix. A bed clip whose asset
    is missing or unreadable stops the render: a reel that ships silent
    is a reel that lies about what it carries.
    """
    beds = timeline.get("audio") or []
    if not beds:
        return None
    ff = ffmpeg_binary()
    inputs, filters, labels = [], [], []
    mix_inputs = []
    for bi, bed in enumerate(beds):
        for ci, clip in enumerate(bed.get("clips", [])):
            where = "audio[%d].clips[%d]" % (bi, ci)
            asset = (timeline.get("assets") or {}).get(clip.get("asset"))
            if not asset:
                die("the audio clip's asset %r is not declared" % clip.get("asset"),
                    code="E207", path=where + ".asset")
            src = Path(stage_dir) / asset.get("src", "")
            if not src.is_file():
                die("the audio asset file is missing: %s" % src, code="E207", path=str(src))
            # The clip's own span on the timeline: where it starts and how
            # long it plays. A clip without a duration plays till the
            # timeline ends; one that would start past the end is a
            # degenerate clip the mix skips with a note.
            clip_start = max(0.0, parse_secs(clip.get("start")))
            if clip.get("duration") is not None:
                clip_len = max(0.0, parse_secs(clip.get("duration")))
            else:
                clip_len = max(0.0, duration - clip_start)
            if duration > 0:
                clip_len = min(clip_len, max(0.0, duration - clip_start))
            if clip_len <= 0:
                log("audio clip %s starts at or past the timeline end; skipped" % where)
                continue
            inputs += ["-i", str(src)]
            chain = ["atrim=duration=%g" % clip_len]
            gain = clip.get("gain_db")
            if gain:
                chain.append("volume=%fdB" % float(gain))
            # Fades live inside the clip's own span, capped at a third of
            # it, the way the reel farm's own bed rules cap them.
            fade_in = min(parse_secs(clip.get("fade_in")), clip_len / 3.0)
            fade_out = min(parse_secs(clip.get("fade_out")), clip_len / 3.0)
            if fade_in > 0:
                chain.append("afade=t=in:st=0:d=%g" % fade_in)
            if fade_out > 0:
                chain.append("afade=t=out:st=%g:d=%g" % (max(0.0, clip_len - fade_out), fade_out))
            if clip_start > 0:
                chain.append("adelay=%d:all=1" % int(round(clip_start * 1000)))
            label = "[b%dc%d]" % (bi, ci)
            filters.append("[%d:a]%s%s" % (len(inputs) // 2 - 1, (",".join(chain) if chain else "anull"), label))
            mix_inputs.append(label)
    if not mix_inputs:
        return None
    if len(mix_inputs) > 1:
        filters.append("".join(mix_inputs) + "amix=inputs=%d:normalize=0[mx]" % len(mix_inputs))
        final = "[mx]"
    else:
        final = mix_inputs[0]
    # The bed always runs the timeline's whole span: amix ends at its
    # longest input, and a bed shorter than the picture would cut the
    # joined reel short at its own end through mux -shortest.
    tail = "aresample=48000,aformat=sample_fmts=fltp:sample_rates=48000:channel_layouts=stereo"
    if duration > 0:
        tail += ",apad=whole_dur=%g" % duration
    filters.append("%s%s[out]" % (final, tail))
    cmd = [ff, "-y"] + inputs + [
        "-filter_complex", ";".join(filters), "-map", "[out]",
        "-t", "%g" % duration, "-c:a", "aac", "-b:a", "192k", str(out)]
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if proc.returncode != 0:
        die("the audio bed build failed: " + (proc.stderr or "")[-400:], code="E504")
    return out


def mux(video, audio, out):
    ff = ffmpeg_binary()
    cmd = [ff, "-y", "-i", str(video)]
    if audio:
        cmd += ["-i", str(audio), "-map", "0:v:0", "-map", "1:a:0", "-c", "copy", "-shortest"]
    else:
        cmd += ["-c", "copy"]
    cmd += ["-movflags", "+faststart", str(out)]
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if proc.returncode != 0:
        die("ffmpeg mux failed: " + (proc.stderr or "")[-500:], code="E504")
    return out


def join_parts(part_paths, audio, out, stage_dir):
    ff = ffmpeg_binary()
    listing = Path(stage_dir) / ".gc-join.txt"
    with listing.open("w") as fh:
        for part in part_paths:
            fh.write("file '%s'\n" % str(Path(part).resolve()).replace("'", "'\\''"))
    cmd = [ff, "-y", "-f", "concat", "-safe", "0", "-i", str(listing)]
    if audio:
        cmd += ["-i", str(audio), "-map", "0:v:0", "-map", "1:a:0", "-c", "copy", "-shortest"]
    else:
        cmd += ["-c", "copy"]
    cmd += ["-movflags", "+faststart", str(out)]
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if proc.returncode != 0:
        die("ffmpeg join failed: " + (proc.stderr or "")[-500:], code="E504")
    return out


def parse_secs(value):
    if value is None:
        return 0.0
    if isinstance(value, (int, float)):
        return float(value)
    m = re.match(r"\s*(-?\d+(?:\.\d+)?)\s*s?\s*", str(value))
    return float(m.group(1)) if m else 0.0


def probe_loudness(path, ffmpeg):
    """The integrated programme loudness of a media file, in LUFS, as
    ffmpeg's ebur128 filter measures it. None when ffmpeg cannot read
    the file: the probe's other checks name the missing file, and a
    loudness that is a guess is worse than none. EBU R128 over the
    whole file - a bed two seconds long is two seconds of measurement."""
    try:
        proc = subprocess.run(
            [ffmpeg, "-nostdin", "-nostats", "-i", path,
             "-filter_complex", "ebur128=peak=true", "-f", "null", "-"],
            capture_output=True, text=True, timeout=120,
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    if proc.returncode != 0:
        return None
    found = None
    for line in (proc.stderr or "").splitlines():
        m = re.search(r"I:\s*(-?\d+(?:\.\d+)?)\s*LUFS", line)
        if m:
            found = float(m.group(1))
    return found


# --------------------------------------------------------------------------
# Rendering
# --------------------------------------------------------------------------

def frame_count(timeline):
    out = timeline.get("output") or {}
    fps = float(out.get("fps") or 30)
    duration = parse_secs(out.get("duration"))
    return max(1, int(round(duration * fps))), fps, out


def worker_count(total_frames):
    env = os.environ.get("GC_WORKERS")
    if env:
        return max(1, int(env))
    cpus = os.cpu_count() or 2
    try:
        mem_gb = os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES") / 2**30
    except Exception:
        mem_gb = 8
    by_mem = max(1, int(mem_gb / 1.6))
    by_cpu = max(1, cpus - 1)
    workers = min(by_cpu, by_mem, 6)
    if total_frames < 24:
        workers = 1
    return max(1, workers)


def render_range(page_factory, build, fps, out_of, lo, hi, on_frame=None):
    """Render frames [lo, hi) with a page that resurrects when it dies.

    A chromium renderer is a process that can crash under memory pressure;
    the render it was carrying does not have to die with it. Each worker
    rebuilds its page and resumes at the exact frame it lost, so a flaky
    renderer costs seconds, not the render. `out_of(i)` names frame i.
    """
    page = None
    i = lo
    crashes = 0
    try:
        while i < hi:
            try:
                if page is None:
                    page = page_factory()
                    build(page)
                    page.wait_ready()
                page.render_frame_png(i / fps, out_of(i))
                if on_frame:
                    on_frame(i)
                i += 1
            except BuildError:
                # the document itself refused; a fresh page would refuse the
                # same way - surface it now instead of retrying it blindly.
                raise
            except Exception as exc:
                crashes += 1
                if crashes > 40:
                    raise
                log("worker page died at frame %d (%s); rebuilding" % (i, str(exc)[:120]))
                try:
                    page.close()
                except Exception:
                    pass
                page = None
                time.sleep(1.0)
    finally:
        if page:
            try:
                page.close()
            except Exception:
                pass


def render_png_sequence(timeline, stage_dir, pattern, frames_range=None):
    total, fps, out = frame_count(timeline)
    width, height = int(out.get("width") or 1920), int(out.get("height") or 1080)
    if frames_range:
        start, end = frames_range
    else:
        start, end = 0, total
    if end <= start:
        die("the frame range %d..%d is empty" % (start, end), code="E303")
    m = re.match(r"^(.*)/%(\d*)d\.png$", pattern)
    if not m:
        die("the output pattern must end in /%04d.png for a frame sequence", code="E101")
    frames_dir = Path(m.group(1))
    frames_dir.mkdir(parents=True, exist_ok=True)
    digits = int(m.group(2) or 4)

    workers = worker_count(end - start)
    started = time.time()
    browser = Browser(width, height)
    frameworks, need_babel = frameworks_of(timeline)
    server = StageServer(stage_dir, frameworks, need_babel)
    errors = []
    lock = threading.Lock()
    done = [0]

    def on_frame(i):
        with lock:
            done[0] += 1
            if done[0] % 25 == 0:
                log("frames %d/%d" % (done[0], end - start))

    def run_worker(index, lo, hi):
        try:
            render_range(
                lambda: Page(browser, stage_dir, width, height, server=server),
                lambda page: page.build_timeline(timeline),
                fps,
                lambda i: frames_dir / ("%0*d.png" % (digits, i + 1)),
                lo, hi, on_frame,
            )
        except Exception as exc:
            with lock:
                errors.append(str(exc))

    bounds = split_range(start, end, workers)
    threads = []
    try:
        for lo, hi in bounds:
            t = threading.Thread(target=run_worker, args=(len(threads), lo, hi))
            t.start()
            threads.append(t)
            time.sleep(0.4)
        for t in threads:
            t.join()
    finally:
        server.close()
        browser.close()
    if errors:
        die("render failed: " + errors[0][:400], code="E504")
    seconds = time.time() - started
    count = end - start
    log("rendered %d frames in %.1fs (%.1f fps)" % (count, seconds, count / max(seconds, 0.001)))
    return {
        "ok": True,
        "diagnostics": [],
        "summary": {
            "frames": count, "width": width, "height": height, "fps": fps,
            "engine": "chromium", "engineVersion": ENGINE_VERSION,
            "seconds": round(seconds, 2), "renderFps": round(count / max(seconds, 0.001), 2),
            "workers": workers,
        },
    }


def split_range(start, end, parts):
    parts = max(1, min(parts, end - start))
    size = (end - start) // parts
    bounds = []
    at = start
    for i in range(parts):
        hi = end if i == parts - 1 else at + size
        if hi <= at:
            break
        bounds.append((at, hi))
        at = hi
    if not bounds:
        bounds = [(start, end)]
    return bounds


def render_video(timeline, stage_dir, out_path, frames_range=None, audio_only=False):
    total, fps, out = frame_count(timeline)
    width, height = int(out.get("width") or 1920), int(out.get("height") or 1080)
    encode = (out.get("encode") or {}).get("video") or {}
    crf = int(encode.get("crf") or 18)
    codec = encode.get("codec") or "h264"
    duration = parse_secs(out.get("duration"))
    started = time.time()
    browser = None
    try:
        with tempfile.TemporaryDirectory(prefix="gc-video-") as tmp:
            if audio_only:
                audio = build_audio(timeline, stage_dir, Path(tmp) / "audio.m4a", duration)
                if not audio:
                    die("the timeline carries no renderable audio", code="E101")
                data = Path(tmp) / "audio.m4a"
                tmp_out = Path(tmp) / "out.mp4"
                ff = ffmpeg_binary()
                cmd = [ff, "-y", "-i", str(data), "-c:a", "copy", "-movflags", "+faststart", str(tmp_out)]
                proc = subprocess.run(cmd, capture_output=True, text=True)
                if proc.returncode != 0:
                    die("audio-only render failed: " + (proc.stderr or "")[-400:], code="E504")
            else:
                if frames_range:
                    start, end = frames_range
                else:
                    start, end = 0, total
                frames_dir = Path(tmp) / "frames"
                frames_dir.mkdir()
                workers = worker_count(end - start)
                browser = Browser(width, height)
                frameworks, need_babel = frameworks_of(timeline)
                server = StageServer(stage_dir, frameworks, need_babel)
                errors = []
                lock = threading.Lock()

                def run_worker(lo, hi):
                    try:
                        render_range(
                            lambda: Page(browser, stage_dir, width, height, server=server),
                            lambda page: page.build_timeline(timeline),
                            fps,
                            # Absolute time, part-relative name: frame i shows
                            # the timeline's own t=i/fps, while the file starts
                            # at 0001 so the image2 demuxer finds it.
                            lambda i: frames_dir / ("%04d.png" % (i - start + 1)),
                            lo, hi,
                        )
                    except Exception as exc:
                        with lock:
                            errors.append(str(exc))

                threads = []
                try:
                    for lo, hi in split_range(start, end, workers):
                        t = threading.Thread(target=run_worker, args=(lo, hi))
                        t.start()
                        threads.append(t)
                        time.sleep(0.4)
                    for t in threads:
                        t.join()
                finally:
                    server.close()
                    browser.close()
                    browser = None
                if errors:
                    die("render failed: " + errors[0][:400], code="E504")
                silent = Path(tmp) / "video.mp4"
                encode_frames(frames_dir, silent, fps, crf, codec)
                audio = build_audio(timeline, stage_dir, Path(tmp) / "audio.m4a", duration) if not frames_range else None
                tmp_out = Path(tmp) / "out.mp4"
                mux(silent, audio, tmp_out)
            # shutil.move, not Path.replace: TMPDIR can sit on another
            # filesystem than the destination, and rename(2) refuses to
            # cross devices.
            shutil.move(str(tmp_out), str(out_path))
    finally:
        if browser:
            browser.close()
    seconds = time.time() - started
    return {
        "ok": True,
        "diagnostics": [],
        "output": str(out_path),
        "summary": {
            "out": str(out_path), "frames": total, "width": width, "height": height,
            "fps": fps, "engine": "chromium", "engineVersion": ENGINE_VERSION,
            "seconds": round(seconds, 2), "audioOnly": bool(audio_only),
            # The protocol's own ledger: the callers that read a render
            # report assert these counts, and a summary without them is
            # a summary the caller's own check refuses.
            "errors": 0, "warnings": 0,
        },
    }


def render_single_frame(timeline, stage_dir, out_path, at, width=None):
    out = timeline.get("output") or {}
    w, h = int(out.get("width") or 1920), int(out.get("height") or 1080)
    browser = Browser(w, h)
    server = StageServer(stage_dir, *frameworks_of(timeline))
    try:
        page = Page(browser, stage_dir, w, h, server=server)
        page.build_timeline(timeline)
        page.wait_ready()
        if width and width != w:
            # A smaller frame is a smaller PNG, not a full-size PNG with
            # the card shrunk into its top-left corner: the viewport
            # itself resizes and the stage scales to fill it, which is
            # the native engine's own contract for the same flag.
            target_h = max(1, round(h * width / w))
            page.resize(width, target_h)
            page.scale(width / w)
        page.render_frame_png(at, out_path)
        page.close()
    finally:
        server.close()
        browser.close()
    return {"ok": True, "diagnostics": [], "summary": {"out": str(out_path), "at": at}}


def render_scene_video(scene, stage_dir, out_path, crf=None, pngs_dir=None):
    width = int(scene.get("width") or 1920)
    height = int(scene.get("height") or 1080)
    fps = float(scene.get("fps") or 30)
    duration = float(scene.get("duration") or 0)
    total = max(1, int(round(duration * fps)))
    crf = int(crf or scene.get("crf") or 18)
    started = time.time()
    frames_dir = Path(pngs_dir) if pngs_dir else None
    tmp_ctx = None
    if not frames_dir:
        tmp_ctx = tempfile.TemporaryDirectory(prefix="gc-scene-")
        frames_dir = Path(tmp_ctx.name) / "frames"
    frames_dir.mkdir(parents=True, exist_ok=True)

    workers = worker_count(total)
    browser = Browser(width, height)
    frameworks, need_babel = frameworks_of(scene, scene=True)
    server = StageServer(stage_dir, frameworks, need_babel)
    errors = []
    lock = threading.Lock()

    def run_worker(lo, hi):
        try:
            render_range(
                lambda: Page(browser, stage_dir, width, height, server=server),
                lambda page: page.build_scene(scene),
                fps,
                lambda i: frames_dir / ("%04d.png" % (i + 1)),
                lo, hi,
                lambda i: log("scene frame %d/%d" % (i + 1, total)) if i % 50 == 0 else None,
            )
        except Exception as exc:
            with lock:
                errors.append(str(exc))

    threads = []
    try:
        for lo, hi in split_range(0, total, workers):
            t = threading.Thread(target=run_worker, args=(lo, hi))
            t.start()
            threads.append(t)
            time.sleep(0.4)
        for t in threads:
            t.join()
    finally:
        server.close()
        browser.close()
    if errors:
        die("scene render failed: " + errors[0][:400], code="E504")

    audio_src = scene.get("audio") or {}
    result_path = Path(out_path)
    if tmp_ctx:
        with tmp_ctx:
            silent = Path(tmp_ctx.name) / "video.mp4"
            encode_frames(frames_dir, silent, fps, crf)
            if audio_src.get("src"):
                audio = Path(tmp_ctx.name) / "audio.m4a"
                ff = ffmpeg_binary()
                src = audio_src["src"]
                if not Path(src).is_absolute():
                    src = str((Path(stage_dir) / src).resolve())
                cmd = [ff, "-y", "-i", src]
                gain = audio_src.get("gain_db")
                chain = []
                if gain:
                    chain.append("volume=%fdB" % float(gain))
                fi, fo = audio_src.get("fade_in"), audio_src.get("fade_out")
                if fi:
                    chain.append("afade=t=in:st=0:d=%g" % float(fi))
                if fo:
                    chain.append("afade=t=out:st=%g:d=%g" % (duration - float(fo), float(fo)))
                cmd += ["-af", ",".join(chain) if chain else "anull",
                        "-t", "%g" % duration, "-c:a", "aac", "-b:a", "192k", str(audio)]
                proc = subprocess.run(cmd, capture_output=True, text=True)
                mux(silent, audio if proc.returncode == 0 else None, result_path)
            else:
                mux(silent, None, result_path)
    else:
        silent = frames_dir.parent / "video.mp4"
        encode_frames(frames_dir, silent, fps, crf)
        mux(silent, None, result_path)
    seconds = time.time() - started
    log("scene rendered %d frames in %.1fs" % (total, seconds))
    return {"ok": True, "diagnostics": [], "summary": {
        "out": str(out_path), "frames": total, "fps": fps, "width": width, "height": height,
        "engine": "chromium", "engineVersion": ENGINE_VERSION, "seconds": round(seconds, 2),
    }}


# --------------------------------------------------------------------------
# The frameworks verb: the shelf, and what this machine's page can do
# --------------------------------------------------------------------------

def frameworks_cli(rest):
    probe = "--probe" in rest
    manifest = vendor_manifest()
    if manifest is None:
        die("the framework shelf is not on this machine - run fetch-vendor.py",
            code="E504", help_="python3 chromium-engine/fetch-vendor.py (once; ~12 MB)")
    rows = [r for r in shelf_rows(manifest) if r.get("kind") != "esm-dep"]
    imports = {}
    for row in rows:
        if row.get("import"):
            imports[row["import"]] = ("/gc-vendor/" + row["file"]) if row.get("kind") == "esm" \
                else ("/gc-wrap/" + urllib.parse.quote(row["import"], safe=""))
    report = {
        "ok": True,
        "engine": "chromium",
        "engineVersion": ENGINE_VERSION,
        "libraryCount": len(rows),
        "libraries": [
            {"name": r.get("name"), "version": r.get("version"), "kind": r.get("kind"),
             "global": r.get("global"), "import": r.get("import"), "license": r.get("license"),
             "bytes": r.get("bytes")}
            for r in rows
        ],
        "importMap": imports,
        "summary": {"libraries": len(rows), "shelfBytes": sum(r.get("bytes") or 0 for r in rows)},
    }
    if not probe:
        print(json.dumps(report, indent=2))
        return

    # The live probe: one page, the whole shelf loaded the way a render
    # would load it, every ESM entry imported, the platform asked what it
    # is (WebGL2, WebGPU/WGSL, AudioContext).
    browser = None
    server = None
    try:
        browser = Browser(64, 64)
        stage = tempfile.mkdtemp(prefix="gc-probe-")
        frameworks = {r["name"] for r in rows if r.get("kind") in ("umd", "umd-plugin")}
        server = StageServer(stage, frameworks, need_babel=True)
        page = Page(browser, stage, 64, 64, server=server)
        live = page.cdp.evaluate("JSON.stringify(window.__GCF ? __GCF.live() : {globals:{}, importmap:false})")
        imports_js = "Promise.all(Object.entries(%s).map(function (e) { return import(e[0]).then(function () { return [e[0], true, '']; }, function (err) { return [e[0], false, String(err && err.message || err).slice(0, 160)]; }); })).then(function (rows) { return JSON.stringify(rows); })" % json.dumps(imports)
        imported = page.cdp.evaluate(imports_js, await_promise=True)
        try:
            live = json.loads(live or "{}")
        except Exception:
            live = {}
        try:
            imported = json.loads(imported or "[]")
        except Exception:
            imported = []
        report["probe"] = {
            "page": live,
            "imports": [{"specifier": k, "ok": ok, "error": err} for k, ok, err in imported],
        }
        report["summary"]["importsOk"] = sum(1 for _, ok, _ in imported if ok)
        report["summary"]["importsTotal"] = len(imported)
        page.close()
    except Exception as exc:
        report["probe"] = {"error": str(exc)[:300]}
    finally:
        if server:
            server.close()
        if browser:
            browser.close()
    print(json.dumps(report, indent=2))


# --------------------------------------------------------------------------
# Validation
# --------------------------------------------------------------------------

def validate_timeline(timeline, stage_dir, probe=False):
    diagnostics = []

    def err(code, message, path=None, help_=None):
        diagnostics.append({"severity": "error", "code": code, "message": message,
                            "path": path, "help": help_ or explain_text(code)})

    out = timeline.get("output")
    if not isinstance(out, dict):
        err("E101", "the timeline has no output object", "output")
    else:
        for field in ("width", "height", "fps", "duration"):
            if field not in out:
                err("E101", "the output is missing %s" % field, "output." + field)
        if out.get("duration") is not None and parse_secs(out.get("duration")) <= 0:
            err("E101", "the output duration must be positive", "output.duration")
    layers = timeline.get("layers") or []
    if not layers:
        err("W405", "the timeline has no layers, so every frame is the background")

    def walk_keys(value, path):
        if isinstance(value, dict):
            if isinstance(value.get("keyframes"), list):
                last = None
                for entry in value["keyframes"]:
                    if not isinstance(entry, list) or len(entry) < 2:
                        continue
                    t = parse_secs(entry[0])
                    if last is not None and t <= last:
                        err("E303", "key times must strictly increase", path)
                    last = t
            for key, sub in value.items():
                walk_keys(sub, path + "." + str(key))
        elif isinstance(value, list):
            for i, sub in enumerate(value):
                walk_keys(sub, path + "[%d]" % i)

    walk_keys(timeline.get("transform") or {}, "transform")
    shelf_names = None
    for i, layer in enumerate(layers):
        for clip in (layer or {}).get("clips", []):
            walk_keys(clip.get("transform") or {}, "layers[%d].transform" % i)
            walk_keys(clip.get("opacity"), "layers[%d].opacity" % i)
            src = clip.get("source") or {}
            if src.get("kind") not in (None, "shape", "text", "html", "image", "composition"):
                err("E101", "unknown source kind %r" % src.get("kind"), "layers[%d].source.kind" % i)
            if src.get("kind") == "composition" and src.get("composition") not in (timeline.get("compositions") or {}):
                err("E207", "the composition %r is not in the timeline" % src.get("composition"),
                    "layers[%d].source.composition" % i)
            # The free-composition door: module code on an html source.
            if src.get("kind") == "html" and src.get("module"):
                if src.get("lang") not in (None, "js", "ts", "tsx", "jsx"):
                    err("E101", "a module's lang must be js, ts, tsx or jsx", "layers[%d].source.lang" % i)
                for fw in src.get("frameworks") or []:
                    if shelf_names is None:
                        shelf_names = {r.get("name") for r in shelf_rows()} | set(FRAMEWORK_ALIASES)
                    if str(fw) not in shelf_names:
                        err("E207", "the framework %r is not on the shelf" % fw,
                            "layers[%d].source.frameworks" % i,
                            help_="the shelf: " + ", ".join(sorted(
                                r.get("import") or r.get("name") or "" for r in shelf_rows()
                                if r.get("kind") != "esm-dep"))[:600])

    # The audio beds carry their own clip semantics - start, duration,
    # gain, fades - and every one of them is checked here so a reel that
    # cannot sound right fails at validate, not four minutes into a
    # render.
    out_duration = parse_secs((out or {}).get("duration"))
    for ai, bed in enumerate(timeline.get("audio") or []):
        for ci, clip in enumerate(bed.get("clips", [])):
            where = "audio[%d].clips[%d]" % (ai, ci)
            asset = (timeline.get("assets") or {}).get(clip.get("asset"))
            if not asset:
                err("E207", "the audio clip's asset %r is not declared" % clip.get("asset"),
                    where + ".asset")
                continue
            if asset.get("kind") not in ("audio", "video", None):
                err("E101", "the asset kind %r cannot play as sound" % asset.get("kind"),
                    where + ".asset")
            start = parse_secs(clip.get("start"))
            if start < 0:
                err("E302", "an audio clip cannot start before the timeline", where + ".start")
            if clip.get("duration") is not None:
                clip_len = parse_secs(clip.get("duration"))
                if clip_len <= 0:
                    err("E302", "an audio clip's duration must be positive", where + ".duration")
                elif out_duration > 0 and start + clip_len > out_duration + 0.001:
                    err("W405", "the audio clip runs past the timeline's end and is cut",
                        where + ".duration")
            for fade in ("fade_in", "fade_out"):
                if clip.get(fade) is not None and parse_secs(clip.get(fade)) < 0:
                    err("E302", "a fade cannot be negative", where + "." + fade)
            gain = clip.get("gain_db")
            if gain is not None:
                try:
                    if not -60.0 <= float(gain) <= 12.0:
                        err("E302", "gain_db sits outside -60..12 dB", where + ".gain_db")
                except (TypeError, ValueError):
                    err("E101", "gain_db must be a number", where + ".gain_db")

    if probe:
        for asset_id, asset in (timeline.get("assets") or {}).items():
            src = (asset or {}).get("src")
            if not src:
                err("E101", "the asset has no src", "assets." + str(asset_id))
                continue
            path = Path(stage_dir) / src
            if not path.is_file():
                err("E207", "the asset file is missing", str(path))
            elif path.stat().st_size == 0:
                err("E207", "the asset file is empty", str(path))
            elif (asset or {}).get("kind") in ("audio", "video", None):
                # The probe READS the media it was named: the bed's own
                # loudness is measured (EBU R128, the integrated LUFS ffmpeg
                # reports) and written as a note the caller can spend - the
                # validator's own proof it opened the file, not a guess from
                # its name. The ffmpeg is the engine's own resolution: an
                # unpack under FFMPEG_DIR counts exactly like one on PATH.
                ffmpeg = ffmpeg_or_none()
                if not ffmpeg:
                    continue
                lufs = probe_loudness(str(path), ffmpeg)
                if lufs is not None:
                    diagnostics.append({
                        "severity": "info", "code": "W405",
                        "message": "assets.%s reads %.1f LUFS integrated (the probe measured the file)" % (asset_id, lufs),
                        "path": "assets." + str(asset_id),
                    })

    blocking = [d for d in diagnostics if d["code"].startswith("E")]
    return {
        "ok": not blocking,
        "diagnostics": diagnostics,
        "summary": {
            "layers": len(layers),
            "width": (out or {}).get("width"),
            "height": (out or {}).get("height"),
            "fps": (out or {}).get("fps"),
            "duration": (out or {}).get("duration"),
            "compositions": len(timeline.get("compositions") or {}),
            "assets": len(timeline.get("assets") or {}),
            "audioBeds": len(timeline.get("audio") or []),
            "errors": len(blocking),
            "engine": "chromium",
            "engineVersion": ENGINE_VERSION,
        },
    }


EXPLAIN = {
    "E101": "the document breaks the timeline schema - a field is missing or has the wrong shape.",
    "E103": "a key time carries more precision than milliseconds; write times with at most three decimals.",
    "E207": "a referenced file or composition is not present where the timeline expects it.",
    "E302": "a value is outside the range the property accepts.",
    "E303": "keyframe times must strictly increase within one track.",
    "E442": "a property this engine's authoring model refuses - with chromium it is usually obsolete; the full css platform is available.",
    "E504": "the renderer could not start or complete - check the chromium binary and ffmpeg.",
    "W405": "a note, not a failure: the timeline renders, but something worth knowing was skipped.",
    "W450": "a font request this machine cannot satisfy from its staged assets or installed fonts.",
}


def explain_text(code):
    return EXPLAIN.get(code, "no explanation is recorded for this code.")


GUIDES = {
    "timeline": "A timeline is {output:{width,height,fps,duration,background,encode}, assets, compositions, layers, audio}. "
                "Layers paint bottom-to-top; each layer's clips carry a source, timing, transform, opacity, blend, mask and effects.",
    "keyframes": "Animated properties are {keyframes:[[time, value, ease?], ...]} with times like '0.5s'. "
                 "Eases: 'linear', {cubic-bezier:[x1,y1,x2,y2]}, {steps:[n,'jump-end']}, {linear:[[i,o],...]}, {spring:{stiffness,damping,mass}}.",
    "html": "An html source is full chromium: markup + css + scripts. Scripts see window.geneva (time, frame, duration, fps, "
            "width, height, params, assets) and may call geneva.onFrame(fn) to animate deterministically from the virtual clock. "
            "An html source may also carry module (real TypeScript / TSX / JSX / ESM code), lang ('ts'|'tsx'|'jsx'|'js') and "
            "frameworks (the shelf libraries it spends) - see `guide modules`.",
    "text": "A text source carries font, size, weight, italic, letter_spacing, line_height, align, max_width, padding, background, "
            "radius, color or fill (a css gradient), outline, shadow, and word timing via words:[[text,start,end],...].",
    "masks": "A clip mask is {shape:'rect'|'ellipse', radius, feather, invert}. It is drawn as an svg mask over the clip.",
    "springs": "A spring ease {stiffness,damping,mass} is solved analytically per key segment and can overshoot - the physics is exact and deterministic.",
    "frameworks": "The vendored shelf, importable by any module (imports resolve to local bytes, never the network): "
                 "react 18, react-dom, three.js, @react-three/fiber, @react-three/drei, @react-three/rapier (WASM physics), "
                 "pixi.js v8, gsap 3 (+ Text / MotionPath plugins), anime.js, p5.js, paper.js, opentype.js, tone.js, d3 v7, "
                 "curtains.gl, lottie-web, matter-js, @babel/standalone (TypeScript / TSX in the page), tailwind (the Play engine). "
                 "HTML5, CSS, SVG, Canvas, WebGL/GLSL and WebGPU/WGSL are the platform the page already is. "
                 "The `frameworks` verb lists the shelf with versions and import names; `frameworks --probe` loads the shelf in a "
                 "live page and reports WebGL2 / WebGPU (WGSL) / AudioContext availability.",
    "modules": "A module is ESM code the engine compiles in-page (ts/tsx/jsx through @babel/standalone when the lang says so) "
               "and imports from a blob against the shelf's import map. In a timeline it is an html source's `module` field; in a "
               "scene it is a track's `code` field. The module may export setup(ctx) with ctx = {root, params, assets, theme, W, H, "
               "width, height, fps, duration, api} (a scene track) or the clip's own box (a timeline clip), and it animates by "
               "geneva.onFrame(t) - a pure function of t. The law: never accumulate state across frames; rebuild by seeking "
               "(advance a simulation from 0 to t inside onFrame), so every frame is the same bytes whatever order it renders in. "
               "GSAP/anime timelines seek to t; Tone's clock is the virtual clock; three/pixi/curtains render under software GL, "
               "byte-deterministic; rapier steps a fixed dt from 0; d3/p5/paper/opentype draw from t. GLSL shaders run on webgl2 "
               "canvases; WGSL runs when navigator.gpu exists (probe first, fall back to webgl2).",
    "presets": "A motion preset is a ready-made module from the engine's own shelf - real code that spends the vendored "
               "frameworks (three, gsap + Text/MotionPath, d3, matter-js, curtains.gl, tone) and animates by the seek law. "
               "`scene presets` lists the catalog; `scene preset <id>` emits the same module twice: a scene `code` track "
               "(sceneTrack) and a timeline html clip's `module` source (timelineClip) - paste either verbatim. Beat and "
               "emphasis times arrive as params (seconds the editor measured), so the motion stays a pure function of t.",
}


# --------------------------------------------------------------------------
# CLI
# --------------------------------------------------------------------------

def load_timeline(path):
    try:
        return json.loads(Path(path).read_text())
    except Exception as exc:
        die("the timeline could not be read: %s" % exc, code="E101", path=str(path))


def main(argv):
    if not argv:
        print("geneva-chromium %s - the FUNCUT chromium motion engine" % ENGINE_VERSION, file=sys.stderr)
        sys.exit(2)
    if argv[0] in ("--version", "-v", "version"):
        print("geneva-chromium %s (chromium: %s)" % (ENGINE_VERSION, chromium_version(find_chromium() or "not found")))
        return
    args = argv[:]
    fmt = "text"
    if args and args[0] == "--format":
        if len(args) > 1:
            fmt = args[1]
        args = args[2:]
    if not args:
        die("no verb given", code="E101")
    verb, rest = args[0], args[1:]

    if verb == "probe":
        path = rest[0] if rest else ""
        exists = Path(path).is_file()
        # A probe that reports a missing file is a SUCCESSFUL probe: the
        # caller asked whether the file is there and got its answer. The
        # ok:false this used to answer counted as a sidecar failure on
        # the Rust side's circuit breaker, so an agent probing three
        # missing media files inside a minute opened the breaker and
        # every later bake was refused for sixty seconds.
        if exists and kind_of(path) == "unknown":
            # A file that is there but is not media is the engine's own
            # refusal, in the protocol's own wording: the caller's look-
            # before-you-build asked what this file is and the honest
            # answer is that the engine cannot read it.
            die("Invalid data found when processing input: %s is not a media file this engine reads" % path,
                code="E102", path=path)
        report = {"ok": True, "file": path, "exists": exists,
                  "size": Path(path).stat().st_size if exists else 0,
                  "kind": kind_of(path)}
        if exists:
            report.update(probe_media_facts(path))
        print(json.dumps(report))
        return

    if verb == "explain":
        code = rest[0] if rest else ""
        print(explain_text(code))
        return

    if verb == "guide":
        topic = (rest[0] if rest else "").lower()
        print(GUIDES.get(topic, "topics: " + ", ".join(sorted(GUIDES))))
        return

    if verb == "scene":
        return scene_cli(rest)

    if verb == "frameworks":
        return frameworks_cli(rest)

    # every remaining verb works on a timeline.json in the working directory
    if not rest:
        die("the %s verb needs a timeline" % verb, code="E101")
    timeline_path = Path(rest[0])
    stage_dir = timeline_path.parent
    timeline = load_timeline(timeline_path)

    flags = {}
    positional = []
    i = 1
    while i < len(rest):
        arg = rest[i]
        if arg in ("-o", "--output", "--at", "--width", "--frames", "--parts", "--audio"):
            if i + 1 < len(rest):
                flags[arg] = rest[i + 1]
                i += 2
                continue
        if arg in ("--probe", "--audio-only", "--frame-pipe"):
            flags[arg] = True
            if arg == "--frame-pipe" and i + 1 < len(rest) and not rest[i + 1].startswith("--"):
                i += 1  # swallow the pipe name; the png sequence is the contract
            i += 1
            continue
        positional.append(arg)
        i += 1

    if verb == "validate":
        report = validate_timeline(timeline, stage_dir, probe=bool(flags.get("--probe")))
        print(json.dumps(report))
        return

    if verb == "frame":
        out = flags.get("-o") or flags.get("--output") or "frame.png"
        at = parse_secs(flags.get("--at") or 0)
        width = int(flags["--width"]) if "--width" in flags else None
        report = render_single_frame(timeline, stage_dir, Path(out), at, width)
        print(json.dumps(report))
        return

    if verb == "plan":
        parts = int((flags.get("--parts") or "4"))
        total, fps, out_cfg = frame_count(timeline)
        name = flags.get("--output") or "reel.mp4"
        stem = Path(name).stem
        per = max(int(round(2 * fps)), int(total / max(1, parts)) if parts else total)
        ranges = []
        at = 0
        while at < total:
            hi = min(total, at + per)
            ranges.append([at, hi])
            at = hi
        if not ranges:
            ranges = [[0, total]]
        # a tail part shorter than the two-second floor folds into the one
        # before it - the engine refuses parts that small, honestly reported.
        floor = int(round(2 * fps))
        while len(ranges) > 1 and ranges[-1][1] - ranges[-1][0] < floor:
            last = ranges.pop()
            ranges[-1][1] = last[1]
        has_audio = bool(timeline.get("audio"))
        report = {"ok": True,
                  "parts": [{"frames": r, "output": "%s-p%02d.mp4" % (stem, i)} for i, r in enumerate(ranges)],
                  "summary": {"frames": total, "fps": fps, "engine": "chromium"}}
        if has_audio:
            report["audio"] = {"output": "audio.mp4"}
        print(json.dumps(report))
        return

    if verb == "render":
        out = flags.get("-o") or flags.get("--output")
        if not out:
            die("render needs -o", code="E101")
        frames_range = None
        if "--frames" in flags:
            m = re.match(r"(\d+)\.\.(\d+)", flags["--frames"])
            if not m:
                die("the --frames range must look like 0..30", code="E101")
            frames_range = (int(m.group(1)), int(m.group(2)))
        audio_only = bool(flags.get("--audio-only"))
        # A %04d.png pattern is a frame sequence whether or not a range is
        # given (comp partial bakes pass both); a plain file with --frames
        # is a farm video part; a plain file without a range is a full render.
        is_png_pattern = bool(re.search(r"%0?\d*d\.png$", out))
        if audio_only:
            report = render_video(timeline, stage_dir, Path(out), None, audio_only=True)
        elif is_png_pattern:
            report = render_png_sequence(timeline, stage_dir, out, frames_range)
        else:
            report = render_video(timeline, stage_dir, Path(out), frames_range)
        print(json.dumps(report))
        return

    if verb == "join":
        out = flags.get("-o") or flags.get("--output")
        if not out:
            die("join needs -o", code="E101")
        audio = flags.get("--audio")
        parts = [p for p in positional if p.endswith(".mp4")]
        join_parts(parts, audio, Path(out), stage_dir)
        print(json.dumps({"ok": True, "diagnostics": [], "summary": {"out": out, "parts": len(parts)}}))
        return

    die("unknown verb %r" % verb, code="E101")


def probe_media_facts(path):
    """The probe protocol's own facts, read from the file's header.

    The closed-source sidecar answered container, duration and the
    audio's own numbers from its decoder; the callers that read a
    probe assert those fields, so the chromium engine parses what the
    stdlib can parse honestly - WAV chunk by chunk, the image headers
    for their dimensions - and leaves the rest out rather than
    inventing it.
    """
    facts = {}
    try:
        import struct
        with open(path, "rb") as fh:
            head = fh.read(12)
            if head[:4] == b"RIFF" and head[8:12] == b"WAVE":
                facts["container"] = "wav"
                fh.seek(12)
                channels = sample_rate = bits = byte_rate = None
                data_size = 0
                while True:
                    chunk = fh.read(8)
                    if len(chunk) < 8:
                        break
                    cid, size = struct.unpack("<4sI", chunk)
                    if cid == b"fmt " and size >= 16:
                        fmt = fh.read(16)
                        (_fmt, channels, sample_rate, byte_rate,
                         _align, bits) = struct.unpack("<HHIIHH", fmt)
                    else:
                        fh.seek(size + (size & 1), 1)
                        if cid == b"data":
                            data_size = size
                audio = {}
                if channels:
                    audio["channels"] = channels
                if sample_rate:
                    audio["sample_rate"] = sample_rate
                if bits:
                    audio["bits_per_sample"] = bits
                if audio:
                    facts["audio"] = audio
                if byte_rate and data_size:
                    facts["duration"] = round(data_size / float(byte_rate), 3)
            elif head[:8] == b"\x89PNG\r\n\x1a\n":
                facts["container"] = "png"
                fh.seek(16)
                ihdr = fh.read(8)
                if len(ihdr) == 8:
                    w, h = struct.unpack(">II", ihdr)
                    facts["width"], facts["height"] = w, h
            elif head[:6] in (b"GIF87a", b"GIF89a"):
                facts["container"] = "gif"
                fh.seek(6)
                dims = fh.read(4)
                if len(dims) == 4:
                    w, h = struct.unpack("<HH", dims)
                    facts["width"], facts["height"] = w, h
            elif head[:3] == b"\xff\xd8\xff":
                facts["container"] = "jpeg"
                # Walk the markers to an SOF: the frame header the
                # dimensions live in.
                fh.seek(2)
                while True:
                    mark = fh.read(2)
                    if len(mark) < 2 or mark[0] != 0xFF:
                        break
                    if mark[1] in (0xC0, 0xC1, 0xC2, 0xC3):
                        sof = fh.read(7)
                        if len(sof) == 7:
                            h, w = struct.unpack(">HH", sof[1:5])
                            facts["width"], facts["height"] = w, h
                        break
                    length = fh.read(2)
                    if len(length) < 2:
                        break
                    fh.seek(struct.unpack(">H", length)[0] - 2, 1)
    except OSError:
        pass
    return facts


def kind_of(path):
    ext = Path(path).suffix.lower().lstrip(".")
    return {"png": "image", "jpg": "image", "jpeg": "image", "webp": "image",
            "mp4": "video", "mov": "video", "mkv": "video", "webm": "video",
            "wav": "audio", "mp3": "audio", "flac": "audio", "ogg": "audio", "m4a": "audio",
            "ttf": "font", "otf": "font", "ttc": "font", "woff": "font", "woff2": "font",
            "html": "html", "htm": "html", "css": "html", "srt": "html", "vtt": "html",
            "json": "lottie", "lottie": "lottie"}.get(ext, "unknown")


# --------------------------------------------------------------------------
# Scene system (the creativity layer beyond the geneva protocol)
# --------------------------------------------------------------------------

def scene_clip(clip_id, at=0.0, duration=5.0, params=None):
    """One ready-to-paste clip for any scene id, both doors.

    Templates (templates.js) and framework presets (motion_presets.py)
    live in one namespace here: an id resolves to whichever registry
    carries it. The return is ``(kind, sceneTrack, timelineClip)`` - the
    track for the scene document door, and the html clip carrying a
    module for the geneva timeline door, which is the door the Rust
    side's comp model and motion_bake ride.
    """
    params = params or {}
    if clip_id in TEMPLATE_IDS:
        module = TEMPLATE_CLIP_MODULE.replace("{id!r}", json.dumps(clip_id))
        track = {"template": clip_id, "at": at, "duration": duration, "z": 10}
        if params:
            track["params"] = dict(params)
        source = {"kind": "html", "width": "100%", "height": "100%",
                  "module": module, "lang": "js"}
        if params:
            source["params"] = dict(params)
        return ("template", track, {"start": "%gs" % at, "duration": "%gs" % duration,
                                    "source": source})
    # The framework presets keep their own door pair; motion_presets
    # raises the honest unknown-id error when neither registry has it.
    from motion_presets import preset_track, preset_timeline_clip
    track = preset_track(clip_id, at=at, duration=duration, z=10, params=params or None)
    clip = preset_timeline_clip(clip_id, at=at, duration=duration, params=params or None)
    return ("preset", track, clip)


def scene_cli(rest):
    if not rest:
        die("scene needs a verb: list | clip | render | demo | presets | preset", code="E101")
    verb, args = rest[0], rest[1:]
    if verb == "list":
        catalog = scene_catalog()
        print(json.dumps({"ok": True, "engine": "chromium", "engineVersion": ENGINE_VERSION,
                          "templates": catalog}, indent=2))
        return
    if verb == "presets":
        # the framework-backed preset library: ready-made module tracks
        # that spend the vendored shelf (docs/FRAMEWORKS.md is the law)
        from motion_presets import preset_catalog
        catalog = preset_catalog()
        print(json.dumps({"ok": True, "engine": "chromium", "engineVersion": ENGINE_VERSION,
                          "presets": catalog,
                          "summary": {"presets": len(catalog),
                                      "frameworks": sorted({fw for c in catalog for fw in c["frameworks"]})}},
                         indent=2))
        return
    if verb == "preset":
        # one preset, both doors: the scene `code` track and the timeline
        # html clip's `module` source - the same module rides either
        preset_id = args[0] if args else die("scene preset needs an id (scene presets lists them)", code="E101")
        out = None
        at = 0.0
        duration = 5.0
        i = 1
        while i < len(args):
            if args[i] in ("-o", "--output") and i + 1 < len(args):
                out = args[i + 1]; i += 2; continue
            if args[i] == "--at" and i + 1 < len(args):
                at = parse_secs(args[i + 1]); i += 2; continue
            if args[i] == "--duration" and i + 1 < len(args):
                duration = parse_secs(args[i + 1]); i += 2; continue
            i += 1
        from motion_presets import preset_track, preset_timeline_clip
        try:
            report = {
                "ok": True,
                "sceneTrack": preset_track(preset_id, at=at, duration=duration, z=10),
                "timelineClip": preset_timeline_clip(preset_id, at=at, duration=duration),
            }
        except KeyError as exc:
            die(str(exc.args[0]) if exc.args else "unknown preset", code="E101")
            return
        if out:
            Path(out).write_text(json.dumps(report, indent=2))
            print(json.dumps({"ok": True, "summary": {"out": out, "preset": preset_id}}))
        else:
            print(json.dumps(report, indent=2))
        return
    if verb == "clip":
        # One scene id - template or preset - as the timeline html clip
        # the Rust comp model bakes: the seam the auto-edit director and
        # the AI agent drive, because a clip carries params the caller
        # fills with the sentence's own words. No browser needed: the
        # module is generated, not rendered.
        clip_id = args[0] if args else die("scene clip needs an id (scene list / scene presets name them)", code="E101")
        at = 0.0
        duration = 5.0
        params = None
        out = None
        i = 1
        while i < len(args):
            if args[i] in ("-o", "--output") and i + 1 < len(args):
                out = args[i + 1]; i += 2; continue
            if args[i] == "--at" and i + 1 < len(args):
                at = parse_secs(args[i + 1]); i += 2; continue
            if args[i] == "--duration" and i + 1 < len(args):
                duration = parse_secs(args[i + 1]); i += 2; continue
            if args[i] == "--params" and i + 1 < len(args):
                try:
                    params = json.loads(args[i + 1])
                except ValueError as exc:
                    die("scene clip --params is not valid JSON: %s" % exc, code="E101")
                if not isinstance(params, dict):
                    die("scene clip --params must be a JSON object", code="E101")
                i += 2; continue
            i += 1
        known = clip_id in TEMPLATE_IDS
        if not known:
            # The preset registry is importable without a browser; a
            # miss there is an honest error naming both shelves.
            try:
                from motion_presets import PRESET_IDS
                known = clip_id in PRESET_IDS
            except ImportError:
                known = False
        if not known:
            die("unknown scene %r - the shelves: scene list (templates) and scene presets (framework presets)"
                % clip_id, code="E101")
        kind, track, clip = scene_clip(clip_id, at=at, duration=duration, params=params)
        report = {"ok": True, "engine": "chromium", "engineVersion": ENGINE_VERSION,
                  "id": clip_id, "kind": kind,
                  "sceneTrack": track, "timelineClip": clip}
        if out:
            Path(out).write_text(json.dumps(report, indent=2))
            print(json.dumps({"ok": True, "summary": {"out": out, "scene": clip_id, "kind": kind}}))
        else:
            print(json.dumps(report, indent=2))
        return
    if verb == "demo":
        out = "showreel.json"
        free = False
        quick = False
        i = 0
        while i < len(args):
            if args[i] in ("-o", "--output") and i + 1 < len(args):
                out = args[i + 1]
                i += 2
                continue
            if args[i] == "--free":
                free = True
                i += 1
                continue
            if args[i] == "--quick":
                quick = True
                i += 1
                continue
            i += 1
        if free:
            from free_showcase import free_showcase_scene
            scene = free_showcase_scene(quick=quick)
        else:
            scene = demo_scene()
        Path(out).write_text(json.dumps(scene, indent=2))
        libs = sorted({fw for t in scene["tracks"] for fw in (t.get("frameworks") or [])})
        print(json.dumps({"ok": True, "summary": {"out": out, "tracks": len(scene["tracks"]),
                          "codeTracks": sum(1 for t in scene["tracks"] if t.get("code")),
                          "libraries": libs}}))
        return
    if verb == "render":
        scene_path = Path(args[0]) if args else die("scene render needs a scene.json", code="E101")
        out = None
        crf = None
        pngs = None
        i = 1
        while i < len(args):
            if args[i] in ("-o", "--output") and i + 1 < len(args):
                out = args[i + 1]; i += 2; continue
            if args[i] == "--crf" and i + 1 < len(args):
                crf = int(args[i + 1]); i += 2; continue
            if args[i] == "--pngs" and i + 1 < len(args):
                pngs = args[i + 1]; i += 2; continue
            i += 1
        if not out and not pngs:
            die("scene render needs -o out.mp4 and/or --pngs dir", code="E101")
        scene = json.loads(scene_path.read_text())
        stage_dir = scene_path.parent
        if out:
            report = render_scene_video(scene, stage_dir, Path(out), crf, pngs)
        else:
            report = render_scene_pngs(scene, stage_dir, Path(pngs))
        print(json.dumps(report))
        return
    die("unknown scene verb %r" % verb, code="E101")


def render_scene_pngs(scene, stage_dir, pngs_dir):
    width = int(scene.get("width") or 1920)
    height = int(scene.get("height") or 1080)
    fps = float(scene.get("fps") or 30)
    total = max(1, int(round(float(scene.get("duration") or 0) * fps)))
    pngs_dir = Path(pngs_dir)
    pngs_dir.mkdir(parents=True, exist_ok=True)
    browser = Browser(width, height)
    frameworks, need_babel = frameworks_of(scene, scene=True)
    server = StageServer(stage_dir, frameworks, need_babel)
    workers = worker_count(total)
    errors = []

    def run_worker(lo, hi):
        try:
            render_range(
                lambda: Page(browser, stage_dir, width, height, server=server),
                lambda page: page.build_scene(scene),
                fps,
                lambda i: pngs_dir / ("%04d.png" % (i + 1)),
                lo, hi,
            )
        except Exception as exc:
            errors.append(str(exc))

    threads = []
    try:
        for lo, hi in split_range(0, total, workers):
            t = threading.Thread(target=run_worker, args=(lo, hi))
            t.start(); threads.append(t); time.sleep(0.4)
        for t in threads:
            t.join()
    finally:
        server.close()
        browser.close()
    if errors:
        die("scene render failed: " + errors[0][:400], code="E504")
    return {"ok": True, "diagnostics": [], "summary": {"frames": total, "out": str(pngs_dir)}}


def scene_catalog():
    """Read the catalog from templates.js by rendering it in a tiny page."""
    if not TEMPLATES_JS:
        return []
    browser = None
    server = None
    try:
        browser = Browser(64, 64)
        stage = tempfile.mkdtemp(prefix="gc-cat-")
        server = StageServer(stage)
        page = Page(browser, stage, 64, 64, server=server)
        catalog = page.cdp.evaluate("JSON.stringify((window.__GCS && __GCS.catalog) ? __GCS.catalog() : [])")
        page.close()
        return json.loads(catalog or "[]")
    except Exception as exc:
        log("catalog failed:", exc)
        return []
    finally:
        if server:
            server.close()
        if browser:
            browser.close()


def demo_scene():
    """A 58-second sampler of the whole template library, horizontal 1080p.

    Act one is the founding families; act two walks every one of the 16
    newer templates (kinetic type II, data II, generative backgrounds II,
    beat-synced physics, CSS-3D camera moves, SVG craft) in its own slot.
    """
    return {
        "width": 1920, "height": 1080, "fps": 30, "duration": 58, "background": "#07070c",
        "theme": {
            "colors": ["#6ee7ff", "#a78bfa", "#f472b6"],
            "font": "Inter", "text": "#f8fafc", "accent": "#6ee7ff",
        },
        "tracks": [
            # ---- act one: the founding families (0 - 20s)
            {"template": "gradient-mesh", "at": 0, "duration": 20, "z": 0, "params": {"speed": 0.4}},
            {"template": "particle-field", "at": 0, "duration": 20, "z": 1, "params": {"count": 90}},
            {"template": "cinematic-title", "at": 0.5, "duration": 4.5, "z": 10,
             "params": {"kicker": "FUNCUT", "title": "CHROMIUM MOTION", "subtitle": "the web platform, deterministic"}},
            {"template": "kinetic-type", "at": 5.5, "duration": 4.5, "z": 10,
             "params": {"words": ["HTML", "CSS", "JAVASCRIPT", "SVG", "CANVAS", "WEBGL"]}},
            {"template": "stat-counter", "at": 10.5, "duration": 4, "z": 10,
             "params": {"label": "frames per second on a laptop", "to": 141, "suffix": ""}},
            {"template": "glitch-text", "at": 15, "duration": 2.4, "z": 10,
             "params": {"text": "ZERO COMPROMISES"}},
            {"template": "cta-subscribe", "at": 17.4, "duration": 2.6, "z": 10,
             "params": {"text": "FUNCUT x CHROMIUM"}},
            # ---- act two: the newer families (20 - 58s)
            {"template": "contour-lines", "at": 20, "duration": 8, "z": 0, "params": {"speed": 0.5}},
            {"template": "word-cascade", "at": 20.2, "duration": 3.8, "z": 10,
             "params": {"words": ["EVERY", "WORD", "LANDS"]}},
            {"template": "split-flap", "at": 24.4, "duration": 3.8, "z": 10,
             "params": {"text": "SECOND ACT"}},
            {"template": "parallax-depth", "at": 28, "duration": 8, "z": 1, "params": {"speed": 0.32}},
            {"template": "glyph-wave", "at": 28.6, "duration": 3.6, "z": 10, "params": {"text": "ON A WAVE"}},
            {"template": "write-on", "at": 32.8, "duration": 3.8, "z": 10,
             "params": {"text": "funcut", "caption": "written by the engine itself"}},
            {"template": "dot-wave", "at": 36, "duration": 8, "z": 0, "params": {"gap": 72}},
            {"template": "line-draw", "at": 36.2, "duration": 3.8, "z": 10,
             "params": {"label": "RENDERS PER MINUTE"}},
            {"template": "bar-race", "at": 40.4, "duration": 3.8, "z": 10},
            {"template": "hex-plexus", "at": 44, "duration": 8, "z": 0, "params": {"size": 96}},
            {"template": "radial-gauge", "at": 44.2, "duration": 3.6, "z": 10,
             "params": {"label": "GPU DUTY CYCLE", "to": 86, "suffix": "%"}},
            {"template": "orbit-cards", "at": 48.2, "duration": 3.6, "z": 10, "params": {"speed": 26}},
            {"template": "bokeh-drift", "at": 52, "duration": 6, "z": 0, "params": {"count": 22}},
            {"template": "morph-blob", "at": 52, "duration": 6, "z": 1, "params": {"speed": 0.5}},
            {"template": "beat-pulse", "at": 52.2, "duration": 5.6, "z": 10,
             "params": {"beats": [0, 0.55, 1.1, 1.65, 2.2, 2.75, 3.3, 3.85, 4.4, 4.95], "energy": 1.1}},
            {"template": "bounce-stickers", "at": 52.4, "duration": 5.4, "z": 11,
             "params": {"beats": [0.1, 0.65, 1.2, 1.75, 2.3, 2.85]}},
        ],
    }


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except BrokenPipeError:
        pass
