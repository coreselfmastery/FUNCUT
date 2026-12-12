# Stock footage, provenance and licensing

This note exists because FUNCUT's B-roll library is a **research dataset**,
not a rights-cleared commercial stock subscription. An edit can be
technically excellent and still be unusable. Know what you are shipping.

Since `v0.2.8-funcut.6` this note is also said where it matters: a
blocking notice comes up on the stock page's first use — the
research-dataset facts — acknowledged once per machine and then never
again. The sticker page carries no gate: its shelf is Fluent Emoji, MIT,
free for commercial and personal use, and the page says the licence on
itself instead. This page remains the full account.

## What OpenVid actually is

`openvid_search` / `openvid_fetch` read a local index of the
[OpenVid-1M](https://huggingface.co/datasets/nkp37/OpenVid-1M) dataset
(937,957 clips in this build) served as a Lance table at
`lance-format/openvid-lance`. OpenVid-1M is a **text-video research
dataset**, assembled from several pre-existing sources. Its own card
describes it as research data; it is not a stock licence and it is not a
warranty of title.

The shelves the index names, and what is known about each:

| `source` | What it is | Practical risk |
| --- | --- | --- |
| `pixabay` | Clips attributed to Pixabay | Pixabay's content licence is generally permissive, but the dataset does not carry per-clip licence metadata or model/property releases. |
| `pexels` | Clips attributed to Pexels | Pexels licence permits commercial use; again, no per-clip releases or attribution record in the index. |
| `celebv` | CelebV-HQ-derived person/face clips | **Identity and likeness rights.** Highest-risk shelf for commercial or political content. Avoid for ads, endorsements or anything implying a real person said or did something. |
| `other` / WebVid | Web-crawled video with scraped alt-text | Unknown provenance. Treat as research-only unless you clear it yourself. |

The live shelves (`stock_search`) walk two aisles in this build. The
default is video - Pexels' and Pixabay's video APIs, every hit an MP4 -
and `kind: "photo"` walks the stills aisle beside it: Pexels'
`/v1/search` photographs and Pixabay's image API with
`image_type=photo`, the same orientation dialects. Every hit says
whether it is a still (`photo`), and a still has no run of seconds to
constrain the gap it fills. Both aisles of a shelf answer under the one
licence, spelled on every hit in `license`: the **Pexels License** and
the **Pixabay Content License** - free for commercial use, no
attribution required, and neither lets you resell the files themselves
as stock. The fetch knows a still when it sees one: the download URL's
extension names the aisle, the head check reads a JPEG/PNG/WebP
signature instead of an MP4 `ftyp`, the cache and the project copy
carry the file's own extension, and `images.pexels.com` sits in the
fetch allowlist beside the video hosts. The AUTO EDIT's gather shops
the video aisle first, and a page that fits nothing earns one photo
search - the same words, the same frame - before the gap is left
empty; a still is admitted on its orientation alone. A still for a
beat can also come from `preview_frame` on a clip, a generated image
(`prompts/ai_media.md`), or a Chromium comp.

Additional facts from the code, not guesses:

- The index stores captions, aesthetic/motion/temporal scores, camera
  motion, fps, duration, bytes and a source label. **It stores no licence
  field, no author, no release information and no attribution string.**
- Caption text is the dataset's own description. It is not a rights record.
- The clips are cut for training: Pixabay/Pexels/CelebV shelves are
  typically **512×512 squares**, WebVid is 720p/1080p landscape. There is
  **no native vertical footage** in the library. A 9:16 edit is always a
  crop. `stock_contact_sheet`'s `cropHint` tells you where the subject is;
  use it rather than centre-cropping blindly.
- Search is SQLite FTS5 BM25 over a prefix of the caption, not a visual
  embedding. That is another reason to *look* at the frames before import.

## Rules for shipping an edit

1. **Internal / research / prototype** — OpenVid is fine. Say so in the
   deliverable.
2. **Monetised or client work** — verify each clip. Prefer `source:
   "pixabay"` or `"pexels"` and re-find the original on the source site to
   confirm the current licence and any required attribution. Keep a record
   of the clip `id`, `name`, `caption`, `source` and the date checked.
3. **Never** use `celebv` clips to imply endorsement, identity, or a real
   person's speech or actions.
4. When in doubt, replace the clip with footage you shot, footage from a
   paid library, or a generated B-roll asset whose licence you hold.

`stock_contact_sheet` returns each candidate's `id`, `name`, `caption`,
`source`, `aesthetic` and `localPath`. Save that list with the project: it is
the closest thing this build has to a provenance log. Since
`v0.2.8-funcut.13` the gate is enforced, not advised: a plan whose
`creativeBrief.monetized` is `true` is refused at `plan_validate` when
its B-roll is OpenVid stock, the runner refuses before anything is
shopped, and `openvid_import` itself takes a `monetized` flag and
refuses the import outright - the index carries no per-clip licence
record, so no clip has a verified licence a monetised edit could
import against. The day the index grows a `licence` column, the
import gate is the place that consults it.

## The other shelves

- `sounds_search` serves the repository's own CC0 sound collection: CC0
  means no attribution is required, but check the individual asset's
  metadata if you redistribute the raw files. `bgm_search` serves two
  music shelves under two licences: FreePD (1,025 whole-track CC0, no
  attribution required) and MobyGratis/OpenLo-Fi (166 tracks, **free for
  non-commercial use only** — never in monetized or client work). Every `bgm` result carries its track's licence in `license` (`CC0-1.0` or `MobyGratis-NonCommercial`), and since `v0.2.8-funcut.13` the rule is enforced, not advised: `bgm_import` takes a `monetized` flag and refuses MobyGratis tracks when it is `true`, the runner shops a monetized bed on the FreePD shelf only, and `plan_validate` blocks a monetized plan that names a `lofi-` track as its bed.
- `magick_search` overlays are Microsoft's Fluent Emoji, **MIT licence**
  — free for commercial and personal use, no attribution required, and
  every search result carries the licence in its `license` field. The
  shelves this replaced (MAGICK's CC BY-NC pictures, OpenMoji's CC BY-SA
  colour set) are gone from the app.
- Anything produced by `motion_bake`, `captions_animate` or
  `motion_overlay` is derived from comps in this repository (AGPL-3.0)
  plus whatever assets you supplied. The rendered output is yours; the
  comp documents are not a substitute for clearing the underlying plate.

## Bottom line

FUNCUT can find a clip; it cannot grant you the rights to it. The tool
returns provenance hints so a person can make the call — it does not make
the call for you.
