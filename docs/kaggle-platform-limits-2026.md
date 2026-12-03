# Kaggle Platform Limits — Fact Sheet (verified Dec 2026)

Researcher 16/20 · FUNCUT project · All facts verified against live Kaggle docs (fetched 2026-12-03 via headless browser), the `Kaggle/kaggle-api` GitHub repo (main branch, CLI 2.2.5), `Kaggle/docker-python` (main, base image 20261027), and recent community notebooks/discussions.

---

## 1. GPU / TPU sessions & quotas

| Item | Value | Source |
|---|---|---|
| Standard GPU | **T4 ×2** (NvidiaTeslaT4 — "GPU T4 ×2, default GPU") | kaggle-api docs/kernels.md (accelerators list, Sep 2026) |
| Other GPUs | NvidiaL4; A100, H100, RTX PRO 6000 (competition/admin-only). **P100 is RETIRED** — push warns "retired accelerator… server runs the session on a replacement" (docs pages still show stale P100 specs) | kaggle-api docs/kernels.md + CHANGELOG 2.2.5 |
| TPUs | TPU v5e-8 (TpuV5E8), TPU v6e-8 (TpuV6E8); docs page still describes TPU v3-8 | kaggle-api docs/kernels.md; kaggle.com/docs/tpu |
| GPU weekly quota | **30 hours/week, resets weekly** — "or sometimes higher depending on demand and resources" (no documented phone-verification bonus) | kaggle.com/docs/efficient-gpu-usage |
| TPU weekly quota | **20 hours/week** | kaggle.com/docs/tpu |
| Max interactive session | **12 h** CPU & GPU; **9 h** TPU | kaggle.com/docs/notebooks (Technical Specifications) |
| Save & Run All (batch) limit | Must finish in **12 h** (9 h TPU) | kaggle.com/docs/notebooks |
| Idle timeouts | Interactive sessions: **60-minute idle timeout**; editing session without code change/execution: **20 minutes** | docs/efficient-gpu-usage; docs/notebooks |
| Experimental bonus | Colab Pro / Pro+ link grants **+15 h / +30 h** GPU per week (limited-time promotion) | kaggle.com/docs/notebooks (Increase GPU compute with Colab Pro) |
| Hardware specs | T4×2: 2× Tesla T4, **4 CPU cores, 29 GB RAM**. CPU-only: 4 cores, 30 GB. TPU 1VM: 96 cores, 330 GB RAM | kaggle.com/docs/notebooks |
| Check quota programmatically | `kaggle quota` (weekly GPU/TPU accelerator hours, with `refreshAt`) | kaggle-api docs/output_format.md |

Key URLs:
- https://www.kaggle.com/docs/efficient-gpu-usage
- https://www.kaggle.com/docs/notebooks
- https://www.kaggle.com/docs/tpu
- https://github.com/Kaggle/kaggle-api/blob/main/docs/kernels.md
- https://github.com/Kaggle/kaggle-api/blob/main/CHANGELOG.md

## 2. Disk

| Path | Size / rule | Source |
|---|---|---|
| `/kaggle/working` | **20 GB** auto-saved (survives Save Version) | kaggle.com/docs/notebooks |
| Scratch (`/tmp`, `/kaggle/tmp`, `/kaggle/temp`) | **~73 GB** (not an official number; consistent community reports 2023–2026: "73GB limit" staff-referenced discussion; "/kaggle/temp has 73GB+ space"; "73GB Disk Crash" notebooks). **NOT 1 TB** — no official source gives 1 TB anywhere; TPU VM gets 330 GB *RAM*, not 1 TB disk | kaggle.com/discussions/product-feedback/461401; community notebooks (search "73GB" on kaggle.com) |
| Scratch behavior | Copy-on-Write overlay; **deleted files do NOT reclaim space** (staff-confirmed bug; causes phantom "out of disk"). `/kaggle/working` is regular storage where delete works | MABe discussion 651748 (staff replicated); MAP 1st-place writeup |
| `/kaggle/input` | Read-only, **network-mounted, slow** (not local disk) | MAP 1st-place writeup; docs |
| Persistence | Only `/kaggle/working` persists across Save Version (20 GB cap). Scratch + pip installs + `/root/.cache` are **wiped** every new session/interactive restart | kaggle.com/docs/notebooks |
| Dataset storage (for overflow) | 200 GB per dataset; 200 GB total private datasets | kaggle.com/docs/datasets |
| kagglehub trick | `kagglehub` downloads inside Kaggle are served from the **shared Kaggle resources cache — not the VM disk** | kagglehub PyPI README |

## 3. New API tokens (KGAT_) & kaggle CLI v2.x

- CLI is now **v2.x** (PyPI `kaggle` 2.2.5, Nov 2026). Install: `pip install kaggle`.
- **Yes — `KAGGLE_API_TOKEN` env var is supported** and is the *recommended* way to use a KGAT token. Auth resolution order: (1) access token (env var `KAGGLE_API_TOKEN` → `~/.kaggle/access_token` file), (2) legacy API key (`kaggle.json` / `KAGGLE_USERNAME`+`KAGGLE_KEY`), (3) OAuth (`kaggle auth login`), (4) anonymous for allow-listed commands.
- The env var value can be the **token itself or a path to a file containing it** (kagglesdk `get_access_token_from_env()`).
- **kaggle.json is NOT required anymore** — Settings → API → "Generate New Token" gives a KGAT_ token; "Create Legacy API Key" (same settings page, https://www.kaggle.com/settings/api) still produces kaggle.json for backwards compatibility.
- **Yes — a KGAT token can call `kaggle kernels push`** (no per-command auth-method restriction in the CLI; changelog confirms KGAT works for all commands; token username is introspected via `OAuthService/IntrospectToken` and cached in `access_token_cache.json`).
- OAuth-flow tokens: access `KGAT_...` (3-hour expiry) + refresh `KGRT_...`; direct API usage: `Authorization: Bearer KGAT_...` header. Kaggle's hosted MCP server uses the same Bearer scheme.
- Inside a Kaggle notebook the CLI auto-authenticates via the session's `KAGGLE_API_V1` token file (kagglesdk detects `KAGGLE_KERNEL_RUN_TYPE`) — but for pushing *your own* kernel, inject your KGAT from Secrets.

Sources:
- https://github.com/Kaggle/kaggle-api/blob/main/docs/README.md#authentication
- https://github.com/Kaggle/kaggle-api/blob/main/CHANGELOG.md (v2.2.5 + "Next")
- kagglesdk `kaggle_env.py` (`get_access_token_from_env`)
- https://www.kaggle.com/docs/api (OAuth 2.0 + rate limits)

## 4. Notebook push — kernel-metadata.json

Canonical example (current API, from `docs/kernels_metadata.md`):

```json
{
  "id": "username/my-awesome-kernel",
  "id_no": 12345,
  "title": "My Awesome Kernel",
  "code_file": "my-awesome-kernel.ipynb",
  "language": "python",
  "kernel_type": "notebook",
  "is_private": "true",
  "enable_gpu": "true",
  "enable_internet": "true",
  "machine_shape": "NvidiaTeslaT4",
  "dataset_sources": ["username/my-awesome-dataset"],
  "competition_sources": [],
  "kernel_sources": [],
  "model_sources": []
}
```

Field notes (all current fields):
- `id`: `username/kernel-slug` (slug = title lowercased, spaces→dashes; update `id` after renaming). `id_no` (numeric) takes precedence if both set.
- `code_file`: required; relative to the metadata file.
- `language`: only `python` (R no longer valid for push).
- `kernel_type`: `script` | `notebook`.
- `is_private` (default **true**), `enable_gpu` (default false), `enable_internet` (default false) — booleans as JSON strings in the docs example.
- `machine_shape`: NEW field — `NvidiaTeslaT4` (T4 ×2), `NvidiaL4`, `TpuV5E8`. CLI equivalent: `kaggle kernels push --accelerator NvidiaTeslaT4`.
- Sources: `dataset_sources` (`user/dataset-slug`), `competition_sources` (`competition-slug`), `kernel_sources` (`user/kernel-slug`), `model_sources` (`user/model-slug/framework/variation/version`).

Push command options (CLI 2.2.5): `kaggle kernels push -p DIR [--accelerator ID] [--timeout SECONDS] [--no-run]`.
- **`--no-run` = Quick Save** (new in 2.2.5): saves a new version WITHOUT executing — use this to push the notebook itself from inside a session, otherwise every push triggers a full batch run that burns your 30 h GPU quota.
- Private kernels: **no documented numeric cap** on count; each version's persisted output capped at 20 GB (`/kaggle/working`); private *datasets* capped at 200 GB total.

Sources:
- https://github.com/Kaggle/kaggle-api/blob/main/docs/kernels_metadata.md
- https://github.com/Kaggle/kaggle-api/blob/main/docs/kernels.md

## 5. Network

- **Internet toggle**: on by default for new notebooks; when off, egress is restricted to kaggle.com data-proxy endpoints. Community notebooks (2026) still instruct **phone verification** for internet+GPU sessions — keep the account phone-verified. (Current official docs no longer state the phone rule explicitly.)
- **Reachable when Internet is ON** (no published allowlist; general outbound HTTPS): `github.com` / `raw.githubusercontent.com` (pip installs from git, everywhere), `huggingface.co` (kagglehub has an `hf-datasets` integration; community notebooks pull HF models daily). `images.pexels.com` is used in Kaggle notebooks; `api.pexels.com` is not specifically documented — test with curl at session start.
- **Rate limiting**: dynamic rate limits on public API + site; handle HTTP 429 with pause/retry (docs/api).
- **Ports / web UI**: no inbound ports are exposed. The proven pattern (Dec 2026, high-vote notebooks):
  - `demo.launch(server_name="127.0.0.1", server_port=<any free port>, share=True, inline=False)` → public **`*.gradio.live`** share link (frp-based proxy; link expires after 1 week; publicly accessible — add Gradio auth).
  - `cloudflared` (trycloudflare) tunnel as backup — "Cloudflare + Gradio share" dual-tunnel pattern used by LTX-2.5 video-generator notebooks on T4.
  - `jupyter_server_proxy` is preinstalled in the image (alternative: proxy via the notebook's Jupyter server).
  - Gradio can also expose your UI as an **MCP server** with `mcp_server=True` in `launch()`.

Evidence: kaggle.com/code/unlockbulk/ltx-2-3-22b-distilled-1-1-q4-t2v-kaggle (17 days old, 1136 votes); gradio guides (share links, gradio.live, 1-week expiry).

## 6. Preinstalled environment (GPU image, base `release-colab-external-images_20261027-060057_RC00`)

- **Image is now built on Google Colab runtime images** (`us-docker.pkg.dev/colab-images/public/runtime:...`) — big 2025/2026 change.
- **Python 3.13** (3.11 → 3.12 in Dec 2025 → 3.13 during 2026; per kaggle_requirements.txt comments).
- **torch 2.11** (inferred: `torchcodec==0.11.0` pin ↔ torch 2.11 per torchcodec compat matrix; community wheels "torch-2.11.0-cu13.0" ⇒ CUDA 13).
- **transformers ≥ 5.0.0 preinstalled; diffusers NOT preinstalled** (must `pip install diffusers` — watch transformers v5 compat).
- jupyterlab + jupyter_server 2.12.5 + jupyter-lsp + **jupyter_server_proxy**; kaggle≥1.8.3, kagglehub≥0.4.2, torchcodec, torchtune, torchmetrics, datasets, accelerate-era stack.
- **ffmpeg preinstalled** (from Colab base; torchcodec uses system ffmpeg, supports ffmpeg 4–8). **NVENC works**: 2026 Kaggle notebooks successfully use `-hwaccel cuda -c:v h264_nvenc` on T4. Exact ffmpeg version floats with the base image — check `ffmpeg -version` at runtime; pin/bundle your own binary if you need an exact build.
- git, openssh-client, git-lfs, p7zip, build-essential, cmake, tesseract-ocr, poppler-utils in image.
- RAM/CPU (T4 ×2): 4 vCPUs, 29 GB RAM.

Source: https://github.com/Kaggle/docker-python (Dockerfile.tmpl, kaggle_requirements.txt, git log).

## 7. Secrets

- Create: notebook editor → **Add-ons → Secrets** → key/value pairs (no CLI support for creating).
- Read in code (preinstalled, Kaggle-only):
```python
from kaggle_secrets import UserSecretsClient
pexels_key = UserSecretsClient().get_secret("PEXELS_API_KEY")
```
- Store `PEXELS_API_KEY` and your `KGAT_...` token here; export the KGAT as `KAGGLE_API_TOKEN` for the CLI in the same session.
- Source: https://github.com/Kaggle/kaggle-api/blob/main/docs/kernels.md#using-secrets-in-kernels

## 8. 2026 changes that affect this project

- **Kaggle hosted MCP server**: `https://www.kaggle.com/mcp` (OAuth 2.0 or `Authorization: Bearer KGAT_...`); tools for Notebooks, Benchmarks, Competitions, Datasets, Models, Hackathons. (Your *in-notebook* MCP server is separate — outbound tunnels work.)
- **kaggle CLI 2.x**: `kaggle quota`, `kaggle search`, `kernels push --no-run`, SSE `kernels logs --follow`, `kaggle benchmarks` commands.
- **Benchmarks product** + Model Proxy (AI inference) spend quota (`kaggle benchmarks quota`); phone verification required for LLM API quotas; **accounts registered after Dec 15, 2025 require extra identity verification** for benchmark task notebooks.
- **Kaggle Packages** (nbdev-exported Python packages from notebook output) + **Dependency Manager** (offline pip installs for internet-disabled competitions).
- **Experimental Kaggle Jupyter Server**: connect Colab/VS Code to the Kaggle session backend ("Colab Compatible URL").
- **Experimental Colab Pro GPU-hours promo** (+15/+30 h week).
- **P100 retired** for pushes (auto-substituted); L4/TPU v5e-8/v6e-8 added.
- Dynamic 429 rate limiting on API; image base moved to Colab (Python 3.13, torch 2.11/cu13).

## Gotchas for FUNCUT (video render + Gradio UI + big model downloads)

1. **30 h GPU/week, 12 h max session, 60-min idle kill.** A blocking `demo.launch(share=True)` cell keeps the kernel busy (session alive), but quota drains the whole time. Budget ~2.5 sessions/day max from one account.
2. **/tmp CoW trap**: intermediate renders written to `/tmp`/`/kaggle/tmp` that are deleted do NOT free space — cumulative writes count against ~73 GB. Write chunked intermediates to `/kaggle/working` (real deletes) and keep the total under 20 GB, or chunk render → upload to Dataset → wipe.
3. **20 GB `/kaggle/working` cap** on what survives Save Version. Ship large outputs via `kaggle datasets version` (200 GB budget) instead.
4. **Push the notebook with `kaggle kernels push --no-run`** — plain push launches a batch GPU run that eats quota. Get KGAT from Secrets → `os.environ["KAGGLE_API_TOKEN"]`; kaggle.json not needed.
5. **Diffusers must be pip-installed; transformers 5.x is preinstalled** — pin a diffusers version compatible with transformers 5 (or downgrade transformers in the same cell) on Python 3.13 (cp313 wheels required).
6. **Model cache**: set `HF_HOME=/kaggle/temp/huggingface` (73 GB scratch, standard community pattern) — never `/kaggle/working` (20 GB cap) or `/root/.cache` (wiped + shares working quota? no — it's on / which is small). Even better: `kagglehub.model_download(...)` — served from shared cache, zero VM disk.
7. **NVENC on T4**: works with stock ffmpeg (verify `ffmpeg -encoders | grep nvenc` at start); note T4 NVENC driver caps ~2–3 concurrent 1080p encode sessions per GPU — serialize encode jobs.
8. **Gradio share link is public** — anyone with the link can trigger GPU renders; add `auth=("user","pass")` to launch. Link dies after 1 week / session end; print both gradio.live and a cloudflared fallback URL.
9. `/kaggle/input` is network-mounted and slow — copy project assets/binary to local scratch before rendering.
10. **Idle**: close-but-running sessions bill quota up to 60 min; stop sessions explicitly (Active Events panel).

## Source index (primary)

- https://www.kaggle.com/docs/notebooks · /docs/efficient-gpu-usage · /docs/tpu · /docs/api · /docs/mcp · /docs/benchmarks · /docs/packages · /docs/datasets (fetched live 2026-12-03)
- https://github.com/Kaggle/kaggle-api — docs/README.md, docs/kernels.md, docs/kernels_metadata.md, docs/output_format.md, CHANGELOG.md, src
- https://github.com/Kaggle/docker-python — Dockerfile.tmpl, kaggle_requirements.txt, git history
- PyPI: kaggle 2.2.5, kagglesdk 0.1.38, kagglehub 1.0.3, torchcodec 0.11.0
- Community: kaggle.com/discussions/product-feedback/461401 (73 GB /tmp, staff), MABe discussion 651748 (CoW delete bug, staff), MAP 1st-place writeup (storage semantics), unlockbulk LTX-2.3/2.5 notebooks (Gradio+cloudflared on T4, Dec 2026), search results for "73GB" notebooks (HF_HOME=/kaggle/temp pattern)
