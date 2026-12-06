"""The platform loudness targets, in one place.

Two doors answer to these numbers: the mastering door
(`audio_repair.normalize_loudness`) puts the mix on the target, and the
measuring door (`sense.loudness`) decides whether the mix met it. They
lived in different modules with different defaults, so a brief that named
its platform had its loudness decided by whichever door was called -
`normalize_loudness` read the platform and `sense.loudness` never did.
One table, both doors.

The names are the ones a caller actually writes. `reels-tiktok` was the
long form; the editor's own spine records `reels` from the frame's aspect,
and an author writes `tiktok`, `instagram`, `shorts` or `broadcast` - all
of which used to fall through to the default because the table only knew
the long one.
"""

from __future__ import annotations

# platform: (integrated LUFS, true-peak ceiling dBTP)
TARGETS = {
    "youtube": (-14.0, -1.0),
    "spotify": (-14.0, -1.0),
    "streaming": (-14.0, -1.0),
    "reels-tiktok": (-14.0, -1.0),
    "podcast": (-16.0, -1.5),
    "apple-podcast": (-16.0, -1.0),
    "broadcast-eu": (-23.0, -1.0),
    "broadcast-atsc": (-24.0, -2.0),
    "quiet": (-20.0, -2.0),
    # The short forms the editor itself records and authors write.
    "reels": (-14.0, -1.0),
    "tiktok": (-14.0, -1.0),
    "instagram": (-14.0, -1.0),
    "shorts": (-14.0, -1.0),
    "broadcast": (-23.0, -1.0),
    "tv": (-23.0, -1.0),
    "audiobook": (-18.0, -3.0),
}

DEFAULT_TARGET = (-14.0, -1.0)


def target_for(name):
    """(integrated LUFS, true-peak dBTP) for a platform, or None.

    None means "this name is not one the shelf knows", and the caller keeps
    its own default rather than guessing a target from a word.
    """
    if name is None:
        return None
    word = str(name).strip().lower()
    if not word:
        return None
    return TARGETS.get(word)


def describe(name):
    """One sentence for a reply: which target the platform asked for."""
    found = target_for(name)
    if found is None:
        return f"`{name}` is not a platform the shelf targets; its default stands"
    lufs, peak = found
    return f"{name} targets {lufs:.0f} LUFS, true peak {peak:.1f} dBTP"


def selftest():
    """The table answers the names callers write, and nothing else."""
    failures = []
    for name, want in (
        ("youtube", (-14.0, -1.0)),
        ("reels", (-14.0, -1.0)),
        ("tiktok", (-14.0, -1.0)),
        ("podcast", (-16.0, -1.5)),
        ("broadcast", (-23.0, -1.0)),
        ("broadcast-eu", (-23.0, -1.0)),
        ("  Podcast ", (-16.0, -1.5)),
    ):
        if target_for(name) != want:
            failures.append(f"{name!r} answered {target_for(name)}, wanted {want}")
    for name in ("", None, "myspace", "reel"):
        if target_for(name) is not None:
            failures.append(f"{name!r} should not be a target, got {target_for(name)}")
    return failures


if __name__ == "__main__":
    problems = selftest()
    print({"ok": not problems, "platforms": len(TARGETS),
           "failures": problems} if problems else
          {"ok": True, "platforms": len(TARGETS), "selftest": "the table answers both doors"})
