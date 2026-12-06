#!/usr/bin/env python3
"""The bootstrap: an install that survives the session, chosen once.

Two ways to put `concat` on a Kaggle machine, and the promise each makes:

- **source** (the default): the same machine builds `concat` from this
  repository's `main` — the work that is not in a release yet, which is
  the work the notebook exists to spend — with sccache warmth kept in
  `/kaggle/working` so a later edge session links in a fraction of the
  first. The CI-proven recipe, run where the CI runs it: thin LTO, pinned
  natives, staged libraries, Geneva beside the binary. After the build,
  one MCP session pre-fetches the core model set, so the first run does
  not pay the downloads inside its own preflight.
- **release**: `install-linux.sh --bin-dir` drops the newest published
  release beside the notebook, FUSE or no FUSE, and pre-fetches the core
  model set a one-click AUTO EDIT spends. Minutes, not tens of them, and
  every later session skips straight past it.

What survives a *Save Version* is `/kaggle/working` and nothing else, so
the launcher, the models and the build warmth live there, and the session
env file says so at the top of every later session.
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
import time
from typing import Any

from .paths import Layout, layout

REPO_URL = "https://github.com/coreselfmastery/FUNCUT.git"

# The CI-proven apt set for a source build (build-app.yml's own line, plus
# the engine lane's runtime libraries). A release install needs none of it.
SOURCE_APT = (
    "libfontconfig1-dev libfreetype6-dev libxkbcommon-dev libgl1-mesa-dev "
    "libgtk-3-dev libasound2-dev libclang-dev cmake libxkbcommon-x11-0 "
    "pkg-config build-essential curl git ca-certificates xz-utils bzip2 "
    "libvulkan1 mesa-vulkan-drivers libva2 libva-drm2"
)

EDGE_ENV_KEYS = (
    "RUSTUP_HOME", "CARGO_HOME", "CARGO_TARGET_DIR", "SCCACHE_DIR",
    "SCCACHE_CACHE_SIZE", "RUSTFLAGS", "CARGO_PROFILE_APP_LTO",
    "CARGO_PROFILE_APP_CODEGEN_UNITS", "GGML_NATIVE", "GGML_BACKEND_DL",
    "GGML_CPU_ALL_VARIANTS", "FFMPEG_DIR", "ORT_LIB_LOCATION",
    "ORT_PREFER_DYNAMIC_LINK", "SHERPA_ONNX_LIB_DIR", "LD_LIBRARY_PATH",
    "CONCAT_GENEVA_BIN",
)


def sh(command: str, cwd: str | None = None, env: dict[str, str] | None = None,
       timeout: int = 3600, capture: bool = True) -> str:
    """One shell command, streamed to the notebook when captured is False."""
    run_env = dict(os.environ)
    if env:
        run_env.update({k: v for k, v in env.items() if v is not None})
    if capture:
        proc = subprocess.run(command, shell=True, cwd=cwd, env=run_env,
                              capture_output=True, text=True, timeout=timeout)
        if proc.returncode != 0:
            raise RuntimeError(f"`{command}` failed ({proc.returncode}):\n"
                               f"{proc.stdout[-800:]}\n{proc.stderr[-800:]}")
        return proc.stdout
    proc = subprocess.run(command, shell=True, cwd=cwd, env=run_env, timeout=timeout)
    if proc.returncode != 0:
        raise RuntimeError(f"`{command}` failed ({proc.returncode})")
    return ""


def banner(title: str) -> None:
    """A house-voice banner line the notebook prints."""
    width = 66
    print("=" * width)
    print(title)
    print("=" * width)


def ensure_repo(lay: Layout | None = None, ref: str = "main") -> Layout:
    """The clone: present and on `ref`, or cloned; on Kaggle it stays in working.

    A clone that exists is synced, not trusted: a saved session can hand
    back any ref's tree, and an install that reads the wrong one builds
    the wrong engine. The fetch is cheap; the confusion is not.
    """
    lay = lay or layout()
    repo = os.path.join(lay.repo, ".git")
    if not os.path.isdir(repo):
        banner(f"cloning FUNCUT ({ref}) into {lay.repo}")
        sh(f"git clone --depth 1 --branch {ref} {REPO_URL} {lay.repo!r}", timeout=1800)
    else:
        sh(f"git -C {lay.repo!r} fetch -q --depth 1 origin {ref} && "
           f"git -C {lay.repo!r} checkout -q -f FETCH_HEAD", timeout=1800)
    return lay


def geneva_chromium_bin(lay: Layout | None = None) -> str | None:
    """The chromium motion engine's wrapper, when the repo carries it staged."""
    lay = lay or layout()
    wrapper = os.path.join(lay.repo, "chromium-engine", "geneva-chromium")
    return wrapper if os.path.exists(wrapper) else None


def install_chromium_engine(lay: Layout | None = None,
                            verbose: bool = False) -> str | None:
    """Stage the chromium motion engine — the .19 motion story, on the machine.

    `geneva-chromium` speaks the same CLI protocol the stock sidecar speaks,
    so the editor needs no code change: `CONCAT_GENEVA_BIN` pointed at the
    wrapper upgrades every motion bake, frame, preview and reel to headless
    Chromium — the full web platform, deterministic JS animation — and its
    encode picks NVENC on both T4s where the driver answers. The engine is
    pure-stdlib Python; `install.sh` fetches chrome-headless-shell and the
    pinned OFL fonts into the repo (which `/kaggle/working` keeps, so a
    saved session never pays twice).

    Best-effort by design: when the fetch refuses, the returned None
    leaves the env unwired rather than lying about it - a run without
    the engine bakes every non-markup comp on the native engine and
    names the install instructions in the markup refusal.
    """
    lay = lay or layout()
    engine_dir = os.path.join(lay.repo, "chromium-engine")
    if not os.path.isdir(engine_dir):
        return None
    wrapper = os.path.join(engine_dir, "geneva-chromium")
    if not os.path.exists(wrapper):
        return None
    marker = os.path.join(engine_dir, ".engine-staged")
    if os.path.exists(marker):
        return wrapper
    try:
        sh("sh ./install.sh", cwd=engine_dir, timeout=2400, capture=not verbose)
    except RuntimeError as error:
        if verbose:
            print(f"the chromium engine did not stage ({error}); motion keeps the stock sidecar")
        return None
    open(marker, "w", encoding="utf-8").write("staged\n")
    return wrapper


def apply_session_env(lay: Layout | None = None) -> dict[str, str]:
    """Write and apply the env every later session re-applies.

    `PATH` and `XDG_DATA_HOME` start empty on a new session even though the
    binary and the models are still in `/kaggle/working`; this is the export
    block SANDBOX.md says to run, made automatic.
    """
    lay = lay or layout()
    values = {
        "PATH": lay.bin_dir + ":/opt/conda/bin:/usr/local/bin:/usr/bin:/bin",
        "XDG_DATA_HOME": lay.xdg_data,
        "CONCAT_MCP_ROOTS": lay.edits,
        "CONCAT_MCP_ALLOW": "all",
        "HF_HOME": lay.hf_home,
    }
    # The chromium motion engine, wired when it is staged: the env every
    # session re-applies, so a saved session keeps the .19 motion path
    # without re-running the bootstrap.
    engine = geneva_chromium_bin(lay)
    if engine:
        values["CONCAT_GENEVA_BIN"] = engine
    kept = {k: v for k, v in os.environ.items() if k in EDGE_ENV_KEYS and v}
    kept.update(values)
    with open(lay.session_env, "w", encoding="utf-8") as handle:
        for key, value in sorted(kept.items()):
            handle.write(f"export {key}={value!r}\n".replace("'", '"'))
    os.environ.update(values)
    return values


def restore_session_env(lay: Layout | None = None) -> bool:
    """Re-apply a saved session env; returns True when one was found."""
    lay = lay or layout()
    if not os.path.exists(lay.session_env):
        return False
    with open(lay.session_env, encoding="utf-8") as handle:
        for line in handle:
            match = re.match(r'export ([A-Za-z_][A-Za-z0-9_]*)="(.*)"\s*$', line.strip())
            if match:
                os.environ[match.group(1)] = match.group(2)
    return True


def installed_version(lay: Layout | None = None) -> str | None:
    """`concat --version` through the launcher, or None when absent."""
    lay = lay or layout()
    launcher = os.path.join(lay.bin_dir, "concat")
    if not os.path.exists(launcher):
        return None
    env = dict(os.environ)
    env["XDG_DATA_HOME"] = lay.xdg_data
    try:
        out = subprocess.run([launcher, "--version"], capture_output=True, text=True,
                             timeout=120, env=env)
        text = (out.stdout or out.stderr).strip()
        return text.splitlines()[0] if text else None
    except (OSError, subprocess.TimeoutExpired):
        return None


def install_release(lay: Layout | None = None, models: str = "core",
                    verbose: bool = False) -> dict[str, Any]:
    """The default install: the newest published release, kept in working."""
    lay = lay or layout()
    lay.ensure()
    ensure_repo(lay)
    install_chromium_engine(lay, verbose=verbose)
    apply_session_env(lay)
    flags = {"core": "", "all": " --all-models", "none": " --no-models"}[models]
    banner(f"installing the newest published release (+{models} models)")
    sh(f"./install-linux.sh --bin-dir {lay.bin_dir!r}{flags}",
       cwd=lay.repo, timeout=7200, capture=not verbose)
    version = smoke(lay)
    return {"version": version, "mode": "release", "models": models}


def install_source(lay: Layout | None = None, ref: str = "main",
                   verbose: bool = False) -> dict[str, Any]:
    """The edge install: `concat` built from this repository's main.

    The CI's own recipe on the notebook's own disk: pinned toolchain, pinned
    natives, thin LTO against the linker's appetite, sccache warmth under
    working, the target dir on scratch where a session may lose it, and the
    staged binary + libraries + Geneva written where the launcher finds them.
    """
    lay = lay or layout()
    lay.ensure()
    ensure_repo(lay, ref=ref)
    install_chromium_engine(lay, verbose=verbose)
    banner(f"building concat from source ({ref}) — first run is the long one")
    sh(f"git -C {lay.repo!r} fetch --depth 1 origin {ref} && "
       f"git -C {lay.repo!r} checkout -q FETCH_HEAD", timeout=600)

    if not _apt_ok():
        sh(f"apt-get update -qq && apt-get install -y -qq {SOURCE_APT}", timeout=3600)

    rustup = os.path.join(lay.working, ".rustup")
    cargo = os.path.join(lay.working, ".cargo")
    os.makedirs(rustup, exist_ok=True)
    os.makedirs(cargo, exist_ok=True)
    toolchain = _pinned_toolchain(lay)
    if not os.path.exists(os.path.join(cargo, "bin", "cargo")):
        sh(f'curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y '
           f'--default-toolchain {toolchain} --profile minimal', timeout=1800)
    env = {
        "RUSTUP_HOME": rustup,
        "CARGO_HOME": cargo,
        "PATH": f"{cargo}/bin:" + os.environ.get("PATH", ""),
        "CARGO_TARGET_DIR": os.path.join(lay.scratch, "funcut-target"),
        "SCCACHE_DIR": lay.sccache,
        "SCCACHE_CACHE_SIZE": "8G",
        "CARGO_PROFILE_APP_LTO": "thin",
        "CARGO_PROFILE_APP_CODEGEN_UNITS": "16",
        "RUSTFLAGS": "-C link-arg=-Wl,-rpath,$ORIGIN/lib -C link-arg=-Wl,--disable-new-dtags",
        "GGML_NATIVE": "OFF", "GGML_BACKEND_DL": "ON", "GGML_CPU_ALL_VARIANTS": "ON",
    }
    sh("bash scripts/setup-build-env.sh", cwd=lay.repo, env=env, timeout=3600, capture=not verbose)
    env.update(_source_env_file(lay))
    sh("pip install -q sccache 2>/dev/null || true", timeout=600)
    sccache = shutil.which("sccache", path=env["PATH"]) or shutil.which("sccache")
    if sccache:
        env["RUSTC_WRAPPER"] = sccache

    t0 = time.time()
    sh("cd src && cargo build --profile app -p concat", cwd=lay.repo, env=env,
       timeout=7200, capture=not verbose)
    built_minutes = (time.time() - t0) / 60.0

    stage = _stage_binary(lay, env)
    apply_session_env(lay)
    version = smoke(lay)
    return {"version": version, "mode": "source", "ref": ref,
            "built_minutes": round(built_minutes, 1), "stage": stage}


def _stage_binary(lay: Layout, env: dict[str, str]) -> str:
    """Copy the built binary, its libraries and Geneva where the launcher runs."""
    target = env["CARGO_TARGET_DIR"]
    app = os.path.join(target, "app")
    stage = os.path.join(lay.working, "funcut-edge")
    os.makedirs(os.path.join(stage, "lib"), exist_ok=True)
    shutil.copy2(os.path.join(app, "concat"), os.path.join(stage, "concat"))
    for pattern_root in (os.path.join(lay.repo, "src", "ffmpeg-dev", "lib"),
                         os.path.join(lay.repo, "onnxruntime-linux-x64-*"),
                         os.path.join(lay.repo, "sherpa-onnx-*")):
        _copy_libs(pattern_root, stage)
    # whisper's own shared objects live in the build script's out dir.
    for out_dir in _glob_dirs(os.path.join(target, "app", "build", "whisper-rs-sys-*", "out")):
        _copy_libs(out_dir, stage)
    # The chromium motion engine, beside the executable where discovery
    # looks first: the engine's own tree (the closed-source geneva binary
    # is retired, and its rows are gone from deps.lock).
    engine_tree = os.path.join(lay.repo, "chromium-engine")
    if os.path.isdir(engine_tree) and not os.path.exists(
        os.path.join(engine_tree, "chromium_motion.py")
    ):
        pass  # nothing to stage: the checkout carries no engine
    elif os.path.isdir(engine_tree):
        try:
            dest = os.path.join(stage, "chromium-engine")
            if os.path.isdir(dest):
                shutil.rmtree(dest)
            shutil.copytree(engine_tree, dest,
                            ignore=shutil.ignore_patterns("kaggle", "fonts",
                                                          "chrome-headless-shell-*"))
            os.chmod(os.path.join(dest, "geneva-chromium"), 0o755)
        except (OSError, RuntimeError):
            pass  # best-effort: the engine's install.sh also runs at first use
    launcher = os.path.join(lay.bin_dir, "concat")
    with open(launcher, "w", encoding="utf-8") as handle:
        handle.write(
            "#!/bin/sh\n"
            "# FUNCUT edge launcher: the source build, its libraries beside it.\n"
            f'STAGE="{stage}"\n'
            'export LD_LIBRARY_PATH="$STAGE/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"\n'
            'exec "$STAGE/concat" "$@"\n'
        )
    os.chmod(launcher, 0o755)
    return stage


def _glob_dirs(pattern: str) -> list[str]:
    import glob
    return [p for p in glob.glob(pattern) if os.path.isdir(p)]


def _copy_libs(root: str, stage: str) -> None:
    lib = os.path.join(stage, "lib")
    if not os.path.isdir(root):
        return
    for name in os.listdir(root):
        if ".so" in name:
            shutil.copy2(os.path.join(root, name), os.path.join(lib, name))


def _source_env_file(lay: Layout) -> dict[str, str]:
    """Source scripts/funcut-env.sh without inheriting a shell."""
    env: dict[str, str] = {}
    path = os.path.join(lay.repo, "scripts", "funcut-env.sh")
    if not os.path.exists(path):
        return env
    out = sh(f"bash -c 'source {path!r} && env'", cwd=lay.repo, timeout=120)
    for line in out.splitlines():
        if "=" in line:
            key, _, value = line.partition("=")
            if key in ("FFMPEG_DIR", "ORT_LIB_LOCATION", "ORT_PREFER_DYNAMIC_LINK",
                       "SHERPA_ONNX_LIB_DIR", "LD_LIBRARY_PATH"):
                env[key] = value
    return env


def _pinned_toolchain(lay: Layout) -> str:
    path = os.path.join(lay.repo, "src", "rust-toolchain.toml")
    try:
        with open(path, encoding="utf-8") as handle:
            for line in handle:
                match = re.search(r'channel\s*=\s*"([^"]+)"', line)
                if match:
                    return match.group(1)
    except OSError:
        pass
    return "1.93.1"


def _apt_ok() -> bool:
    """Are the source-build libraries already present?"""
    probes = ("libfontconfig.so", "libasound.so.2", "libclang.so")
    try:
        listing = sh("ldconfig -p 2>/dev/null || true", timeout=60)
    except RuntimeError:
        return False
    return all(any(probe in line for line in listing.splitlines()) for probe in probes[:2])


def smoke(lay: Layout | None = None) -> str | None:
    """`concat --version` then `concat --smoke`: the proof the install loads."""
    lay = lay or layout()
    launcher = os.path.join(lay.bin_dir, "concat")
    if not os.path.exists(launcher):
        return None
    env = dict(os.environ)
    env.update({"XDG_DATA_HOME": lay.xdg_data, "CONCAT_MCP_ROOTS": lay.edits})
    version = installed_version(lay)
    if version is None:
        return None
    proc = subprocess.run([launcher, "--smoke"], capture_output=True, text=True,
                          timeout=600, env=env)
    text = (proc.stdout or proc.stderr).strip()
    if proc.returncode != 0:
        raise RuntimeError(f"concat --smoke refused:\n{text[-1200:]}")
    print(text.splitlines()[-1] if text else version)
    return version


def setup(mode: str = "source", models: str = "core", ref: str = "main",
          verbose: bool = False, refresh: bool = False) -> dict[str, Any]:
    """The one call the notebook's first cell makes.

    The default is the **edge** install: `concat` built from this
    repository's `main`, because the work that is not in a release yet is
    the work the notebook exists to spend (a saved session with the edge
    install already staged skips straight past the build). "release"
    takes the newest published build instead, for a cold start in
    minutes. `refresh=True` rebuilds the edge even when a saved session
    already staged one — new commits on `main` are a choice, not a tax
    on every session.

    A later session with the install already in `/kaggle/working` skips the
    work and only re-applies the env; the honest answer is printed either way.
    """
    lay = layout()
    if restore_session_env(lay):
        print("session env restored from a saved session")
    existing = installed_version(lay)
    if existing and mode == "source" and not refresh:
        banner(f"concat already installed — {existing} (the edge from a saved session)")
        smoke(lay)
        return {"version": existing, "mode": "source", "reused": True}
    if existing and mode == "release":
        banner(f"concat already installed — {existing}")
        smoke(lay)
        return {"version": existing, "mode": "release", "reused": True}
    if mode == "source":
        info = install_source(lay, ref=ref, verbose=verbose)
        if models != "none":
            _prefetch_models(lay, verbose=verbose)
    else:
        info = install_release(lay, models=models, verbose=verbose)
    engine = geneva_chromium_bin(lay)
    info["motion_engine"] = engine or "native engine only (chromium engine not staged)"
    banner(f"concat is ready — {info.get('version')}"
           + (f" · motion: chromium engine" if engine else ""))
    return info


def _prefetch_models(lay: Layout, verbose: bool = False) -> list[str]:
    """The core model set over the wire, after a source build stages the binary.

    A release install pre-fetches through the installer; a source build
    has no installer, so the register's own preflight would pay the
    downloads inside the first run. One MCP session spends them here
    instead: whisper base, the picture shelf, the sound readers, every
    voice the TTS shelf wants — the same set the installer's core mode
    fetches.
    """
    from .driver import FuncutSession  # late: the driver imports nothing heavy

    try:
        session = FuncutSession(lay=lay)
        session.start()
    except (OSError, RuntimeError) as error:
        if verbose:
            print(f"model pre-fetch skipped — the server would not start: {error}")
        return []
    try:
        spent = session.ensure_tts_models()
        session.models_download("whisper", "base")
        session.models_download("picture", "picture-models")
        models = session.models_list()
        for row in models.get("sound", []):
            if isinstance(row, dict) and row.get("missingBytes"):
                session.models_download("sound", row["id"])
        if verbose:
            print(f"models on disk: the core set ({len(spent)} voice row(s) fetched)")
        return spent
    finally:
        session.close()


if __name__ == "__main__":
    # `python -m funcut_kaggle.bootstrap` runs the edge install directly.
    setup(mode=os.environ.get("FUNCUT_KAGGLE_MODE", "source"),
          models=os.environ.get("FUNCUT_KAGGLE_MODELS", "core"))
