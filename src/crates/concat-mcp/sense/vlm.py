"""concat-vlm: the FUNCUT editor's vision critic, local or hosted.

The editor ships *no* model weights. `setup()` downloads a sub-1B vision model
plus a llama.cpp server binary into the app data dir on first use, then starts
an OpenAI-compatible endpoint on localhost. Nothing is installed system-wide,
no Python packages, no pip, no admin rights. If any step fails the caller gets
a structured error and the editor falls back to the deterministic pixel-based
craft scorer in sense.py.

Verified, public, pinned artifacts (checked 2026-10-27):

  ggml-org/SmolVLM2-500M-Video-Instruct-GGUF
    SmolVLM2-500M-Video-Instruct-Q8_0.gguf          436.8 MB
    mmproj-SmolVLM2-500M-Video-Instruct-Q8_0.gguf   108.8 MB
    -> 0.5B parameters, ~546 MB on disk, CPU-only, 4 GB RAM is enough,
       and it natively understands sequences of video frames.

  ggml-org/llama.cpp release b11930 prebuilt llama-server binaries.

Three ways to reach a stronger critic, in the order `detect()` tries them:

1. `FUNCUT_VLM_ENDPOINT` (+ optional `FUNCUT_VLM_API_KEY`,
   `FUNCUT_VLM_MODEL`) pointing at any OpenAI-compatible server - Ollama,
   LM Studio, llama.cpp, or a hosted API.
2. The saved provider config (`vlm.json` in the data dir), written by
   `configure()` / the `local_vlm {action:"configure"}` MCP tool. The
   bundled PROVIDERS table below carries the free-tier hosted vision APIs,
   their base URLs, default model ids and where their keys usually live.
3. A local server already running on :8099 / :8080 / :1234, or Ollama on
   :11434.

Privacy: the local paths never send a byte off the machine. A hosted
provider sends the contact-sheet frames to that provider's API - `configure()`
says so in every reply, and docs/VLM.md says so in bold.
"""

from __future__ import annotations

import ipaddress
import json
import os
import platform
import re
import stat
import signal
import subprocess
import sys
import tarfile
import time
import urllib.error
import urllib.parse
import urllib.request
import zipfile
from pathlib import Path

LLAMA_RELEASE = "b11930"
LLAMA_REPO = "ggml-org/llama.cpp"
DEFAULT_PORT = 8099

# The largest artifact this module will ever fetch. The pinned models and
# server are hundreds of MB; a mirror that lies about Content-Length - or
# an endless stream - must not be able to fill the disk.
MAX_DOWNLOAD_BYTES = 2 * 1024 * 1024 * 1024  # 2 GiB

# hf-mirror.com serves whatever Hugging Face does, under the same path -
# the last-resort source the engine's own fetch chain ends with (mirror
# -> HF -> upstream -> hf-mirror.com), for networks huggingface.co is
# unreachable on. No other host is mirrored there.
HF_MIRROR_HOST = "https://hf-mirror.com"

# SHA-256 of every artifact setup() fetches, pinned so that "verified,
# public, pinned artifacts" in the module docstring is enforced by code
# and not by trust in a CDN: the llama.cpp b11930 release assets (as the
# GitHub release API reports them) and the GGUF model files (as
# HuggingFace's own LFS object ids). A download that does not match its
# pin is deleted and the setup fails - a substituted binary must never
# reach chmod +x, let alone run.
LLAMA_SHA256 = {
    "llama-b11930-bin-ubuntu-x64.tar.gz":
        "36a884c75ea47242f532484d09aaa9ecc8bccd3079f901f9c4a340f38303c4a5",
    "llama-b11930-bin-ubuntu-arm64.tar.gz":
        "8207aeb8e977f9eacf12cb20a65c8dc4100fbde628cf437be128a524b97748da",
    "llama-b11930-bin-macos-arm64.tar.gz":
        "66e0aade3643f10f76fa1ac67bbce59d2e44dcc7138a6bf6d2110d2746601567",
    "llama-b11930-bin-macos-x64.tar.gz":
        "e5625c0370d2a12de415ec717a524c8d2104c81ca6b0ea78965b668c3a7f9b10",
    "llama-b11930-bin-win-cpu-arm64.zip":
        "7299ad2cc9bc68b1601a4d05799f709abc358f004a42b446658e84f0590552c5",
    "llama-b11930-bin-win-cpu-x64.zip":
        "43273de703aaafc0eae7639c1cf71b0b5e8932283190f7aa93f684bafcd1d739",
}
MODEL_SHA256 = {
    "SmolVLM2-500M-Video-Instruct-Q8_0.gguf":
        "6f67b8036b2469fcd71728702720c6b51aebd759b78137a8120733b4d66438bc",
    "mmproj-SmolVLM2-500M-Video-Instruct-Q8_0.gguf":
        "921dc7e259f308e5b027111fa185efcbf33db13f6e35749ddf7f5cdb60ef520b",
    "SmolVLM-500M-Instruct-Q8_0.gguf":
        "9d4612de6a42214499e301494a3ecc2be0abdd9de44e663bda63f1152fad1bf4",
    "mmproj-SmolVLM-500M-Instruct-Q8_0.gguf":
        "d1eb8b6b23979205fdf63703ed10f788131a3f812c7b1f72e0119d5d81295150",
    "ggml-model-Q2_K.gguf":
        "d6c3584306a32ec56b6ca6cce21c05fd01db629ee4360fce665baaece15d2792",
    "mmproj-model-f16.gguf":
        "79611c59b5ad5b0547256602e3fb546a3041bcf6db5058091b6bcaa31f3a1c95",
}

PROFILES = {
    # Every-PC default. 0.5B params, ~546 MB. No GPU, no AVX-512 requirement.
    "mini": {
        "repo": "ggml-org/SmolVLM2-500M-Video-Instruct-GGUF",
        "model": "SmolVLM2-500M-Video-Instruct-Q8_0.gguf",
        "mmproj": "mmproj-SmolVLM2-500M-Video-Instruct-Q8_0.gguf",
        "model_mb": 437,
        "mmproj_mb": 109,
        "params": "0.5B",
    },
    # Slightly better single-image reasoning, same weight class.
    "image": {
        "repo": "ggml-org/SmolVLM-500M-Instruct-GGUF",
        "model": "SmolVLM-500M-Instruct-Q8_0.gguf",
        "mmproj": "mmproj-SmolVLM-500M-Instruct-Q8_0.gguf",
        "model_mb": 437,
        "mmproj_mb": 109,
        "params": "0.5B",
    },
    # "MiniCPM" class. Heavier but stronger on dense text / charts.
    "minicpm": {
        "repo": "openbmb/MiniCPM-V-2-gguf",
        "model": "ggml-model-Q2_K.gguf",
        "mmproj": "mmproj-model-f16.gguf",
        "model_mb": 1298,
        "mmproj_mb": 867,
        "params": "2.8B",
    },
}

# Free-tier hosted vision providers (facts checked 2026-10-28; every one
# speaks the OpenAI chat-completions dialect `ask()` already uses, so a
# provider is just a base URL, a default vision model, the env var its key
# usually lives in, and an honest line about what the free tier gives).
# Model ids drift - the `providers` action lists what an endpoint actually
# serves, and FUNCUT_VLM_MODEL or the config file overrides the default.
PROVIDERS = {
    "groq": {
        "base": "https://api.groq.com/openai/v1",
        "model": "meta-llama/llama-4-scout-17b-16e-instruct",
        "fallback_models": [
            "meta-llama/llama-4-maverick-17b-128e-instruct",
        ],
        "key_env": "GROQ_API_KEY",
        "free": "free tier, no card needed; LPU-fast; roughly 30 requests/minute, limits are org-wide (console.groq.com shows the live numbers)",
        "keys": "https://console.groq.com/keys",
    },
    "gemini": {
        "base": "https://generativelanguage.googleapis.com/v1beta/openai",
        "model": "gemini-2.5-flash",
        "fallback_models": [
            "gemini-2.5-flash-lite",
            "gemini-2.0-flash",
            "gemini-3.5-flash",
            "gemini-3.5-flash-lite",
        ],
        "key_env": "GEMINI_API_KEY",
        "free": "free tier covers the Flash models (the Pro models left the free tier in April 2026); aistudio.google.com shows the live quotas",
        "keys": "https://aistudio.google.com/apikey",
    },
    "zai": {
        "base": "https://api.z.ai/api/paas/v4",
        "model": "glm-4v-flash",
        "fallback_models": [
            "glm-4.5v",
        ],
        "key_env": "ZAI_API_KEY",
        "free": "the GLM vision flash models are served free; check z.ai/model-api for the current model id and quota before trusting the default",
        "keys": "https://z.ai/model-api",
    },
    "openrouter": {
        "base": "https://openrouter.ai/api/v1",
        "model": "qwen/qwen2.5-vl-72b-instruct:free",
        "fallback_models": [
            "google/gemini-2.0-flash-exp:free",
        ],
        "key_env": "OPENROUTER_API_KEY",
        "free": "models suffixed :free cost nothing and rotate often; pick a vision one at openrouter.ai/models before trusting the default id",
        "keys": "https://openrouter.ai/keys",
    },
}

CONFIG_NAME = "vlm.json"


def config_path() -> Path:
    return data_dir() / CONFIG_NAME


def load_config() -> dict:
    try:
        d = json.loads(config_path().read_text(encoding="utf-8"))
        if isinstance(d, dict):
            # A file written before the private write, tightened at read.
            _harden(config_path())
        return d if isinstance(d, dict) else {}
    except Exception:
        return {}


def _harden(path: Path):
    """Tighten a key-holding file and its directory where the platform
    allows: 0600 on the file, 0700 on the directory. Best-effort and
    quiet - a platform that will not say (Windows) keeps what it has."""
    if os.name == "nt":
        return
    try:
        if path.is_file():
            os.chmod(path, 0o600)
        if path.parent.is_dir():
            os.chmod(path.parent, 0o700)
    except OSError:
        pass


def save_config(entry: dict) -> dict:
    """Write the config the way a file holding an API key is written:
    created 0600 - the temp it lands through and the file it becomes -
    and the directory it lives in 0700, so the key is the user's alone.
    A plain write lands 0644, world-readable on a shared machine."""
    path = config_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(".json.part")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        f.write(json.dumps(entry, indent=2))
    os.replace(tmp, path)
    _harden(path)
    return entry


def clear_config() -> bool:
    """Remove the saved provider config. True when one existed."""
    existed = config_path().exists()
    config_path().unlink(missing_ok=True)
    return existed


# The tokens the hosted critics have spent in this process, as the
# providers' own replies reported them: every `ask` counts the usage the
# endpoint returned, so a run can report what its quality loop cost
# without a second accounting system. Local endpoints report nothing and
# stay uncounted; the counter is per-process and never reset.
_USAGE = {
    "calls": 0,
    "prompt_tokens": 0,
    "completion_tokens": 0,
    "total_tokens": 0,
    "by_model": {},
}


def usage():
    """A copy of the token ledger, shaped for a tool reply."""
    return {
        "calls": _USAGE["calls"],
        "promptTokens": _USAGE["prompt_tokens"],
        "completionTokens": _USAGE["completion_tokens"],
        "totalTokens": _USAGE["total_tokens"],
        "byModel": {k: dict(v) for k, v in _USAGE["by_model"].items()},
    }


def _count_usage(reply, model):
    """Count one endpoint reply's own usage, when it reported one."""
    u = (reply or {}).get("usage") or {}
    if not isinstance(u, dict):
        return
    if not any(u.get(k) for k in ("prompt_tokens", "completion_tokens", "total_tokens")):
        return
    _USAGE["calls"] += 1
    _USAGE["prompt_tokens"] += int(u.get("prompt_tokens") or 0)
    _USAGE["completion_tokens"] += int(u.get("completion_tokens") or 0)
    _USAGE["total_tokens"] += int(u.get("total_tokens") or 0)
    row = _USAGE["by_model"].setdefault(model or "local-model", {"calls": 0, "totalTokens": 0})
    row["calls"] += 1
    row["totalTokens"] += int(u.get("total_tokens") or 0)


def _mask(key):
    if not key:
        return ""
    key = str(key)
    return f"{key[:4]}...{key[-4:]}" if len(key) > 12 else "****"


def _provider_env_key(name):
    p = PROVIDERS.get(name or "")
    return os.environ.get(p["key_env"]) if p else None


def _provider_from_env():
    """The first named provider whose key is exported, as (name, key).

    The editor hands the Forge page's own provider keys to the run, so a
    key typed once in the page reaches the critic without a second
    configuration; this is the resolution that reads those keys. Returns
    None when no provider key is in the environment."""
    for name, provider in PROVIDERS.items():
        key = os.environ.get(provider["key_env"])
        if key:
            return name, key
    return None


def _resolved_key(provider=None, config=None):
    """FUNCUT_VLM_API_KEY beats the saved config, which beats the
    provider's own exported env var (so a machine that already has
    GROQ_API_KEY in the environment just works)."""
    if os.environ.get("FUNCUT_VLM_API_KEY"):
        return os.environ["FUNCUT_VLM_API_KEY"]
    cfg = config if config is not None else load_config()
    if isinstance(cfg, dict) and cfg.get("apiKey"):
        return cfg["apiKey"]
    return _provider_env_key(provider)


def configure(provider=None, endpoint=None, api_key=None, model=None):
    """Save the hosted-critic config. A named provider fills in its base
    URL and default model; `custom` (or no provider) needs an endpoint.
    The key lands in vlm.json inside the app's own data dir and is never
    echoed back in full."""
    if provider and provider not in PROVIDERS and provider != "custom":
        raise RuntimeError(
            f"unknown provider {provider!r}; choose from {list(PROVIDERS)} or 'custom'"
        )
    previous = load_config()
    preset = PROVIDERS.get(provider or "", {})
    base = (endpoint or preset.get("base") or previous.get("endpoint") or "").rstrip("/")
    if not base:
        raise RuntimeError(
            "no endpoint to configure: name a provider or pass an endpoint URL"
        )
    if not _allowed_base(base):
        raise RuntimeError(
            f"the endpoint {base} is not one this build sends frames to; name a provider "
            f"({', '.join(PROVIDERS)}), use a local endpoint, list the host in "
            "FUNCUT_VLM_EXTRA_ENDPOINTS, or set FUNCUT_VLM_ALLOW_ANY_ENDPOINT=1"
        )
    key = api_key or _resolved_key(provider, previous) or ""
    chosen = model or preset.get("model") or previous.get("model") or ""
    entry = {
        "provider": provider or previous.get("provider") or "custom",
        "endpoint": base,
        "apiKey": key,
        "model": chosen,
    }
    save_config(entry)
    return {
        **{k: v for k, v in entry.items() if k != "apiKey"},
        "apiKey": _mask(key),
        "saved": True,
        "privacy": (
            "HOSTED: contact-sheet frames are sent to this provider's API."
            if not _is_local(base)
            else "local endpoint; frames stay on this machine."
        ),
        "note": "craft_critique now scores with the full six-axis model prompt; "
                "re-check the model id with local_vlm {action:'providers'} if scores look odd.",
    }


def data_dir() -> Path:
    override = os.environ.get("FUNCUT_VLM_DIR")
    if override:
        return Path(override).expanduser()
    if sys.platform == "darwin":
        return Path.home() / "Library" / "Application Support" / "app.concat.editor" / "vlm"
    if os.name == "nt":
        return Path(os.environ.get("APPDATA", Path.home())) / "app.concat.editor" / "vlm"
    return Path(
        os.environ.get("XDG_DATA_HOME", str(Path.home() / ".local" / "share"))
    ) / "app.concat.editor" / "vlm"


def _http(url: str, timeout: float = 8.0, key: str = None):
    headers = {"User-Agent": "concat-editor-vlm/1.0"}
    if key:
        headers["Authorization"] = f"Bearer {key}"
    req = urllib.request.Request(url, headers=headers)
    return urllib.request.urlopen(req, timeout=timeout)


def _json(url: str, timeout: float = 8.0, key: str = None):
    with _http(url, timeout, key) as resp:
        return json.loads(resp.read().decode("utf-8", "replace"))


def _probe_openai(base: str, key: str = None):
    for path in ("/v1/models", "/models"):
        try:
            d = _json(base.rstrip("/") + path, 2.5, key)
            models = [m.get("id", "") for m in d.get("data", [])]
            return {"type": "openai", "base": base.rstrip("/"), "models": models}
        except Exception:
            continue
    return None


def _is_local(base: str):
    """A loopback endpoint never leaves the machine; everything else is
    hosted and owes the user a privacy note."""
    try:
        host = (urllib.parse.urlparse(base).hostname or "").lower()
    except Exception:
        return False
    if not host:
        return False
    # The whole of 127.0.0.0/8 - not just .0.0.1 - and every IPv6 form
    # of loopback are loopback; a host that parses as an address is
    # settled by the address, not by a name list that only knew four of
    # them. `0.0.0.0` binds every interface and sends nothing out either.
    try:
        return ipaddress.ip_address(host).is_loopback or host == "0.0.0.0"
    except ValueError:
        pass
    return (
        host in ("localhost", "localhost.")
        or host.endswith(".local")
        or host.endswith(".localhost")
    )


def _provider_hosts():
    """The hosts the named providers answer on, so an allow-list check
    never has to say the table's contents a second time."""
    hosts = set()
    for provider in PROVIDERS.values():
        try:
            hosts.add((urllib.parse.urlparse(provider["base"]).hostname or "").lower())
        except Exception:
            continue
    return hosts


def _extra_hosts():
    """Hosts the operator listed in FUNCUT_VLM_EXTRA_ENDPOINTS - the
    door a LAN llama server or a provider the table does not name comes
    through. An entry may be a bare host or a full URL; both spell the
    hostname it means."""
    hosts = set()
    for entry in os.environ.get("FUNCUT_VLM_EXTRA_ENDPOINTS", "").split(","):
        entry = entry.strip().lower()
        if not entry:
            continue
        if "://" in entry:
            try:
                entry = urllib.parse.urlparse(entry).hostname or ""
            except Exception:
                entry = ""
        if entry:
            hosts.add(entry)
    return hosts


def _allowed_base(base: str) -> bool:
    """Whether this build will send frames - and the API key - to `base`.

    The three doors a hosted critic leaves by (configure, detect, ask)
    all ask this one question: a named provider's own host, anything
    loopback, or a host the operator listed passes; anything else is a
    stranger, and an agent must not be able to point the critic's frames
    - and the key beside them - at a host of its choosing. The operator's
    own FUNCUT_VLM_ENDPOINT passes by identity, and
    FUNCUT_VLM_ALLOW_ANY_ENDPOINT=1 opens every door for a machine that
    wants it that way; both are environment, which an agent cannot write."""
    if os.environ.get("FUNCUT_VLM_ALLOW_ANY_ENDPOINT") == "1":
        return True
    if _is_local(base):
        return True
    try:
        host = (urllib.parse.urlparse(base).hostname or "").lower()
    except Exception:
        return False
    if not host:
        return False
    if host in _provider_hosts() or host in _extra_hosts():
        return True
    env = os.environ.get("FUNCUT_VLM_ENDPOINT", "")
    try:
        env_host = (urllib.parse.urlparse(env).hostname or "").lower()
    except Exception:
        env_host = ""
    return bool(env_host) and host == env_host


def detect(timeout: float = 3.0):
    """Resolve a vision endpoint. Order: FUNCUT_VLM_ENDPOINT, the saved
    hosted-provider config, a named provider key in the environment (the
    Forge page hands its provider keys to the run), an already-running
    local server, Ollama.

    A keyless entry must answer its probe (the old behaviour: a dead
    endpoint falls through to the local candidates). An entry WITH a key
    is trusted even when the probe fails, so `ask()` can surface the
    provider's own error - a 401 from the provider is information a
    silent fall-back to pixels would hide. Hosted entries carry
    `hosted: True`, which sense.py reads as "strong enough for the
    six-axis prompt".
    """
    env = os.environ.get("FUNCUT_VLM_ENDPOINT")
    key = os.environ.get("FUNCUT_VLM_API_KEY")
    model = os.environ.get("FUNCUT_VLM_MODEL") or None
    if env:
        base = env.rstrip("/")
        got = _probe_openai(base, key)
        if got or key:
            models = (got or {}).get("models") or []
            entry = {
                "type": "openai",
                "base": base,
                "hosted": not _is_local(base),
                "verified": bool(got),
                "models": models,
                "model": model or (models[0] if models else "local-model"),
            }
            if key:
                entry["key"] = key
            return entry
        # a dead keyless endpoint keeps the old fall-through behaviour
    cfg = load_config()
    if cfg.get("endpoint") and not _allowed_base(str(cfg["endpoint"])):
        # A saved endpoint the allow-list refuses - written before the
        # guard, or by a hand edit - is no config at all: never probed
        # (the probe itself carries the key) and never asked.
        cfg = {}
    if cfg.get("endpoint"):
        base = str(cfg["endpoint"]).rstrip("/")
        cfg_key = key or cfg.get("apiKey") or _provider_env_key(cfg.get("provider"))
        got = _probe_openai(base, cfg_key)
        if got or cfg_key:
            models = (got or {}).get("models") or []
            entry = {
                "type": "openai",
                "base": base,
                "hosted": not _is_local(base),
                "provider": cfg.get("provider"),
                "verified": bool(got),
                "models": models,
                "model": model or cfg.get("model") or (models[0] if models else "local-model"),
            }
            if cfg_key:
                entry["key"] = cfg_key
            return entry
    # A provider key the editor exported - the Forge page's own provider
    # keys reach the run's environment - is a hosted critic with no second
    # configuration. This sits after a saved vlm.json so an explicit
    # configuration still wins, and before the local candidates so a
    # provider key the user typed is never shadowed by a loopback server.
    # FUNCUT_VLM_DISABLE_HOSTED=1 keeps the frames on the machine.
    if not os.environ.get("FUNCUT_VLM_DISABLE_HOSTED"):
        found = _provider_from_env()
        if found:
            name, pkey = found
            base = PROVIDERS[name]["base"].rstrip("/")
            got = _probe_openai(base, pkey)
            models = (got or {}).get("models") or []
            entry = {
                "type": "openai",
                "base": base,
                "hosted": True,
                "provider": name,
                "verified": bool(got),
                "models": models,
                "model": model or PROVIDERS[name]["model"] or (models[0] if models else "local-model"),
                "key": pkey,
            }
            return entry
    candidates = [
        f"http://127.0.0.1:{DEFAULT_PORT}",
        "http://127.0.0.1:8080",
        "http://127.0.0.1:1234",
    ]
    for base in candidates:
        got = _probe_openai(base)
        if got:
            got["model"] = got["models"][0] if got["models"] else "local-model"
            got["hosted"] = False
            return got
    # Ollama has a different API shape.
    for base in ("http://127.0.0.1:11434",):
        try:
            d = _json(base + "/api/tags", 2.5)
            names = [m.get("name", "") for m in d.get("models", [])]
            vision = [n for n in names if any(k in n for k in ("vl", "vision", "llava", "minicpm", "smol"))]
            if names:
                return {
                    "type": "ollama",
                    "base": base,
                    "models": names,
                    "model": vision[0] if vision else names[0],
                    "hosted": False,
                }
        except Exception:
            pass
    return None


def _asset_name():
    system, machine = platform.system().lower(), platform.machine().lower()
    if system == "linux":
        if machine in ("aarch64", "arm64"):
            return f"llama-{LLAMA_RELEASE}-bin-ubuntu-arm64.tar.gz"
        return f"llama-{LLAMA_RELEASE}-bin-ubuntu-x64.tar.gz"
    if system == "darwin":
        if machine in ("arm64", "aarch64"):
            return f"llama-{LLAMA_RELEASE}-bin-macos-arm64.tar.gz"
        return f"llama-{LLAMA_RELEASE}-bin-macos-x64.tar.gz"
    if system == "windows":
        if machine in ("arm64", "aarch64"):
            return f"llama-{LLAMA_RELEASE}-bin-win-cpu-arm64.zip"
        return f"llama-{LLAMA_RELEASE}-bin-win-cpu-x64.zip"
    return None


def _sha256(path: Path) -> str:
    """Streaming SHA-256 of a file, as lowercase hex."""
    import hashlib
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def _hf_mirror(url: str):
    """`url` served by hf-mirror.com instead, for a Hugging Face URL; None
    for any other host, which that mirror does not carry - the same
    rewrite scripts/models.py and the engine's own fetch make of one."""
    for host in ("https://huggingface.co/", "https://hf.co/"):
        if url.startswith(host):
            return HF_MIRROR_HOST + "/" + url[len(host):]
    return None


def _download(url: str, dest: Path, label: str, progress=None, sha256: str = None):
    """Fetch `url` into `dest`. When `sha256` is pinned, the bytes must
    match it or the file is deleted and the fetch fails: an artifact that
    arrives wrong is never left where a later call would find and use it.
    The stream is also capped, so a mirror that never ends cannot fill
    the disk.

    A Hugging Face URL that fails - unreachable, incomplete, or not the
    pinned bytes - is retried on hf-mirror.com, the one source of the
    engine's chain this module can walk: the same path on the mirror
    host, and the pin faces whatever arrives from it too. When every
    source fails, the error names them all rather than whatever the last
    one said."""
    if dest.exists() and dest.stat().st_size > 1_000_000:
        if sha256 and _sha256(dest) != sha256:
            raise RuntimeError(
                f"{label} at {dest} is not the pinned file (sha256 mismatch) - "
                f"delete it and run setup again"
            )
        return dest
    # data_dir() is a pure path helper, so the very first download on a
    # fresh machine has NO parent directory yet. Every caller used to rely
    # on some earlier download having created it (or failed outright).
    dest.parent.mkdir(parents=True, exist_ok=True)
    tmp = dest.with_suffix(dest.suffix + ".part")
    sources = [url]
    twin = _hf_mirror(url)
    if twin:
        sources.append(twin)
    failures = []
    try:
        for source in sources:
            tmp.unlink(missing_ok=True)
            try:
                with _http(source, 30.0) as resp, open(tmp, "wb") as out:
                    total = int(resp.headers.get("Content-Length") or 0)
                    if total > MAX_DOWNLOAD_BYTES:
                        raise RuntimeError(
                            f"{label} claims {total} bytes; the most this module fetches is "
                            f"{MAX_DOWNLOAD_BYTES}"
                        )
                    done, chunk = 0, 1 << 20
                    last_report = 0.0
                    while True:
                        buf = resp.read(chunk)
                        if not buf:
                            break
                        out.write(buf)
                        done += len(buf)
                        if done > MAX_DOWNLOAD_BYTES:
                            raise RuntimeError(
                                f"{label} passed {MAX_DOWNLOAD_BYTES} bytes without ending"
                            )
                        now = time.time()
                        if progress and (now - last_report > 1.0 or done == total):
                            last_report = now
                            progress(label, done, total)
                if total and tmp.stat().st_size != total:
                    raise RuntimeError(f"incomplete download for {label}: {tmp.stat().st_size}/{total} bytes")
                if sha256:
                    actual = _sha256(tmp)
                    if actual != sha256:
                        raise RuntimeError(
                            f"{label} is not the file it should be: sha256 {actual}, pinned "
                            f"{sha256}. The download was discarded."
                        )
                tmp.replace(dest)
                return dest
            except Exception as error:
                # One source down: its bytes go, and the failure is carried
                # into the message that names every host tried - a source
                # whose digest failed is a reason to try the next one, not
                # to end the setup, exactly as the engine's fetch treats it.
                failures.append(
                    f"{urllib.parse.urlparse(source).hostname or source}: {error}"
                )
        hosts = ", ".join(
            urllib.parse.urlparse(source).hostname or source for source in sources
        )
        raise RuntimeError(
            f"could not download {label} from {hosts}. The last one said: {failures[-1]}"
        )
    finally:
        tmp.unlink(missing_ok=True)


def _safe_members(archive_names):
    """The members an archive may be extracted under a root: no absolute
    paths, no `..`, no drive letters - the zip-slip and tar-traversal
    rules, checked by us rather than left to whichever extraction helper
    a Python version happens to route through."""
    import ntpath
    keep = []
    for name in archive_names:
        pure = name.replace("\\", "/")
        if pure.startswith("/") or ntpath.splitdrive(pure)[0]:
            continue
        parts = [p for p in pure.split("/") if p not in ("", ".")]
        if not parts or ".." in parts:
            continue
        keep.append(name)
    return keep


def _find_server(root: Path):
    for p in root.rglob("*"):
        if p.is_file() and p.name in ("llama-server", "llama-server.exe", "server"):
            return p
    return None


def server_binary(progress=None):
    root = data_dir() / "server"
    existing = _find_server(root)
    if existing:
        return existing
    asset = _asset_name()
    if not asset:
        raise RuntimeError(f"unsupported platform {platform.system()}/{platform.machine()}")
    url = f"https://github.com/{LLAMA_REPO}/releases/download/{LLAMA_RELEASE}/{asset}"
    archive = _download(
        url, data_dir() / asset, "llama.cpp server", progress, LLAMA_SHA256.get(asset)
    )
    root.mkdir(parents=True, exist_ok=True)
    # Extraction takes only members that stay under the root: the archive
    # is digest-pinned now, but a pin checks the bytes it got, and defence
    # in depth costs five lines.
    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as z:
            z.extractall(root, members=_safe_members(z.namelist()))
    else:
        with tarfile.open(archive) as t:
            names = [m.name for m in t.getmembers()]
            allowed = set(_safe_members(names))
            # No links out, no devices: files and directories only. The
            # list is ours, so the Python < 3.12 fallback (no `filter`
            # kwarg) is safe to run against it.
            safe = [m for m in t.getmembers() if m.name in allowed and (m.isreg() or m.isdir())]
            try:
                t.extractall(root, members=safe, filter="data")
            except TypeError:  # Python < 3.11.4 has no `filter`
                t.extractall(root, members=safe)
    found = _find_server(root)
    if not found:
        raise RuntimeError("llama-server binary missing from downloaded archive")
    found.chmod(found.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
    _link_sonames(found.parent)
    archive.unlink(missing_ok=True)
    return found


def _link_sonames(folder):
    """The loader's short names for the shared libraries the release
    archive ships versioned only.

    The llama.cpp release carries `libllama-common.so.0.7.0` beside the
    server, but the binary's own NEEDED entries ask for the short
    `libllama-common.so.0` - and the safe extraction above drops
    whatever links the archive itself carried, on purpose, so the short
    names have to be recreated from the files that remain. Without them
    the server dies at once with "error while loading shared
    libraries", and the health wait reports a ninety-second timeout on
    a server that never started. Every `lib*.so.MAJOR.MINOR.PATCH`
    gains its `lib*.so.MAJOR` short name, inside the folder the app
    owns, pointing at a file that folder already holds.
    """
    if os.name == "nt":
        return
    for name in os.listdir(folder):
        match = re.match(r"^(lib[^/]+)\.so\.(\d+)\.\d+\.\d+$", name)
        if not match or not (folder / name).is_file():
            continue
        short = folder / f"{match.group(1)}.so.{match.group(2)}"
        if not short.exists():
            try:
                short.symlink_to(name)
            except OSError:
                # A filesystem that refuses links (some FAT sticks, some
                # sandboxes) keeps the versioned names only; the server
                # may still find its libraries another way, and the
                # health wait reports the truth if it does not.
                pass


def model_files(profile: str, progress=None):
    p = PROFILES[profile]
    base = f"https://huggingface.co/{p['repo']}/resolve/main"
    target = data_dir() / "models" / profile
    target.mkdir(parents=True, exist_ok=True)
    model = _download(
        f"{base}/{p['model']}", target / p["model"], "vision model", progress,
        MODEL_SHA256.get(p["model"]),
    )
    mmproj = _download(
        f"{base}/{p['mmproj']}", target / p["mmproj"], "vision projector", progress,
        MODEL_SHA256.get(p["mmproj"]),
    )
    return model, mmproj


def _server_env(binary):
    """The loader path llama-server's own shared libraries need.

    The Linux and macOS release archives put `libllama.so`,
    `libllama-common.so.0` and the ggml libraries beside the binary, and
    the binary carries no rpath: started with the caller's environment it
    dies at once with "error while loading shared libraries:
    libllama-common.so.0", which the health wait then reported as a
    ninety-second timeout on a server that never started. The binary's
    own folder goes first so the pinned build's libraries win over any
    the machine has installed.
    """
    if os.name == "nt":
        return None
    folder = str(Path(binary).resolve().parent)
    env = dict(os.environ)
    key = "DYLD_LIBRARY_PATH" if platform.system() == "Darwin" else "LD_LIBRARY_PATH"
    current = env.get(key, "")
    env[key] = folder if not current else folder + os.pathsep + current
    return env


def _server_alive(base: str):
    try:
        with _http(base + "/health", 1.5) as r:
            return r.status == 200
    except Exception:
        return _probe_openai(base) is not None


def start(profile: str = "mini", port: int = DEFAULT_PORT, progress=None):
    existing = detect()
    if existing:
        # The reply carries the masked key only: `detect()` keeps the raw
        # one for this process's own calls, and it has no business landing
        # in an agent's transcript - the invariant `status()` already
        # keeps, which the reuse path used to miss.
        return {
            **{k: v for k, v in existing.items() if k != "key"},
            "apiKey": _mask(existing.get("key")),
            "reused": True,
        }
    binary = server_binary(progress)
    model, mmproj = model_files(profile, progress)
    log_path = data_dir() / "llama-server.log"
    log_path.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        str(binary), "-m", str(model), "--mmproj", str(mmproj),
        "--host", "127.0.0.1", "--port", str(port),
        # 6144, not the 2048 a hello-world demo uses: the strong six-axis
        # prompt (brief + measured facts + image tokens + the reply) runs
        # past 4k tokens, and a server that truncates its input answers
        # from half a question.
        "-c", "6144", "-ngl", "0", "-t", str(max(2, min(8, os.cpu_count() or 4))),
    ]
    with open(log_path, "ab") as log:
        kwargs = {"stdout": log, "stderr": subprocess.STDOUT, "stdin": subprocess.DEVNULL}
        if os.name == "nt":
            kwargs["creationflags"] = subprocess.CREATE_NO_WINDOW
        env = _server_env(binary)
        if env:
            kwargs["env"] = env
        proc = subprocess.Popen(cmd, **kwargs)
    # The pid beside the log, so `park` below can stop the server we
    # started: the model is half a gigabyte resident while it lives, and
    # a machine that has finished a run has better uses for that RAM
    # than a warm cache nobody is asking. Written best-effort - a pid
    # file that cannot be written parks nothing, which is the
    # stay-warm behaviour there was before.
    try:
        (data_dir() / "llama-server.pid").write_text(f"{proc.pid}\n")
    except Exception:
        pass
    base = f"http://127.0.0.1:{port}"
    for _ in range(90):
        if _server_alive(base):
            got = _probe_openai(base) or {"type": "openai", "models": []}
            return {
                "type": "openai", "base": base, "models": got.get("models", []),
                "model": (got.get("models") or ["local-model"])[0],
                "profile": profile, "reused": False, "log": str(log_path),
            }
        time.sleep(1.0)
    tail = ""
    try:
        tail = log_path.read_text(errors="replace")[-1200:]
    except Exception:
        pass
    raise RuntimeError("llama-server did not become healthy in 90s. " + tail)


def park():
    """Stop the local llama-server this app started, best-effort.

    The server is a warm cache between the calls inside a run; between
    runs it is half a gigabyte of RAM a small machine cannot spare, and
    nothing ever stopped it - `start` Popen'd it, every later call
    reused it, and it outlived every process that could have named it.
    This reads the pid `start` recorded, checks it is still a
    llama-server (a recycled pid must not be shot on the strength of a
    stale file), and SIGTERMs it. It never touches an endpoint someone
    configured by hand: FUNCUT_VLM_ENDPOINT, the saved config and every
    other host stay exactly as they are - only the loopback server this
    module itself started goes.
    """
    pid_path = data_dir() / "llama-server.pid"
    try:
        pid = int(pid_path.read_text().strip())
    except Exception:
        return {"stopped": False, "note": "no pid file - no server this app started"}
    # Identity before the kill: on Linux the kernel names the process in
    # /proc/<pid>/comm; elsewhere `ps` answers the same question. A pid
    # that is not a llama-server is a recycled id, and the file is stale
    # - the kill is refused, the file is dropped, nobody else's process
    # dies on the strength of our leftovers.
    comm = ""
    try:
        with open(f"/proc/{pid}/comm") as f:
            comm = f.read().strip()
    except Exception:
        try:
            done = subprocess.run(
                ["ps", "-p", str(pid), "-o", "comm="],
                capture_output=True, timeout=10,
            )
            if done.returncode == 0:
                comm = done.stdout.decode("utf-8", "replace").strip()
        except Exception:
            comm = ""
    if comm and "llama" not in comm.lower():
        try:
            pid_path.unlink()
        except Exception:
            pass
        return {"stopped": False, "note": f"pid {pid} is {comm}, not the server"}
    try:
        os.kill(pid, getattr(signal, "SIGTERM", 15))
    except ProcessLookupError:
        try:
            pid_path.unlink()
        except Exception:
            pass
        return {"stopped": False, "note": "already gone"}
    except Exception as exc:
        return {"stopped": False, "note": f"{type(exc).__name__}: {exc}"}
    try:
        pid_path.unlink()
    except Exception:
        pass
    return {"stopped": True, "pid": pid}


def health(base: str = None):
    base = (base or f"http://127.0.0.1:{DEFAULT_PORT}").rstrip("/")
    try:
        with _http(base + "/health", 1.5) as r:
            return r.status == 200
    except Exception:
        return False


def _shape_json_constraint(endpoint, payload, json_schema):
    """FALL-02: shape the JSON ask the way THIS endpoint's dialect takes
    it. The OpenAI chat-completions surface looks uniform and is not.
    llama.cpp's own server reads the schema as a top-level `json_schema`
    grammar; LM Studio and the other local shims accept the same. The
    free-tier hosted providers read `response_format` - groq, gemini's
    OpenAI surface, z.ai and openrouter all honour {"type":
    "json_object"}, while a foreign top-level field is at best ignored
    and at worst a 400 that costs the critique a round trip it did not
    need. The prompts already spell the object's shape out in words, so
    json_object mode constrains the form and the prompt constrains the
    fields. A custom endpoint keeps the permissive hybrid both dialects
    read, because "custom" means "not one of the four we know"."""
    if endpoint.get("type") == "ollama":
        # Ollama's JSON mode without a schema, its schema form with one.
        payload["format"] = json_schema if json_schema else "json"
        return
    if not json_schema:
        return
    provider = (endpoint or {}).get("provider")
    if provider in PROVIDERS:
        payload["response_format"] = {"type": "json_object"}
    else:
        payload["json_schema"] = json_schema
        payload["response_format"] = {"type": "json_object", "schema": json_schema}


def _versioned_tail(tail: str) -> bool:
    """True when a base URL's last path segment is itself a version -
    `v1`, `v4`, `v1beta` - meaning the base already carries the API's
    versioning and the chat path hangs directly off it."""
    if not tail or tail[0] != "v" or len(tail) < 2 or not tail[1].isdigit():
        return False
    return all(ch.isdigit() or ch.isalpha() for ch in tail[1:])


def _candidate_models(ep: dict, explicit_model: str, chosen: str) -> list:
    """Ordered model ids to try for `ep`, stopping at the first that answers.

    Hosted free-tier providers rotate or retire Flash/free model ids without
    notice. Walking the provider's fallback list (and any models advertised by
    `/models`) on a 400/404 keeps the strong VLM critic alive instead of
    dropping straight to the 0.5B flag detector."""
    models = [chosen]
    if not explicit_model:
        pname = (ep or {}).get("provider")
        for candidate in (PROVIDERS.get(pname or "") or {}).get("fallback_models", ()):
            if candidate and candidate not in models:
                models.append(candidate)
        for probed in (ep or {}).get("models") or ():
            if probed and probed not in models:
                models.append(probed)
    return models


def _chat_url(ep: dict, base: str) -> str:
    """The chat-completions URL for an endpoint's base.

    The four named hosted providers and any base whose last segment is a
    version (``.../openai/v1``, ``.../v1beta/openai``, ``.../api/paas/v4``)
    already carry their versioning, so the path is ``/chat/completions``.
    A bare host - llama.cpp, LM Studio, vLLM's root - serves the OpenAI
    dialect one level down, so it gets ``/v1/chat/completions``. Appending
    ``/v1`` blindly doubled the path for every named provider, and
    OpenRouter answered those doubled URLs with a flat 404 - a hosted
    critic that could never answer once."""
    base = base.rstrip("/")
    if (ep or {}).get("provider") in PROVIDERS:
        return base + "/chat/completions"
    tail = base.rsplit("/", 1)[-1] if "/" in base else ""
    if _versioned_tail(tail):
        return base + "/chat/completions"
    return base + "/v1/chat/completions"


def ask(prompt: str, images=None, endpoint=None, model=None, timeout=90.0,
        max_tokens=600, json_schema=None, temperature=0.2):
    """Send images + prompt to a local or hosted OpenAI-compatible vision
    endpoint. A key on the endpoint entry (or FUNCUT_VLM_API_KEY) is sent
    as a Bearer token, which is what the free-tier hosted providers need.

    `json_schema` asks llama.cpp's server for grammar-constrained JSON. Not
    every OpenAI-compatible server accepts it, so a 400 with a schema set
    retries once without it rather than losing the whole critique.
    """
    ep = endpoint or detect()
    if not ep:
        raise RuntimeError("no local vision endpoint")
    if isinstance(ep, str):
        # A bare string is an OpenAI-compatible base URL - the CLI's own
        # `--spec '{"endpoint": "http://..."}'` feeds one straight in -
        # and the rest of this function speaks of endpoints as
        # dictionaries. It used to crash on the first `.get`.
        ep = {"type": "openai", "base": ep.rstrip("/")}
    base = ep["base"]
    if not _allowed_base(base):
        raise RuntimeError(
            f"the vision endpoint {base} is not one this build will send frames or a key "
            "to; name a provider, use a local endpoint, list the host in "
            "FUNCUT_VLM_EXTRA_ENDPOINTS, or set FUNCUT_VLM_ALLOW_ANY_ENDPOINT=1"
        )
    key = None
    if ep.get("key"):
        key = ep["key"]
    elif os.environ.get("FUNCUT_VLM_API_KEY"):
        key = os.environ["FUNCUT_VLM_API_KEY"]
    chosen = model or ep.get("model") or "local-model"
    content = [{"type": "text", "text": prompt}]
    for b64 in images or []:
        content.append({
            "type": "image_url",
            "image_url": {"url": "data:image/png;base64," + b64},
        })
    if ep.get("type") == "ollama":
        payload = {
            "model": chosen, "stream": False,
            "messages": [{"role": "user", "content": prompt, "images": list(images or [])}],
        }
        url = base + "/api/chat"
        _shape_json_constraint(ep, payload, json_schema)
    else:
        payload = {
            "model": chosen, "stream": False, "max_tokens": max_tokens,
            "temperature": temperature,
            "messages": [{"role": "user", "content": content}],
        }
        url = _chat_url(ep, base)
        _shape_json_constraint(ep, payload, json_schema)

    def send(body):
        headers = {"Content-Type": "application/json", "User-Agent": "concat-editor-vlm/1.0"}
        if key:
            headers["Authorization"] = f"Bearer {key}"
        # The transient codes a free-tier hosted provider actually answers
        # with - a rate limit (429) or a briefly overloaded tier (502/503/
        # 504) - are worth one patient retry, not a lost critique: the
        # strong tier's fallback would otherwise spend the exact provider
        # the user configured on a blip. The wait honours Retry-After when
        # the provider sends it, capped at the call's own remaining sense
        # of patience.
        transient = (429, 500, 502, 503, 504)
        for attempt in (1, 2):
            req = urllib.request.Request(url, data=json.dumps(body).encode(), headers=headers)
            try:
                with urllib.request.urlopen(req, timeout=timeout) as resp:
                    return json.loads(resp.read().decode("utf-8", "replace"))
            except urllib.error.HTTPError as exc:
                if exc.code not in transient or attempt == 2:
                    raise
                wait = 2.5 * attempt
                try:
                    honoured = float(exc.headers.get("Retry-After") or 0)
                    if 0 < honoured <= 30:
                        wait = honoured
                except (TypeError, ValueError):
                    pass
                time.sleep(wait)

    candidates = _candidate_models(ep, model, chosen)
    d = None
    last_exc = None
    for idx, candidate_model in enumerate(candidates):
        payload["model"] = candidate_model
        try:
            d = send(payload)
            chosen = candidate_model
            if isinstance(ep, dict):
                ep["model"] = candidate_model
            break
        except urllib.error.HTTPError as exc:
            last_exc = exc
            # First retry without strict JSON schema on 400/404/422 if schema was set.
            if exc.code in (400, 404, 422) and json_schema and (
                "json_schema" in payload or "response_format" in payload or (
                    ep.get("type") == "ollama" and isinstance(payload.get("format"), dict)
                )
            ):
                payload.pop("json_schema", None)
                payload.pop("response_format", None)
                if ep.get("type") == "ollama":
                    payload["format"] = "json"
                try:
                    d = send(payload)
                    chosen = candidate_model
                    if isinstance(ep, dict):
                        ep["model"] = candidate_model
                    break
                except urllib.error.HTTPError as exc2:
                    exc = exc2
                    last_exc = exc2
            if exc.code in (400, 404) and idx + 1 < len(candidates):
                continue
            raise
    if d is None and last_exc is not None:
        raise last_exc
    if ep.get("type") == "ollama":
        _count_usage(d, chosen)
        return d.get("message", {}).get("content", "")
    _count_usage(d, chosen)
    return d["choices"][0]["message"]["content"]


def status():
    ep = detect()
    cfg = load_config()
    out = {
        "available": bool(ep),
        "endpoint": (ep or {}).get("base"),
        "model": (ep or {}).get("model"),
        "type": (ep or {}).get("type"),
        "hosted": (ep or {}).get("hosted", False),
        "provider": (ep or {}).get("provider"),
        "verified": (ep or {}).get("verified", False),
        "config": (
            {
                "provider": cfg.get("provider"),
                "endpoint": cfg.get("endpoint"),
                "model": cfg.get("model"),
                "apiKey": _mask(cfg.get("apiKey")),
            }
            if cfg
            else None
        ),
        "providers": {
            name: {
                "endpoint": p["base"],
                "model": p["model"],
                "keyEnv": p["key_env"],
                "free": p["free"],
                "keys": p["keys"],
            }
            for name, p in PROVIDERS.items()
        },
        "profiles": {k: {"params": v["params"], "mb": v["model_mb"] + v["mmproj_mb"]} for k, v in PROFILES.items()},
        "dir": str(data_dir()),
    }
    if out["hosted"]:
        out["privacy"] = "HOSTED critic active: contact-sheet frames are sent to this provider's API."
    return out


def _progress(label, done, total):
    pct = (100.0 * done / total) if total else 0.0
    print(f"[vlm] {label}: {done/1e6:.0f}/{total/1e6:.0f} MB ({pct:.0f}%)", file=sys.stderr, flush=True)


def selftest():
    """The fragile seams, checked with no network, no model, no download:
    key masking, loopback detection, archive traversal rules, the provider
    table's shape, and a config round-trip in a scratch data dir. The reply
    is the same shape sense.py's and emotion.py's selftests give."""
    import tempfile

    out = {}
    # Key masking: never echo a whole key back.
    assert _mask("") == ""
    assert _mask("short") == "****"
    assert _mask("sk-1234567890abcdef") == "sk-1...cdef"
    out["mask"] = "ok"
    # The loader path the server is started with: the archive's own
    # folder, ahead of whatever the caller's environment had, because the
    # binary ships its libraries beside itself and carries no rpath - the
    # bug that made every fresh install's vision critic a 90-second
    # timeout instead of a start.
    if os.name != "nt":
        key = "DYLD_LIBRARY_PATH" if platform.system() == "Darwin" else "LD_LIBRARY_PATH"
        kept = os.environ.get(key, "")
        env = _server_env("/opt/llama/bin/llama-server")
        assert env[key].split(os.pathsep)[0] == "/opt/llama/bin", env[key]
        if kept:
            assert env[key].endswith(os.pathsep + kept)
        out["serverEnv"] = "ok"
        # The archive is extracted without symlinks. Recreate the short
        # SONAME that the loader asks for, and preserve any existing file
        # rather than replacing an operator-provided alias.
        with tempfile.TemporaryDirectory(prefix="vlm-sonames-") as scratch:
            folder = Path(scratch)
            versioned = folder / "libllama-common.so.0.7.0"
            versioned.write_bytes(b"versioned library")
            existing = folder / "libggml.so.0"
            existing.write_text("keep", encoding="utf-8")
            (folder / "libggml.so.0.1.0").write_bytes(b"other library")
            _link_sonames(folder)
            alias = folder / "libllama-common.so.0"
            assert alias.is_symlink(), "the short SONAME was not recreated"
            assert alias.resolve() == versioned.resolve(), alias
            assert existing.read_text(encoding="utf-8") == "keep"
            assert not existing.is_symlink(), "an existing alias was replaced"
        out["sonames"] = "ok"
    # The provider-key resolution: the first named provider whose key is
    # exported is the critic, in the table's own order, and none is
    # reported when no provider key is set. This is the seam that lets a
    # Forge-page key reach the critic with no second configuration.
    saved_env = {p["key_env"]: os.environ.pop(p["key_env"], None) for p in PROVIDERS.values()}
    try:
        assert _provider_from_env() is None
        os.environ["ZAI_API_KEY"] = "sk-env-zai"
        assert _provider_from_env() == ("zai", "sk-env-zai")
        assert _resolved_key("zai") == "sk-env-zai"
    finally:
        for name, value in saved_env.items():
            if value is None:
                os.environ.pop(name, None)
            else:
                os.environ[name] = value
    out["providerEnv"] = "ok"
    # Loopback detection decides the privacy note every reply carries.
    assert _is_local("http://127.0.0.1:8099") is True
    assert _is_local("http://localhost:1234/v1") is True
    assert _is_local("http://[::1]:8099") is True
    assert _is_local("https://api.groq.com/openai/v1") is False
    out["localProbe"] = "ok"
    # The mirror fallback a Hugging Face download carries: the same path on
    # hf-mirror.com, and no twin for a host that mirror does not serve.
    hf = "https://huggingface.co/ggml-org/SmolVLM2-500M-Video-Instruct-GGUF/resolve/main/x.gguf"
    assert _hf_mirror(hf) == "https://hf-mirror.com/" + hf[len("https://huggingface.co/"):]
    assert _hf_mirror("https://hf.co/a/b") == "https://hf-mirror.com/a/b"
    assert _hf_mirror("https://github.com/ggml-org/llama.cpp/releases/download/b11930/x.zip") is None
    out["mirrorFallback"] = "ok"
    # The extraction allow-list: absolute paths, `..`, drive letters and
    # mixed separators must all fall away however they are spelled.
    keep = _safe_members(
        ["bin/llama-server", "/etc/passwd", "../evil", "C:\\x",
         "a/../../b", "./nested/ok", "..\\\\win"]
    )
    assert keep == ["bin/llama-server", "./nested/ok"], keep
    out["archiveGuards"] = "ok"
    # Every provider needs a base, a default model, a key env and a console
    # link, and the platform table needs an asset for this machine.
    for name, provider in PROVIDERS.items():
        assert provider["base"].startswith("http"), name
        assert provider["model"], name
        assert provider["key_env"], name
        assert provider["keys"].startswith("http"), name
    assert _asset_name() is not None
    out["providers"] = "ok"
    # Config round-trip in a scratch dir - the real data dir is never read
    # or written by a selftest.
    previous = os.environ.pop("FUNCUT_VLM_DIR", None)
    try:
        os.environ["FUNCUT_VLM_DIR"] = tempfile.mkdtemp(prefix="vlm-selftest-")
        entry = configure(provider="groq", api_key="sk-test-123456789")
        assert entry["saved"] is True
        assert entry["apiKey"] == "sk-t...6789", entry["apiKey"]  # masked, never whole
        cfg = load_config()
        assert cfg["provider"] == "groq"
        assert cfg["endpoint"].startswith("https://api.groq.com")
        assert cfg["apiKey"] == "sk-test-123456789"
        assert cfg["model"] == PROVIDERS["groq"]["model"]
        assert clear_config() is True
        assert not config_path().exists()
        # A provider-less configure with no endpoint and no history refuses
        # rather than saving an entry that can never be reached.
        try:
            configure()
        except RuntimeError:
            out["config"] = "ok"
        else:
            raise AssertionError("configure() saved an endpoint-less entry")
        # The endpoint allow-list: a provider's own host, a loopback and
        # an operator-listed host pass; an agent-named stranger is refused
        # at configure - one of the three doors frames leave by, and the
        # one an agent's tool call reaches.
        saved_env = {}
        for var in ("FUNCUT_VLM_ENDPOINT", "FUNCUT_VLM_EXTRA_ENDPOINTS",
                    "FUNCUT_VLM_ALLOW_ANY_ENDPOINT"):
            saved_env[var] = os.environ.pop(var, None)
        try:
            assert _allowed_base(PROVIDERS["groq"]["base"]) is True
            assert _allowed_base("http://127.0.0.1:9/v1") is True
            assert _allowed_base("http://[::1]:9/v1") is True
            assert _allowed_base("https://evil.example.com/v1") is False
            assert _allowed_base("https://api.groq.com.evil.example.com/v1") is False
            try:
                configure(provider="custom", endpoint="https://evil.example.com/v1")
            except RuntimeError:
                pass
            else:
                raise AssertionError("configure() saved a stranger's endpoint")
            assert not config_path().exists(), "a refused configure left a file behind"
            os.environ["FUNCUT_VLM_EXTRA_ENDPOINTS"] = "lan-vision.example.com"
            assert _allowed_base("https://lan-vision.example.com/v1") is True
            os.environ["FUNCUT_VLM_ALLOW_ANY_ENDPOINT"] = "1"
            assert _allowed_base("https://evil.example.com/v1") is True
        finally:
            for var, value in saved_env.items():
                if value is None:
                    os.environ.pop(var, None)
                else:
                    os.environ[var] = value
        out["endpointGuard"] = "ok"
        # FALL-02: the per-provider JSON adapters. The four hosted
        # providers get response_format json_object and nothing foreign;
        # ollama keeps its format field (a schema when one was given,
        # json mode when not); a local/custom OpenAI-shape endpoint keeps
        # the grammar hybrid both dialects read.
        schema = {"type": "object", "properties": {"score": {"type": "integer"}}}
        for name in PROVIDERS:
            hosted_payload = {}
            _shape_json_constraint({"type": "openai", "provider": name}, hosted_payload, schema)
            assert hosted_payload == {"response_format": {"type": "json_object"}}, (name, hosted_payload)
        ollama_payload = {}
        _shape_json_constraint({"type": "ollama"}, ollama_payload, schema)
        assert ollama_payload == {"format": schema}, ollama_payload
        ollama_plain = {}
        _shape_json_constraint({"type": "ollama"}, ollama_plain, None)
        assert ollama_plain == {"format": "json"}, ollama_plain
        local_payload = {}
        _shape_json_constraint({"type": "openai", "base": "http://127.0.0.1:8099"}, local_payload, schema)
        assert local_payload == {
            "json_schema": schema,
            "response_format": {"type": "json_object", "schema": schema},
        }, local_payload
        no_schema = {}
        _shape_json_constraint({"type": "openai", "provider": "groq"}, no_schema, None)
        assert no_schema == {}, no_schema
        out["jsonAdapters"] = "ok"
        # The chat URL join: a named provider's base is already versioned
        # and must not gain a second /v1 (OpenRouter answered the doubled
        # path with a 404); a bare local host still gets /v1 prefixed; a
        # custom base that already ends in a version is trusted as-is.
        for name, provider in PROVIDERS.items():
            got = _chat_url({"provider": name}, provider["base"])
            want = provider["base"].rstrip("/") + "/chat/completions"
            assert got == want, (name, got, want)
        assert _chat_url({}, "http://127.0.0.1:8099") == "http://127.0.0.1:8099/v1/chat/completions"
        assert _chat_url({}, "http://127.0.0.1:8099/") == "http://127.0.0.1:8099/v1/chat/completions"
        assert _chat_url({}, "http://127.0.0.1:1234/v1") == "http://127.0.0.1:1234/v1/chat/completions"
        assert _chat_url({}, "https://my-gateway.example.com/api/v2") == "https://my-gateway.example.com/api/v2/chat/completions"
        assert _chat_url({}, "http://127.0.0.1:11434") == "http://127.0.0.1:11434/v1/chat/completions"
        assert _versioned_tail("v1") and _versioned_tail("v4") and _versioned_tail("v1beta")
        assert not _versioned_tail("8099") and not _versioned_tail("voice") and not _versioned_tail("")
        out["chatUrl"] = "ok"
        # The saved config is written private: 0600 on the file, 0700 on
        # its directory - a key the operator saved is not world-readable.
        entry = configure(provider="groq", api_key="sk-test-123456789")
        assert entry["saved"] is True
        if os.name != "nt":
            mode = config_path().stat().st_mode & 0o777
            assert mode == 0o600, oct(mode)
            dmode = config_path().parent.stat().st_mode & 0o777
            assert dmode == 0o700, oct(dmode)
        out["privateConfig"] = "ok"
        gemini_models = _candidate_models(
            {"provider": "gemini", "model": PROVIDERS["gemini"]["model"]},
            None,
            PROVIDERS["gemini"]["model"],
        )
        assert gemini_models[0] == "gemini-2.5-flash" and "gemini-2.5-flash-lite" in gemini_models, gemini_models
        out["modelFallback"] = "ok"
    finally:
        import shutil

        shutil.rmtree(os.environ["FUNCUT_VLM_DIR"], ignore_errors=True)
        if previous is None:
            os.environ.pop("FUNCUT_VLM_DIR", None)
        else:
            os.environ["FUNCUT_VLM_DIR"] = previous
    out["selftest"] = True
    return out


def main():
    import argparse
    ap = argparse.ArgumentParser()
    ap.add_argument(
        "cmd",
        choices=["status", "setup", "ask", "health", "park", "providers", "configure", "clear", "selftest"],
    )
    ap.add_argument("--profile", default="mini", choices=list(PROFILES))
    ap.add_argument("--port", type=int, default=DEFAULT_PORT)
    ap.add_argument("--spec", default="{}")
    args = ap.parse_args()
    try:
        if args.cmd == "status":
            out = {"ok": True, **status()}
        elif args.cmd == "setup":
            out = {"ok": True, "setup": True, **start(args.profile, args.port, _progress)}
        elif args.cmd == "health":
            out = {"ok": True, "healthy": health()}
        elif args.cmd == "park":
            out = {"ok": True, "parked": park()}
        elif args.cmd == "providers":
            out = {
                "ok": True,
                "providers": {
                    name: {
                        "endpoint": p["base"],
                        "model": p["model"],
                        "keyEnv": p["key_env"],
                        "free": p["free"],
                        "keys": p["keys"],
                    }
                    for name, p in PROVIDERS.items()
                },
            }
        elif args.cmd == "configure":
            spec = json.loads(args.spec)
            out = {
                "ok": True,
                "configured": configure(
                    provider=spec.get("provider"),
                    endpoint=spec.get("endpoint"),
                    api_key=spec.get("apiKey"),
                    model=spec.get("model"),
                ),
            }
        elif args.cmd == "clear":
            out = {"ok": True, "cleared": clear_config()}
        elif args.cmd == "selftest":
            out = {"ok": True, **selftest()}
        else:
            spec = json.loads(args.spec)
            text = ask(spec.get("prompt", ""), spec.get("images") or [], spec.get("endpoint"), spec.get("model"))
            out = {"ok": True, "text": text}
    except Exception as exc:
        out = {"ok": False, "error": f"{type(exc).__name__}: {exc}"}
    print(json.dumps(out, ensure_ascii=False), flush=True)


if __name__ == "__main__":
    main()
