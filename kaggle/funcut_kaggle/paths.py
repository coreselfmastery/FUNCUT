#!/usr/bin/env python3
"""Where things live on a Kaggle machine, and what survives.

Kaggle gives a notebook two disks with different promises: `/kaggle/working`
(~20 GB) is the only tree a *Save Version* keeps, and the scratch under
`/tmp` and `/kaggle/tmp` (~73 GB) is big, fast and thrown away when the
session ends. A path chosen wrong is a model re-downloaded every session or
a working dir that overflows mid-render, so the choice is made once, here.

The layout, in house terms:

    /kaggle/working/
        FUNCUT/                     the clone (repo + this package)
        bin/                        the concat launcher the installer writes
        .local/share/               XDG_DATA_HOME: models, shelves, VLM
        .rustup/ .cargo/ .sccache/  the edge build's kept warmth
        funcut-session.env          the exports every later session re-applies
        edits/                      CONCAT_MCP_ROOTS: the only tree it writes
        media/                      image-forge output kept for the project
    /kaggle/tmp/                    scratch: cargo target, HF cache for the
                                    big weights, everything the session may lose
"""

from __future__ import annotations

import os
from dataclasses import dataclass, field


def _first_dir(*candidates: str) -> str:
    for path in candidates:
        if path and os.path.isdir(path):
            return path
    return candidates[-1]


def _on_kaggle() -> bool:
    return os.path.isdir("/kaggle/working") or os.path.isdir("/kaggle/input")


@dataclass(frozen=True)
class Layout:
    """Every path the package spends, in one honest object."""

    working: str = "/kaggle/working" if _on_kaggle() else os.path.join(os.path.expanduser("~"), ".funcut-kaggle")
    scratch: str = field(default_factory=lambda: _first_dir("/kaggle/tmp", "/tmp"))

    # The clone.
    repo: str = ""

    # The launcher dir (the installer's --bin-dir).
    bin_dir: str = ""

    # XDG_DATA_HOME — where the app keeps models and shelves.
    xdg_data: str = ""

    # The writable roots the MCP server is confined to.
    edits: str = ""

    # Image-forge output that should survive the session.
    media: str = ""

    # The session env file bootstrap re-applies on every later session.
    session_env: str = ""

    # HF cache for the big weights: scratch, because 20 GB working cannot
    # hold the Z-Image weights beside the models and the renders.
    hf_home: str = ""

    # The edge build's warmth: sccache objects that survive a session.
    sccache: str = ""

    def __post_init__(self) -> None:
        if not self.repo:
            object.__setattr__(self, "repo", os.path.join(self.working, "FUNCUT"))
        if not self.bin_dir:
            object.__setattr__(self, "bin_dir", os.path.join(self.working, "bin"))
        if not self.xdg_data:
            object.__setattr__(self, "xdg_data", os.path.join(self.working, ".local", "share"))
        if not self.edits:
            object.__setattr__(self, "edits", os.path.join(self.working, "edits"))
        if not self.media:
            object.__setattr__(self, "media", os.path.join(self.working, "media"))
        if not self.session_env:
            object.__setattr__(self, "session_env", os.path.join(self.working, "funcut-session.env"))
        if not self.hf_home:
            object.__setattr__(self, "hf_home", os.path.join(self.scratch, "huggingface"))
        if not self.sccache:
            object.__setattr__(self, "sccache", os.path.join(self.working, ".sccache"))

    def ensure(self) -> "Layout":
        """Make the trees that must exist before anything is installed."""
        for path in (self.working, self.bin_dir, self.xdg_data, self.edits, self.media, self.scratch):
            os.makedirs(path, exist_ok=True)
        return self

    def mcp_env(self, extra: dict[str, str] | None = None) -> dict[str, str]:
        """The env the MCP server is started with (see mcp.py for the filter).

        The server gets the paths that redirect its models and confine its
        writes, and nothing it did not ask for.
        """
        env = {
            "PATH": self.bin_dir + ":" + os.environ.get("PATH", "/usr/local/bin:/usr/bin:/bin"),
            "LANG": "C.UTF-8",
            "HOME": os.environ.get("HOME", "/root") or "/root",
            "XDG_DATA_HOME": self.xdg_data,
            "CONCAT_MCP_ALLOW": os.environ.get("CONCAT_MCP_ALLOW", "all"),
            "CONCAT_MCP_ROOTS": self.edits,
            "HF_HOME": self.hf_home,
        }
        # CONCAT_CHROMIUM_BIN points the server's motion stage at the chromium
        # engine's wrapper — the env concat-motion's own discovery reads
        # (chromium.rs: ENV_BIN). Without it in the allow-list the server would
        # never see the engine the bootstrap staged, and every motion bake
        # would fall back to the stock sidecar.
        #
        # The provider keys ride beside it: a Kaggle secret named the same
        # way the GUI's Forge page spells it (GEMINI_API_KEY, GROQ_API_KEY,
        # ZAI_API_KEY, OPENROUTER_API_KEY) arms the hosted vision critic's
        # strong tier on the notebook exactly as it does on the PC, and the
        # FUNCUT_LLM_* triple arms the judgment layer the Plan stage reads.
        # Without them in the allow-list a secret typed into Kaggle never
        # reached the server — the exact half-connection the AI-path audit
        # found and this list closes.
        for name in ("TZ", "PEXELS_API_KEY", "PIXABAY_API_KEY", "FUNCUT_VLM_ENDPOINT",
                     "FUNCUT_VLM_API_KEY", "FUNCUT_VLM_MODEL", "FUNCUT_EMOTION_API_KEY",
                     "HF_TOKEN", "OPENVID_INDEX_PATH", "CONCAT_HARDWARE_DECODE",
                     "CONCAT_HARDWARE_ENCODE", "FUNCUT_KEEP_ENV", "CONCAT_CHROMIUM_BIN",
                     # hosted-critic providers (the GUI's own spelling)
                     "GEMINI_API_KEY", "GROQ_API_KEY", "ZAI_API_KEY",
                     "OPENROUTER_API_KEY", "MISTRAL_API_KEY", "CEREBRAS_API_KEY",
                     "SAMBANOVA_API_KEY", "NVIDIA_API_KEY",
                     # the judgment layer's own triple
                     "FUNCUT_LLM_BASE_URL", "FUNCUT_LLM_API_KEY", "FUNCUT_LLM_MODEL",
                     "OPENAI_BASE_URL", "OPENAI_API_KEY", "OPENAI_MODEL"):
            value = os.environ.get(name)
            if value:
                env[name] = value
        if extra:
            env.update({k: v for k, v in extra.items() if v})
        return env


def layout() -> Layout:
    """The one layout the package runs on."""
    return Layout().ensure()


def disk_report() -> str:
    """A one-glance disk truth for the System tab, in human units."""
    import shutil

    lines = []
    for label, path in (("working (kept)", _first_dir("/kaggle/working", os.path.expanduser("~/.funcut-kaggle"))),
                        ("scratch (lost at session end)", _first_dir("/kaggle/tmp", "/tmp"))):
        try:
            total, used, free = shutil.disk_usage(path)
            lines.append(f"{label}: {free / 1e9:.1f} GB free of {total / 1e9:.1f} GB — {path}")
        except OSError as error:
            lines.append(f"{label}: unreadable ({error})")
    return "\n".join(lines)
