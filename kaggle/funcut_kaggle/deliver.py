#!/usr/bin/env python3
"""The delivery: the edit as a *project*, not only a movie.

The register's own deliver stage writes the run's records beside the master
— the receipt, the verify report, the covers — inside the project folder.
That folder *is* the editable deliverable: `concat.json` is the timeline
the way a Premiere project is a timeline, the bins carry the media the
cut spends, and a FUNCUT desktop install opens it with File → Open and
every clip, caption, treatment and key is where the run left it, ready to
tweak.

This module packages that folder — whole, nothing stripped — into one
archive under `/kaggle/working/deliverables`, where both the notebook's
Output tab and the Studio's DELIVER tab hand it to the browser. The
master rides inside the project (its own `export/`), so one zip is the
whole delivery: open the mp4 to watch, open the project to edit.
"""

from __future__ import annotations

import os
import time
import zipfile
from dataclasses import dataclass, field
from typing import Any

from .paths import Layout, layout

# The records the register's deliver stage writes beside the edit; a
# delivery that carries them says what the run measured, not only what
# it rendered.
RUN_RECORDS = (
    "auto-edit-report.json",
    "auto-edit-receipt.json",
    "auto-edit-sheet.png",
    "creative-brief.json",
)

# What the archive never carries: the run's own scratch inside the
# project (re-derivable) and editor locks no other machine should read.
EXCLUDED_NAMES = {".lock", ".session", ".DS_Store"}


@dataclass
class Delivery:
    """One packaged project: the archive, the master, the covers."""

    project: str
    archive: str
    master: str | None = None
    covers: list[str] = field(default_factory=list)
    records: list[str] = field(default_factory=list)
    bytes: int = 0
    seconds: float = 0.0

    def as_markdown(self) -> str:
        lines = [f"**Packaged.** `{self.archive}` "
                 f"({self.bytes / 1e6:.1f} MB in {self.seconds:.0f} s)",
                 f"- project (open it in FUNCUT, tweak it): `{self.project}`"]
        if self.master:
            lines.append(f"- master: `{self.master}`")
        for cover in self.covers:
            lines.append(f"- cover: `{cover}`")
        lines.append("- inside the zip: the timeline (`concat.json`), the bins and "
                     "media, the export, the report and the receipt")
        return "\n".join(lines)


def deliveries_dir(lay: Layout | None = None) -> str:
    lay = lay or layout()
    path = os.path.join(lay.working, "deliveries")
    os.makedirs(path, exist_ok=True)
    return path


def find_master(project: str) -> str | None:
    """The run's own render where the register fixes it."""
    master = os.path.join(project, "export", "auto-edit.mp4")
    return master if os.path.exists(master) else None


def find_covers(project: str) -> list[str]:
    """The covers the deliver stage rendered, newest last."""
    covers: list[str] = []
    for name in ("covers", "auto-edit"):
        folder = os.path.join(project, name)
        if not os.path.isdir(folder):
            continue
        for entry in sorted(os.listdir(folder)):
            path = os.path.join(folder, entry)
            if os.path.isfile(path) and entry.lower().endswith((".png", ".jpg")):
                covers.append(path)
    return covers


def _exclude(name: str) -> bool:
    return name in EXCLUDED_NAMES or name.endswith(".lock")


def package(project: str, name: str | None = None, lay: Layout | None = None,
            flatten: bool = False) -> Delivery:
    """One project folder into one zip, kept in the deliveries tree.

    `name` names the archive (default: the project folder's own name,
    stamped); `flatten` puts the project's *contents* at the zip's root
    instead of one folder deep — the default keeps the folder, because
    "unzip, then open the folder in FUNCUT" is the delivery that cannot
    be opened wrong.
    """
    lay = lay or layout()
    project = project.rstrip("/")
    if not os.path.isdir(project):
        raise FileNotFoundError(f"the project folder {project} does not exist")
    stem = name or f"{os.path.basename(project)}-{time.strftime('%Y%m%d-%H%M%S')}"
    archive = os.path.join(deliveries_dir(lay), f"{stem}.zip")
    t0 = time.time()
    root = project if flatten else os.path.dirname(project) or "."
    base = os.path.basename(project)
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_STORED) as zip_file:
        # The folder itself first, so an unzip makes the project dir even
        # when the register left it empty of everything but the timeline.
        if not flatten:
            zip_file.writestr(f"{base}/", "")
        for dirpath, dirnames, filenames in os.walk(project):
            dirnames[:] = sorted(d for d in dirnames if not _exclude(d))
            for filename in sorted(filenames):
                if _exclude(filename):
                    continue
                path = os.path.join(dirpath, filename)
                rel = os.path.relpath(path, root)
                zip_file.write(path, rel)
    covers = find_covers(project)
    records = [os.path.join(project, leaf) for leaf in RUN_RECORDS
               if os.path.exists(os.path.join(project, leaf))]
    return Delivery(
        project=project,
        archive=archive,
        master=find_master(project),
        covers=covers,
        records=records,
        bytes=os.path.getsize(archive),
        seconds=time.time() - t0,
    )


def list_deliveries(lay: Layout | None = None) -> list[dict[str, Any]]:
    """The deliveries tree, newest first, for the Studio's table."""
    rows: list[dict[str, Any]] = []
    for entry in sorted(os.listdir(deliveries_dir(lay)), reverse=True):
        path = os.path.join(deliveries_dir(lay), entry)
        if os.path.isfile(path) and entry.endswith(".zip"):
            stat = os.stat(path)
            rows.append({"name": entry, "path": path,
                         "mb": round(stat.st_size / 1e6, 1),
                         "when": time.strftime("%Y-%m-%d %H:%M",
                                               time.localtime(stat.st_mtime))})
    return rows


def sweep(keep: int = 12, lay: Layout | None = None) -> int:
    """Keep the newest `keep` archives; returns how many were dropped.

    Twenty GB of working disk is generous until a week of runs each carry
    their own media; the sweep is the notebook's own hygiene, and it only
    ever touches the deliveries tree.
    """
    rows = list_deliveries(lay)
    dropped = 0
    for row in rows[keep:]:
        try:
            os.remove(row["path"])
            dropped += 1
        except OSError:
            pass
    return dropped
