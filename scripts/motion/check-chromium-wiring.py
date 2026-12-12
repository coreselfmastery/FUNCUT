#!/usr/bin/env python3
"""Keep the motion engine's installer and wiring honest.

The closed-source geneva sidecar is gone: the motion engine is the
chromium one (chrome-headless-shell staged by chromium-engine/install.sh,
wrapped by the chromium-shell shim). This gate holds the removal and
the wiring, the way it once held the sidecar's SHA-256 pins:

- the installer must not download a geneva release binary any more;
- it must stage the chromium engine and link the chromium-shell
  wrapper where the engine's own discovery finds it;
- the wrapper it links must be a shim that execs the checkout's real
  wrapper (a copy would resolve the wrong directory);
- the Rust engine must still speak the wrapper's major version;
- the old engine's name must stay gone from the code that replaced it.
"""

from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
INSTALLER = ROOT / "install-linux.sh"
ENGINE_INSTALL = ROOT / "chromium-engine" / "install.sh"
ENGINE_WRAPPER = ROOT / "chromium-engine" / "chromium-shell"
MOTION_CRATE = ROOT / "src" / "crates" / "concat-motion"
DEPS_LOCK = ROOT / "scripts" / "ci" / "deps.lock"
BUILD_APP = ROOT / ".github" / "workflows" / "build-app.yml"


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
        "ENGINE_DIR=",
        '"$ENGINE_DIR/install.sh"',
        "$HOME/.local/bin/chromium-shell",
    ):
        if needed not in section:
            raise SystemExit(f"the motion-engine section lost its {needed!r} wiring")
    # The wrapper it installs must exec the checkout's own wrapper, never
    # a copy: the wrapper resolves its engine beside itself.
    if 'exec "%s/chromium-shell"' not in section:
        raise SystemExit(
            "the chromium-shell on PATH must be a shim exec-ing the checkout's wrapper"
        )
    # The old sidecar's honoured names must be gone from the section: an
    # install that still finds a `geneva` binary is an install that can
    # still bake on the engine this fork removed.
    for gone in ("command -v geneva", "/opt/concat/geneva", ".local/bin/geneva"):
        if gone in section:
            raise SystemExit(
                f"the motion-engine section still honours the removed engine ({gone})"
            )
    print("the installer stages the chromium engine and links the wrapper")

    # 3. The pieces the installer stages exist in the tree.
    if not ENGINE_INSTALL.is_file() or not ENGINE_WRAPPER.is_file():
        raise SystemExit("chromium-engine/install.sh or chromium-shell is missing")
    if "chrome-headless-shell" not in ENGINE_INSTALL.read_text(encoding="utf-8"):
        raise SystemExit("chromium-engine/install.sh no longer fetches chrome-headless-shell")
    print("chromium-engine/install.sh and the chromium-shell wrapper are in the tree")

    # 4. The Rust engine and the wrapper still speak the same major:
    #    the wrapper's ENGINE_VERSION major must equal the crate's
    #    TESTED_VERSION major, the handshake every bake depends on.
    engine_py = (ROOT / "chromium-engine" / "chromium_motion.py").read_text(
        encoding="utf-8"
    )
    wrapper = re.search(r'ENGINE_VERSION = "([^"]+)"', engine_py)
    chromium_rs = (MOTION_CRATE / "src" / "chromium.rs").read_text(encoding="utf-8")
    tested = re.search(r'pub const TESTED_VERSION: &str = "([^"]+)"', chromium_rs)
    if not wrapper or not tested:
        raise SystemExit("could not read the wrapper's or the crate's engine version")
    if wrapper.group(1).split(".")[0] != tested.group(1).split(".")[0]:
        raise SystemExit(
            f"chromium-shell {wrapper.group(1)} and the crate's tested "
            f"{tested.group(1)} disagree on the major the handshake checks"
        )
    print(
        f"the wrapper ({wrapper.group(1)}) and the crate "
        f"({tested.group(1)}) agree on the protocol major"
    )

    # 5. The removed engine's name stays gone where it was replaced: the
    #    motion crate, the adapters, the engine directory and the release
    #    lock carry no geneva at all. (concat-project keeps the legacy
    #    spelling only as an accepted alias for old project documents.)
    for scope, label in (
        (MOTION_CRATE, "src/crates/concat-motion"),
        (ROOT / "src" / "crates" / "motion-adapter", "src/crates/motion-adapter"),
        (ROOT / "chromium-engine", "chromium-engine"),
    ):
        for path in scope.rglob("*"):
            if path.is_file() and path.suffix in {".rs", ".py", ".js", ".toml", ".md", ".sh", ".json"}:
                text = path.read_text(encoding="utf-8", errors="replace")
                if "geneva" in text.lower():
                    raise SystemExit(f"{label} still names the removed engine: {path}")
    if "geneva" in DEPS_LOCK.read_text(encoding="utf-8").lower():
        raise SystemExit("scripts/ci/deps.lock still pins a geneva download")
    build_app = BUILD_APP.read_text(encoding="utf-8")
    if "geneva-linux64" in build_app or "geneva.tar.gz" in build_app:
        raise SystemExit("build-app.yml still fetches the closed-source sidecar")
    print("no geneva remains in the motion crate, the engine or the release lock")

    print("Motion engine installer policy: fail closed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
