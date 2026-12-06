# The OpenVid search deadlock in a GUI auto edit — evidence (30 November 2026)

> **Resolution (30 November 2026, later the same day): the kernel was
> innocent.** The owner the thread picture could not find was the `concat
> api` thread's own outer `search_attempt` frame — the relaxed retry at the
> old line 820 recursed while the first attempt's `held` guard was still
> alive, so the thread waited on a lock held by its own caller, one stack
> frame up, where a guard is a local and no backtrace frame names it. The
> mutex word reading `2` (locked, waiters) was exactly that: the outer
> frame the owner, the GUI thread and the inner retry the waiters. Fixed
> by scoping the attempt's lock so it is released before the retry, with a
> regression test that reproduces the freeze with the network taken out.
> The sections below are the investigation as it stood, kept as the record
> of how the wrong conclusion was narrowed to the right one.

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
  *(Correction, later the same day: the backtrace shows **two stacked
  `search_attempt` frames** — the inner retry waiting on the lock the
  outer frame still held. That is the owner the census of live frames
  could not find: a guard is a stack local, not a frame.)*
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

## The fix (30 November 2026, later the same day)

The trigger: the first caption search whose **exact** terms match
nothing. `search_attempt`'s relaxed retry — the recursive
`return self.search_attempt(query, true)` at the old line 820 — ran
while the first attempt's `held` guard was still alive, and std's
`Mutex` does not re-enter. Both GUI runs froze at the gather's first
B-roll search because that first query matched zero clips on its exact
terms; the headless run survived because its queries happened to match
on the first attempt.

The change: the attempt's count and page queries now run in
`search_under`, called inside a scope that takes the index lock and
releases it when the scope ends; `Ok(None)` is the ask for one relaxed
pass, granted only in `search_attempt` where the lock is free. The
regression test (`a_search_that_matches_nothing_answers_instead_of_waiting`)
builds a two-clip mini index, searches for words that cannot match,
and answers under a deadline — the freeze, were it back, fails the
suite as a timeout instead of hanging it. A workspace-wide sweep the
same day found no other reentrancy of this class: `magick.rs` keeps the
same discipline with an explicit `drop(held)` (line 478), and every
other lock site in the app's own crates either releases before calling
a same-lock method or never nests.
