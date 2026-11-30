# The OpenVid search deadlock in a GUI auto edit — evidence (30 November 2026)

Recorded from the InstaBox sandbox `funcut-17`, FUNCUT `0.2.8-funcut.17`
(build `988305565ad0`), during the first real GUI AUTO EDIT run against a
freshly prepared OpenVid index. Reproduced **twice in a row**, identically.

## Reproduction

1. Machine: 4 vCPU / 8 GiB, Debian 13, software rendering (`CONCAT_GPU=software`),
   desktop via Xvnc, the automation server enabled in Settings.
2. A project with a 116.3 s voiceover on the timeline; OpenVid index
   prepared through the GUI's OpenVid page (937,957 rows, `state: ready`).
3. The Forge page's Monetized switch off, the Auto edit button pressed.

Both runs froze at the **gather** stage's first OpenVid search, ~6 minutes
after the press (run 1 at 06:55:45Z, run 2 at ~07:33Z). The GUI stopped
repainting (the last `AutoEditTick` log line), the Stop button never
responded, and the run never advanced. The process had to be killed.

Run 2 was taken **with the census pre-populated** (all four shelves written
as unanimous `horizontal` verdicts, so `take_census` had nothing to do),
which rules the census out as the trigger.

## The thread picture (gdb thread apply all bt)

- The **GUI main thread**: `Studio::publish_chrome → Library::rows →
  Mutex::lock_contended` — waiting on the index's `Mutex<Index>`.
- A **`concat api` server thread**: `Api::openvid_search →
  Library::search_attempt → Mutex::lock_contended` — waiting on the same
  mutex (both waiters on futex `0x…d96868`; run 1: `0x556fab78c868`).
- The **runner thread**: `openvid_rank_for_slot → backend::Window::call →
  Client::exchange → recv` — waiting for the server's reply, which the
  stuck api thread never sends.
- Two **scheduler workers** (`concat-worker-1/2`): `Mutex::lock_contended`
  on a different mutex (`0x…bf79b770`), their job closures inlined so the
  frame that names the lock is not readable in the backtrace.
- **No thread in the process is inside openvid code holding the index
  mutex.** Both dumps (saved as `bt.txt`, `bt2.txt` in the session
  evidence) show the holder is not any live frame — the mutex is locked
  with no discoverable owner.

Run 1's census had downloaded its sample clips (three MP4s under
`openvid/clips/`, ~18 MB total, timestamped the second before the freeze)
but never wrote its verdict rows: `census` and `dims` were both empty. The
census-pre-populated run 2 froze at the same place without downloading
anything.

## What is ruled out

- The census network phase (run 2 skipped it entirely).
- The reranker (mobileclip2 was absent; `semantic_rerank` answers
  `ranking: keyword-tier` without it).
- The startup I/O gate: `begin_index_warm` holds the gate mutex only to
  bump a counter; no thread sits in `open_index`.
- A slow query: no thread is running SQLite; the app's CPU was ~4 %.
- Poisoning: `rows()` uses `.lock().ok()`, which returns instantly on a
  poisoned mutex; both waiters are parked in `lock_contended`.

## Recovery that works

- Kill the window; the run is unrecoverable in place.
- The **headless** `auto_edit` tool call (the same 22-stage spine in its
  own process, `CONCAT_MCP_ROOTS` over the projects folder) runs the same
  edit to completion — no GUI, no `publish_chrome` contention.
- Pre-populating the census (`INSERT INTO census (source, shape, agreed,
  sample) SELECT DISTINCT source, 'horizontal', 8, 8 FROM clips`) does
  **not** prevent the freeze; it only skips the census.

## What a fix needs

The owner of the index `Mutex<Index>` at the moment of the freeze: a core
dump with full debug symbols, or a lock-holder audit of every path that
takes `self.db`'s lock while the window's publish loop can be inside
`Library::rows`. Until then: a GUI run that freezes at the gather with the
OpenVid page's row count stuck is this bug, not a slow network.
