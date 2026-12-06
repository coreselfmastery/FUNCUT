#!/usr/bin/env python3
"""Keep the motion engine's installer honest.

The closed-source geneva sidecar is gone: the motion engine is the
chromium one (chrome-headless-shell staged by chromium-engine/install.sh,
wrapped by the geneva-chromium shim). This gate holds the removal and
the wiring, the way it once held the sidecar's SHA-256 pins:

- the installer must not download a geneva release binary any more;
- it must stage the chromium engine and link the geneva-chromium
  wrapper where the engine's own discovery finds it;
- the wrapper it links must be a shim that execs the checkout's real
  wrapper (a copy would resolve the wrong directory);
- the Rust engine must still speak the wrapper's major version.
"""

from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
INSTALLER = ROOT / "install-linux.sh"
ENGINE_INSTALL = ROOT / "chromium-engine" / "install.sh"
ENGINE_WRAPPER = ROOT / "chromium-engine" / "geneva-chromium"


def main() -> int:
    installer = INSTALLER.read_text(encoding="utf-8")

    # 1. No closed-source sidecar downloads: a geneva-render release URL
    #    anywhere in the installer is the binary sneaking back.
    if re.search(r"geneva-render/geneva/releases/download", installer):
        raise SystemExit(
            "install-linux.sh still downloads the closed-source geneva binary; "
            "the chromium engine (chromium-engine/install.sh) is the motion engine"
        )
    if "GENEVA_URL=" in installer:
        raise SystemExit("install-linux.sh still carries a GENEVA_URL pin")
    print("no closed-source geneva download remains in the installer")

    # 2. The motion-engine section, whole.
    section = installer.split("# ── the motion engine", 1)[-1].split(
        "# ── the motion fonts", 1
    )[0]
    for needed in (
        'ENGINE_DIR=',
        '"$ENGINE_DIR/install.sh"',
        "$HOME/.local/bin/geneva-chromium",
    ):
        if needed not in section:
            raise SystemExit(f"the motion-engine section lost its {needed!r} wiring")
    # The wrapper it installs must exec the checkout's own wrapper, never
    # a copy: the wrapper resolves its engine beside itself.
    if 'exec "%s/geneva-chromium"' not in section:
        raise SystemExit(
            "the geneva-chromium on PATH must be a shim exec-ing the checkout's wrapper"
        )
    print("the installer stages the chromium engine and links the wrapper")

    # 3. The pieces the installer stages exist in the tree.
    if not ENGINE_INSTALL.is_file() or not ENGINE_WRAPPER.is_file():
        raise SystemExit("chromium-engine/install.sh or geneva-chromium is missing")
    if "chrome-headless-shell" not in ENGINE_INSTALL.read_text(encoding="utf-8"):
        raise SystemExit("chromium-engine/install.sh no longer fetches chrome-headless-shell")
    print("chromium-engine/install.sh and the geneva-chromium wrapper are in the tree")

    # 4. The Rust engine and the wrapper still speak the same major:
    #    the wrapper's ENGINE_VERSION major must equal the crate's
    #    TESTED_VERSION major, the handshake every bake depends on.
    engine_py = (ROOT / "chromium-engine" / "chromium_motion.py").read_text(
        encoding="utf-8"
    )
    wrapper = re.search(r'ENGINE_VERSION = "([^"]+)"', engine_py)
    engine_rs = (ROOT / "src" / "crates" / "concat-motion" / "src" / "chromium.rs").read_text(
        encoding="utf-8"
    )
    tested = re.search(r'pub const TESTED_VERSION: &str = "([^"]+)"', engine_rs)
    if not wrapper or not tested:
        raise SystemExit("could not read the wrapper's or the crate's engine version")
    if wrapper.group(1).split(".")[0] != tested.group(1).split(".")[0]:
        raise SystemExit(
            f"geneva-chromium {wrapper.group(1)} and the crate's tested "
            f"{tested.group(1)} disagree on the major the handshake checks"
        )
    print(
        f"the wrapper ({wrapper.group(1)}) and the crate "
        f"({tested.group(1)}) agree on the protocol major"
    )

    # 5. No closed-source binary anywhere in the shipping tree: the
    #    packages stage the chromium engine, and a `geneva` file (or a
    #    download row for one) would be the retired sidecar sneaking
    #    back into an install.
    for holder in (
        ROOT / ".github" / "workflows" / "build-app.yml",
        ROOT / "assets" / "linux" / "nfpm.yaml",
        ROOT / "assets" / "arch" / "PKGBUILD",
    ):
        text = holder.read_text(encoding="utf-8")
        if re.search(r"/opt/concat/geneva\b|cp .*\bgeneva\b|src: geneva\b", text):
            raise SystemExit(
                f"{holder.name} still stages a geneva binary beside the executable; "
                "the chromium engine tree is what ships now"
            )
    print("no workflow or package stages the retired geneva binary")

    print("Motion engine installer policy: fail closed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
