// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Clips that travel together: the A/V link that pairs a video with its
//! detached sound, and the group that moves a selection as one shape.
//!
//! One arm per command, exactly as [`super::apply`] routes them here;
//! everything these arms share lives in the parent module.

use super::*;

/// Applies one of this module's commands. Any other is a routing error.
pub(super) fn apply(
    project: &mut Project,
    mint: &mut IdMint,
    command: Command,
) -> Result<Outcome, CommandError> {
    match command {
        Command::LinkClips { clip_ids } => {
            let timeline = project.active_mut();
            // Only clips that exist, each once: the link is a set, and a
            // clip handed over twice is still one clip.
            let mut members: Vec<&str> = Vec::new();
            for id in &clip_ids {
                if timeline.clip(id).is_some() && !members.contains(&id.as_str()) {
                    members.push(id.as_str());
                }
            }
            // A pair, or nothing: one clip cannot travel with itself, and
            // no clip at all is not an edit.
            if members.len() < 2 {
                return Ok(Outcome::default());
            }
            // The pairs being left, before any clip is moved: a member
            // leaving one may take it below two, and a link left holding
            // one clip is no link.
            let left: Vec<String> = members
                .iter()
                .filter_map(|id| timeline.clip(id).and_then(|clip| clip.link.clone()))
                .collect();
            let link = mint.next("l");
            let mut applied = false;
            for id in members {
                // Joining a new pair leaves the old one whole, minus this
                // clip: the others keep what they still share.
                if let Some(clip) = timeline.clip_mut(id) {
                    applied |= assign(&mut clip.link, Some(link.clone()));
                }
            }
            for old in left {
                if old == link {
                    continue;
                }
                let alone = timeline
                    .clips
                    .iter()
                    .filter(|clip| clip.link.as_deref() == Some(old.as_str()))
                    .count()
                    == 1;
                if alone {
                    for clip in
                        timeline.clips_where(|clip| clip.link.as_deref() == Some(old.as_str()))
                    {
                        clip.link = None;
                    }
                }
            }
            Ok(Outcome {
                created_id: Some(link),
                applied,
            })
        }

        Command::UnlinkClips { clip_ids } => {
            let timeline = project.active_mut();
            // The links being taken off, before any clip is touched: the
            // rest of each has to be counted as it stood.
            let links: Vec<String> = clip_ids
                .iter()
                .filter_map(|id| timeline.clip(id).and_then(|clip| clip.link.clone()))
                .collect();
            let mut applied = false;
            for id in &clip_ids {
                if let Some(clip) = timeline.clip_mut(id) {
                    applied |= clip.link.take().is_some();
                }
            }
            // A link left holding one clip is no link: with the named clips
            // gone from it, the last one standing is cleared too.
            for link in links {
                let alone = timeline
                    .clips
                    .iter()
                    .filter(|clip| clip.link.as_deref() == Some(link.as_str()))
                    .count()
                    == 1;
                if alone {
                    for clip in
                        timeline.clips_where(|clip| clip.link.as_deref() == Some(link.as_str()))
                    {
                        clip.link = None;
                        applied = true;
                    }
                }
            }
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::GroupClips { clip_ids } => {
            let timeline = project.active_mut();
            // Only clips that exist, each once: the group is a set.
            let mut members: Vec<&str> = Vec::new();
            for id in &clip_ids {
                if timeline.clip(id).is_some() && !members.contains(&id.as_str()) {
                    members.push(id.as_str());
                }
            }
            // A group, or nothing: a clip cannot travel with itself.
            if members.len() < 2 {
                return Ok(Outcome::default());
            }
            // The next number the timeline's own groups have not used, so a
            // group saved with a document can never be minted over on a
            // fresh one.
            let group = timeline
                .clips
                .iter()
                .filter_map(|clip| clip.group)
                .max()
                .unwrap_or(0)
                + 1;
            // The groups being left, before any clip is moved: a member
            // leaving one may take it below two, and a group left holding
            // one clip is no group.
            let left: Vec<u32> = members
                .iter()
                .filter_map(|id| timeline.clip(id).and_then(|clip| clip.group))
                .filter(|old| *old != group)
                .collect();
            let mut applied = false;
            for id in members {
                // Joining a new group leaves the old one whole, minus this
                // clip: the others keep what they still share.
                if let Some(clip) = timeline.clip_mut(id) {
                    applied |= assign(&mut clip.group, Some(group));
                }
            }
            for old in left {
                let alone = timeline
                    .clips
                    .iter()
                    .filter(|clip| clip.group == Some(old))
                    .count()
                    == 1;
                if alone {
                    for clip in timeline.clips_where(|clip| clip.group == Some(old)) {
                        clip.group = None;
                    }
                }
            }
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        Command::UngroupClips { clip_ids } => {
            let timeline = project.active_mut();
            // The groups being left, before any clip is touched: the rest of
            // each has to be counted as it stood.
            let groups: Vec<u32> = clip_ids
                .iter()
                .filter_map(|id| timeline.clip(id).and_then(|clip| clip.group))
                .collect();
            let mut applied = false;
            for id in &clip_ids {
                if let Some(clip) = timeline.clip_mut(id) {
                    applied |= clip.group.take().is_some();
                }
            }
            // A group left holding one clip is no group: with the named
            // clips gone from it, the last one standing is cleared too.
            for group in groups {
                let alone = timeline
                    .clips
                    .iter()
                    .filter(|clip| clip.group == Some(group))
                    .count()
                    == 1;
                if alone {
                    for clip in timeline.clips_where(|clip| clip.group == Some(group)) {
                        clip.group = None;
                        applied = true;
                    }
                }
            }
            Ok(Outcome {
                created_id: None,
                applied,
            })
        }

        _ => unreachable!("commands::apply routes only this module's commands here"),
    }
}
