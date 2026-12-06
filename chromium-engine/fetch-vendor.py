#!/usr/bin/env python3
# SPDX-License-Identifier: AGPL-3.0-or-later
# SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors
"""
fetch-vendor — pin the JavaScript framework library shelf for the engine.

Downloads every library the free-composition runtime can spend into
vendor/ and writes vendor/manifest.json, the catalog the `frameworks`
verb serves. Every pin is a URL + sha256; a re-run verifies bytes and
skips what it already has, so the shelf is reproducible on PC, Kaggle
and CI alike. Offline machines simply lack the shelf: timelines and
scenes that never name a framework never touch it.

The shelf (import-mapped ESM where the library ships ESM, UMD globals
where it ships UMD):

  react 18, react-dom 18, three.js, @react-three/fiber, @react-three/drei,
  @react-three/rapier (deterministic WASM physics), pixi.js v8,
  gsap 3 (+ Text / MotionPath plugins), anime.js, p5.js, paper.js,
  opentype.js, tone.js, d3 v7, curtains.gl, lottie-web, matter-js,
  @babel/standalone (TypeScript / TSX in the page), the Tailwind Play
  engine - HTML5, CSS, SVG, Canvas, WebGL/GLSL and WebGPU/WGSL are the
  platform the page itself already is.

Usage:  python3 fetch-vendor.py [--force] [--check]
"""

import argparse
import hashlib
import json
import re
import sys
import time
import urllib.request
from pathlib import Path

VENDOR = Path(__file__).resolve().parent / "vendor"

# ---------------------------------------------------------------------------
# The pins. kind: "esm"  -> an ES module mapped by the import map
#               "umd"  -> a classic script defining a global
#               "umd-module" -> UMD served to importers too (side-effect import)
# ---------------------------------------------------------------------------
LIBRARIES = [
    # -- ESM shelf (import map: bare specifier -> /gc-vendor/<file>) -------
    {
        "name": "react", "version": "18.3.1", "kind": "esm", "global": "React",
        "url": "https://esm.sh/react@18.3.1/es2022/react.mjs", "file": "react.mjs",
        "license": "MIT", "import": "react",
    },
    {
        "name": "react/jsx-runtime", "version": "18.3.1", "kind": "esm", "global": None,
        "url": "esmstub:https://esm.sh/react@18.3.1/jsx-runtime",
        "file": "react-jsx-runtime.mjs", "license": "MIT", "import": "react/jsx-runtime",
    },
    {
        "name": "react/jsx-dev-runtime", "version": "18.3.1", "kind": "esm", "global": None,
        "url": "esmstub:https://esm.sh/react@18.3.1/jsx-dev-runtime",
        "file": "react-jsx-dev-runtime.mjs", "license": "MIT", "import": "react/jsx-dev-runtime",
    },
    {
        "name": "react-dom", "version": "18.3.1", "kind": "esm", "global": None,
        "url": "esmstub:https://esm.sh/react-dom@18.3.1?external=react",
        "file": "react-dom.mjs", "license": "MIT", "import": "react-dom",
    },
    {
        "name": "react-dom-client", "version": "18.3.1", "kind": "esm", "global": None,
        "url": "esmstub:https://esm.sh/react-dom@18.3.1/client?external=react",
        "file": "react-dom-client.mjs", "license": "MIT", "import": "react-dom/client",
    },
    {
        "name": "three", "version": "0.169.0", "kind": "esm", "global": None,
        "url": "https://cdn.jsdelivr.net/npm/three@0.169.0/build/three.module.js",
        "file": "three.module.js", "license": "MIT", "import": "three",
    },
    {
        "name": "@react-three/fiber", "version": "8.17.10", "kind": "esm", "global": None,
        "url": "esmstub:https://esm.sh/@react-three/fiber@8.17.10?bundle&external=react,react-dom",
        "file": "react-three-fiber.mjs", "license": "MIT", "import": "@react-three/fiber",
    },
    {
        "name": "@react-three/drei", "version": "9.114.3", "kind": "esm", "global": None,
        "url": "esmstub:https://esm.sh/@react-three/drei@9.114.3?bundle&external=react,react-dom,three,@react-three/fiber",
        "file": "react-three-drei.mjs", "license": "MIT", "import": "@react-three/drei",
    },
    {
        "name": "@react-three/rapier", "version": "1.4.0", "kind": "esm", "global": None,
        "url": "esmstub:https://esm.sh/@react-three/rapier@1.4.0?bundle&external=react,react-dom,three,@react-three/fiber",
        "file": "react-three-rapier.mjs", "license": "MIT", "import": "@react-three/rapier",
    },
    {
        "name": "pixi.js", "version": "8.6.6", "kind": "esm", "global": None,
        "url": "https://cdn.jsdelivr.net/npm/pixi.js@8.6.6/dist/pixi.min.mjs",
        "file": "pixi.min.mjs", "license": "MIT", "import": "pixi.js",
    },
    # -- UMD shelf (classic <script> globals; importable for side effects) --
    {
        "name": "gsap", "version": "3.13.0", "kind": "umd", "global": "gsap",
        "url": "https://unpkg.com/gsap@3.13.0/dist/gsap.min.js",
        "file": "gsap.min.js", "license": "MIT (GSAP is free since 3.13)", "import": "gsap",
    },
    {
        "name": "gsap/TextPlugin", "version": "3.13.0", "kind": "umd-plugin", "global": None,
        "url": "https://unpkg.com/gsap@3.13.0/dist/TextPlugin.min.js",
        "file": "gsap-TextPlugin.min.js", "license": "MIT", "import": None,
    },
    {
        "name": "gsap/MotionPathPlugin", "version": "3.13.0", "kind": "umd-plugin", "global": None,
        "url": "https://unpkg.com/gsap@3.13.0/dist/MotionPathPlugin.min.js",
        "file": "gsap-MotionPathPlugin.min.js", "license": "MIT", "import": None,
    },
    {
        "name": "animejs", "version": "3.2.2", "kind": "umd", "global": "anime",
        "url": "https://cdn.jsdelivr.net/npm/animejs@3.2.2/lib/anime.min.js",
        "file": "anime.min.js", "license": "MIT", "import": "animejs",
    },
    {
        "name": "p5", "version": "1.11.13", "kind": "umd", "global": "p5",
        "url": "https://cdn.jsdelivr.net/npm/p5@1.11.13/lib/p5.min.js",
        "file": "p5.min.js", "license": "LGPL-2.1", "import": "p5",
    },
    {
        "name": "paper", "version": "0.12.17", "kind": "umd", "global": "paper",
        "url": "https://cdn.jsdelivr.net/npm/paper@0.12.17/dist/paper-full.min.js",
        "file": "paper-full.min.js", "license": "MIT", "import": "paper",
    },
    {
        "name": "opentype.js", "version": "1.3.4", "kind": "umd", "global": "opentype",
        "url": "https://cdn.jsdelivr.net/npm/opentype.js@1.3.4/dist/opentype.min.js",
        "file": "opentype.min.js", "license": "MIT", "import": "opentype.js",
    },
    {
        "name": "tone", "version": "15.0.4", "kind": "umd", "global": "Tone",
        "url": "https://cdn.jsdelivr.net/npm/tone@15.0.4/build/Tone.js",
        "file": "Tone.js", "license": "MIT", "import": "tone",
    },
    {
        "name": "d3", "version": "7.9.0", "kind": "umd", "global": "d3",
        "url": "https://cdn.jsdelivr.net/npm/d3@7.9.0/dist/d3.min.js",
        "file": "d3.min.js", "license": "ISC", "import": "d3",
    },
    {
        "name": "curtains.gl", "version": "8.1.6", "kind": "umd", "global": "Curtains",
        "url": "https://cdn.jsdelivr.net/npm/curtainsjs@8.1.6/dist/curtains.umd.min.js",
        "file": "curtains.umd.min.js", "license": "MIT", "import": "curtains.gl",
    },
    {
        "name": "lottie-web", "version": "5.12.2", "kind": "umd", "global": "lottie",
        "url": "https://cdn.jsdelivr.net/npm/lottie-web@5.12.2/build/player/lottie.min.js",
        "file": "lottie.min.js", "license": "MIT", "import": "lottie-web",
    },
    {
        "name": "matter-js", "version": "0.20.0", "kind": "umd", "global": "Matter",
        "url": "https://cdn.jsdelivr.net/npm/matter-js@0.20.0/build/matter.min.js",
        "file": "matter.min.js", "license": "MIT", "import": "matter-js",
    },
    # -- the transpilers and style engines the page itself needs -----------
    {
        "name": "@babel/standalone", "version": "7.26.4", "kind": "umd", "global": "Babel",
        "url": "https://unpkg.com/@babel/standalone@7.26.4/babel.min.js",
        "file": "babel.min.js", "license": "MIT", "import": "@babel/standalone",
    },
    {
        "name": "tailwindcss-play", "version": "3.4.16", "kind": "umd", "global": "tailwind",
        "url": "https://cdn.tailwindcss.com/3.4.16",
        "file": "tailwindplay.js", "license": "MIT", "import": None,
    },
]


def fetch(url, timeout=90):
    req = urllib.request.Request(url, headers={"User-Agent": "funcut-vendor/1.0"})
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return resp.read()


def resolve_esm_stub(url):
    """esm.sh answers a build request with a re-export stub; follow it.

    The stub body is `export * from "/pkg@ver/<hash>/es2022/x.mjs"` (or a
    bundle target); the referenced path on esm.sh is the single-file build
    whose only imports are the externals we asked for - exactly the file
    the vendor shelf wants.
    """
    body = fetch(url).decode("utf-8", "replace")
    m = re.search(r'from\s+"(/[^"]+\.mjs)"', body)
    if not m:
        raise RuntimeError("esm.sh stub did not name its module: " + body[:200])
    return "https://esm.sh" + m.group(1), m.group(1)


def sha256(data):
    return hashlib.sha256(data).hexdigest()


# ---------------------------------------------------------------------------
# The closure pass: a vendored ESM file may still import dependencies by
# absolute esm.sh path ("/scheduler@^0.21.0/cjs/..."). At render time that
# would be a network fetch - nondeterministic and offline-hostile. This pass
# walks every absolute import, downloads it once, rewrites the parent to a
# local relative path, and recurses. Instances that must stay singletons
# (three, react, react-dom, the fiber) alias to the top-level vendored copy
# instead of a private second instance.
# ---------------------------------------------------------------------------

# absolute esm.sh paths that are really a top-level library we already pin;
# aliasing them keeps one React, one three, one fiber across the shelf.
ALIAS_BARE = [
    ("three", "three"),
    ("react", "react"),
    ("react-dom", "react-dom"),
    ("@react-three/fiber", "@react-three/fiber"),
]

IMPORT_RE = re.compile(r'((?:from|import)\s*)(\s*)("(/[^"]+)")')


def sanitize_dep_name(path):
    name = path.lstrip("/")
    name = re.sub(r"[@^~><=*?&=/]", "_", name)
    name = re.sub(r"[^A-Za-z0-9._-]", "_", name)
    name = re.sub(r"_+", "_", name)
    if len(name) > 120:
        name = name[:100] + "__" + hashlib.sha1(path.encode()).hexdigest()[:12]
    if not name.endswith(".mjs") and not name.endswith(".js"):
        name += ".mjs"
    return "deps/" + name


def esm_closure(path, seen, manifest_rows):
    """Rewrite absolute esm.sh imports in `path` to local vendored files."""
    text = path.read_text(encoding="utf-8", errors="replace")
    changed = False
    deps_needed = []

    def replace(match):
        nonlocal changed
        lead, gap, quoted, dep = match.group(1), match.group(2), match.group(3), match.group(4)
        if gap:
            return match.group(0)  # `from "..."` with a space is runtime text, not an import
        # singleton aliases: "/three@>=0.133?..." -> "three"
        for prefix, bare in ALIAS_BARE:
            if dep == "/" + prefix or dep.startswith("/" + prefix + "@") or dep.startswith("/" + prefix + "/"):
                if bare in ("three", "react", "react-dom") or dep.startswith("/@react-three/fiber"):
                    changed = True
                    return lead + '"' + bare + '"'
        if dep.startswith("/node/") or dep.startswith("/"):
            deps_needed.append(dep)
            return match.group(0)  # positions patched after we know local names

    text = IMPORT_RE.sub(replace, text)

    for dep in deps_needed:
        local = sanitize_dep_name(dep)
        url = "https://esm.sh" + dep
        dest = VENDOR / local
        if not dest.is_file():
            time.sleep(0.12)
            data = fetch(url)
            if len(data) < 16:
                raise RuntimeError("dep %s: empty" % dep)
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes(data)
            manifest_rows.append({
                "name": dep, "kind": "esm-dep", "file": local,
                "url": url, "sha256": sha256(data), "bytes": len(data),
            })
            print("  dep     %-58s (%.1f KB)" % (dep[:58], len(data) / 1024))
            # recurse: the dependency may import further absolute paths
            esm_closure(dest, seen, manifest_rows)
        # rewrite every absolute reference to a local relative path:
        # a top-level file says ./deps/x.mjs; a dep says its sibling x.mjs
        if path.parent == VENDOR:
            target = "./" + local
        else:
            target = "./" + Path(local).name
        text = text.replace('"' + dep + '"', '"' + target + '"')
        changed = True

    if changed:
        path.write_text(text, encoding="utf-8")
    return text


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--force", action="store_true", help="re-download even when the pin matches")
    ap.add_argument("--check", action="store_true", help="verify bytes and exit; download nothing missing")
    args = ap.parse_args()

    VENDOR.mkdir(exist_ok=True)
    manifest_path = VENDOR / "manifest.json"
    manifest = {"generator": "fetch-vendor.py", "shelf": []}
    failures = []

    for lib in LIBRARIES:
        entry = {
            "name": lib["name"], "version": lib["version"], "kind": lib["kind"],
            "file": lib["file"], "global": lib.get("global"), "import": lib.get("import"),
            "license": lib.get("license"),
        }
        dest = VENDOR / lib["file"]
        url = lib["url"]
        try:
            if url.startswith("esmstub:"):
                real_url, _ = resolve_esm_stub(url[len("esmstub:"):])
                url = real_url
                entry["resolvedUrl"] = real_url
            entry["url"] = url
            if dest.is_file() and not args.force:
                data = dest.read_bytes()
                if sha256(data) == (json.loads(manifest_path.read_text())["shelf"] if False else None):
                    pass  # never reached; kept simple below
            if dest.is_file():
                data = dest.read_bytes()
                digest = sha256(data)
                have = None
                if manifest_path.is_file():
                    try:
                        old = {row["file"]: row.get("sha256") for row in json.loads(manifest_path.read_text())["shelf"]}
                        have = old.get(lib["file"])
                    except Exception:
                        have = None
                if have == digest and not args.force:
                    entry["sha256"] = digest
                    entry["bytes"] = len(data)
                    manifest["shelf"].append(entry)
                    print("  ok      %-28s %s (pinned)" % (lib["name"], lib["version"]))
                    continue
                if args.check:
                    failures.append("%s: bytes differ from the pin" % lib["name"])
                    continue
            if args.check:
                failures.append("%s: missing from the shelf" % lib["name"])
                continue
            time.sleep(0.15)
            data = fetch(url)
            if len(data) < 512:
                raise RuntimeError("suspiciously small (%d bytes)" % len(data))
            dest.write_bytes(data)
            # the closure pass pins every absolute-path dependency locally
            if lib["kind"] == "esm":
                esm_closure(dest, set(), manifest["shelf"])
                data = dest.read_bytes()
            entry["sha256"] = sha256(data)
            entry["bytes"] = len(data)
            manifest["shelf"].append(entry)
            print("  fetched %-28s %s (%.1f KB)" % (lib["name"], lib["version"], len(data) / 1024))
        except Exception as exc:
            failures.append("%s: %s" % (lib["name"], str(exc)[:160]))
            print("  FAIL    %-28s %s" % (lib["name"], str(exc)[:120]))

    manifest["shelfCount"] = len(manifest["shelf"])
    manifest["libraryCount"] = len(LIBRARIES)
    if not args.check or manifest["shelf"]:
        manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")

    if failures:
        print("\n%d failure(s):" % len(failures))
        for f in failures:
            print("  -", f)
        sys.exit(1)
    print("\nshelf pinned: %d/%d libraries, %.1f MB total" % (
        len(manifest["shelf"]), len(LIBRARIES),
        sum((VENDOR / r["file"]).stat().st_size for r in manifest["shelf"]) / 2**20))


if __name__ == "__main__":
    main()
