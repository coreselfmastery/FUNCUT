// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Taking a video's sound out onto its own lane, and putting it back.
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
        Command::DetachAudio { clip_id } => {
            // What comes off, as `(stream, name)`: one sound clip per audio
            // track when the file lists several - a recording that kept the
            // desktop and the microphone apart stays apart, each on a lane
            // of its own - else the one stream the video clip was playing.
            let sounds: Vec<(Option<u32>, String)> = {
                let timeline = project.active();
                let Some(clip) = timeline.clip(&clip_id) else {
                    return Ok(Outcome::default());
                };
                let media = project.media_by_id(&clip.media_id);
                let has_audio = clip.kind == ClipKind::Video
                    && clip.muted != Some(true)
                    && media.is_some_and(|media| media.has_audio)
                    && !timeline
                        .clips
                        .iter()
                        .any(|other| other.detached_from.as_deref() == Some(clip_id.as_str()));
                if !has_audio {
                    return Ok(Outcome::default());
                }
                match media {
                    Some(media) if media.audio_tracks.len() > 1 => media
                        .audio_tracks
                        .iter()
                        .enumerate()
                        .map(|(position, track)| {
                            let label = if track.title.is_empty() {
                                format!("Track {}", position + 1)
                            } else {
                                track.title.clone()
                            };
                            (Some(track.index), format!("{} · {label}", clip.name))
                        })
                        .collect(),
                    _ => vec![(clip.audio_stream, clip.name.clone())],
                }
            };

            let timeline = project.active_mut();
            let clip = timeline.clip(&clip_id).expect("checked above").clone();
            let mut first_sound = None;
            for (stream, name) in sounds {
                // A lane free for the whole span, or a fresh one. Each sound
                // placed takes its lane, so the next looks past it.
                let track_id = {
                    let end = clip.start + clip.duration;
                    let free = timeline.tracks.iter().find(|track| {
                        !timeline.clips.iter().any(|other| {
                            other.track_id == track.id
                                && other.start < end
                                && clip.start < other.start + other.duration
                        })
                    });
                    match free {
                        Some(track) => track.id.clone(),
                        None => {
                            let id = mint.next("t");
                            timeline.tracks.push(Track {
                                id: id.clone(),
                                visible: true,
                                muted: false,
                                extra: Default::default(),
                            });
                            id
                        }
                    }
                };

                let mut sound = clip.clone();
                sound.id = mint.next("c");
                sound.track_id = track_id;
                sound.name = name;
                sound.kind = ClipKind::Audio;
                sound.video_effects = Vec::new();
                sound.transition_in = None;
                sound.detached_from = Some(clip_id.clone());
                sound.muted = None;
                sound.audio_stream = stream;
                first_sound.get_or_insert_with(|| sound.id.clone());
                timeline.clips.push(Arc::new(sound));
            }

            let video = timeline.clip_mut(&clip_id).expect("still present");
            video.muted = Some(true);
            video.filters = Vec::new();
            Ok(Outcome {
                created_id: first_sound,
                applied: true,
            })
        }

        Command::ReattachAudio { clip_id } => {
            let timeline = project.active_mut();
            let Some(clip) = timeline.clip(&clip_id) else {
                return Ok(Outcome::default());
            };
            let video_id = match (&clip.kind, &clip.detached_from) {
                (ClipKind::Audio, Some(source)) => source.clone(),
                _ => clip.id.clone(),
            };
            if timeline.clip(&video_id).is_none() {
                return Ok(Outcome::default());
            }
            let mut sounds: Vec<Clip> = timeline
                .clips
                .iter()
                .filter(|other| other.detached_from.as_deref() == Some(video_id.as_str()))
                .map(|other| Clip::clone(other))
                .collect();
            if sounds.is_empty() {
                return Ok(Outcome::default());
            }
            // A set, not a Vec: the retain below tests every clip on the
            // timeline against it.
            let doomed: HashSet<String> = sounds.iter().map(|sound| sound.id.clone()).collect();
            timeline.clips.retain(|other| !doomed.contains(&other.id));
            // Every stream's chain goes back with its sound, in stream
            // order rather than the timeline's: the detach handed each
            // sound a copy of the video's own chain to edit on its lane,
            // and a copy that is still another's is the same chain, kept
            // once, while one a sound made its own is appended after it.
            // Handing back only the first sound's chain dropped what the
            // others carried (audit Deep Dive 4, A4-3).
            sounds.sort_by_key(|sound| sound.audio_stream);
            let mut kept: Vec<&[AppliedFilter]> = Vec::new();
            for sound in &sounds {
                let chain = sound.filters.as_slice();
                if kept.iter().all(|taken| *taken != chain) {
                    kept.push(chain);
                }
            }
            let video = timeline.clip_mut(&video_id).expect("checked above");
            video.muted = None;
<<<<<<< HEAD
            video.filters = kept.concat();
=======
            // The sound chains come back together, in stream order (A4-3):
            // the sounds were detached as one chain per stream, and a
            // reattach once handed the video only the FIRST one's - the
            // chains of streams 2..n were silently lost. The video's one
            // chain takes the sound that carries edits when exactly one
            // does (the common case: detach, filter one stream,
            // reattach); the identical copies of an unedited pair restore
            // once, exactly what was detached; and a pair with edits on
            // more than one stream concatenates in stream order - every
            // edit survives the round trip, and the order is the streams'
            // own. `sounds` is timeline order here, which happens to be
            // creation order, but nothing promised that: the sort does.
            sounds.sort_by_key(|sound| sound.audio_stream.unwrap_or(0));
            // The chains the video's one chain can carry, decided by how
            // many streams carry edits: identical copies (the unedited
            // round trip) restore once, exactly what was detached, never
            // stacked; a single edited stream's chain survives whole (the
            // common case: detach, filter one stream, reattach); edits on
            // more than one stream concatenate in stream order, so every
            // edit survives the round trip even where no single chain can
            // hold them all.
            let identical = sounds
                .iter()
                .all(|sound| sound.filters == sounds[0].filters);
            let unique = |chain: &[AppliedFilter]| {
                sounds.iter().filter(|sound| sound.filters == chain).count()
            };
            let singles: Vec<&Clip> = sounds
                .iter()
                .filter(|sound| unique(&sound.filters) == 1)
                .collect();
            video.filters = if identical {
                sounds[0].filters.clone()
            } else if singles.len() == 1 {
                singles[0].filters.clone()
            } else {
                sounds
                    .iter()
                    .flat_map(|sound| sound.filters.clone())
                    .collect()
            };
>>>>>>> origin/audit/completion-2026-12-03
            // Reaching here means at least one sound clip was deleted.
            Ok(Outcome {
                created_id: None,
                applied: true,
            })
        }

        _ => unreachable!("commands::apply routes only this module's commands here"),
    }
}
