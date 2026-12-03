// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! What can go wrong while an auto-edit runs, and whether the same call
//! is worth making again.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::stage::Stage;

/// The tools a run may try again when they fail, because a retry lands
/// where the first attempt stood: reads, searches, analyses, the cache
/// fetches (one file into the app's cache, adding nothing to any
/// project), the cold-machine model download (a second call skips what
/// the first already fetched) and the three repair writes (which
/// overwrite a fixed `out` path). Mutating timeline calls are never
/// here - an ambiguous `clip_add` must stop, not double-place. Every
/// entry is a name a call's `tool` field can carry. The watcher's list
/// (`scripts/auto_director.py`) came down carrying five sense action
/// names (`enhance_speech`, `identify_music`, ...) that never ride the
/// wire as a tool - the call names the door (`sense_audio_repair`), the
/// action rides inside the arguments - so five entries could match
/// nothing while the doors the spine leans on hardest (`sense_visual`
/// at 35 call sites, `sense_sound_model`, `sense_sound`) sat outside
/// the table. A door and the member it opens are the same work, and a
/// retry means the same thing through either. The licensed stock
/// search sits here beside its openvid twin: a transient network hiccup
/// during the gather must not cost the run its B-roll.
const RETRYABLE_TOOLS: [&str; 52] = [
    "transcribe",
    "analysis_wait",
    "project_get",
    "plan_validate",
    "voice_signals",
    "emotion",
    "concat_version",
    "local_vlm",
    "footage_plan_suggest",
    "stock_contact_sheet",
    "stock_search",
    "measure_loudness",
    "watch_render",
    "craft_critique",
    "sounds_search",
    "bgm_status",
    "bgm_search",
    "bgm_fetch",
    "openvid_search",
    "openvid_search_batch",
    "openvid_rank_for_slot",
    "openvid_get",
    "openvid_status",
    "timeline_read",
    "collision_check",
    "effects_list",
    // The eight family doors, whole: the wire carries the door and
    // never the action inside it, and the spine's single most-called
    // tool is the one this table used to leave outside - a transient
    // refusal in a vision reading used to fail the stage it served.
    "sense_visual",
    "sense_sound",
    "sense_sound_model",
    "sense_discourse",
    "sense_voice_quality",
    "sense_prosody_style",
    "sense_audio_repair",
    "sense_captions",
    // The spine's other readings: what a media file IS, its beat grid,
    // its scene cuts, its dead air, one frame as an image, the
    // manifest's continuity, the comp's own nodes and the preset
    // library - reads and analyses, nothing a retry could double-place.
    "analyze_beats",
    "analyze_scenes",
    "analyze_silence",
    "media_probe",
    "preview_frame",
    "footage_continuity",
    "motion_inspect",
    "motion_presets",
    // One fetch lands one file in the app's cache and adds nothing to
    // any project, so a retry lands where the first stood - the same
    // class as the watcher's own `bgm_fetch`, taken one per shelf.
    "models_download",
    "openvid_fetch",
    "stock_fetch",
    // The verify stage's last call: a transient refusal AFTER the render
    // was paid for used to kill the whole run with no retry - the most
    // expensive moment to fail non-retryably.
    "motion_probe",
    // A render that needs longer than one wait is still running, not
    // failed - and a transport blip under a long encode should retry the
    // WAIT, not rebuild the sibling project from scratch.
    "export_wait",
    // The chromium engine's own spine, walked by the same contract: a
    // prepared shelf answers the same questions asked again, a caption
    // bake and a motion bake render the same frames from the same ask,
    // and the open and the save are the run's own bookkeeping - a
    // retried open finds the project where it was, and a retried save
    // writes the state the first one was already writing.
    "bgm_prepare",
    "captions_animate",
    "motion_bake",
    "project_open",
    "project_save",
];

/// What a failure sounds like when it is the network's side of the
/// contract, not the tool's. The watcher's own markers, kept word for
/// word.
const RETRYABLE_MARKERS: [&str; 10] = [
    "timeout",
    "timed out",
    "unreachable",
    "connection",
    "reset",
    "temporarily",
    "broken pipe",
    "502",
    "504",
    "try again",
];

/// One tool call, in the shape every tool call already has on the wire:
/// the name `tools/call` carries, and the arguments object the tool's
/// schema takes. The runner's rollback writes these (`edit_undo`), and a
/// failure records the call that was refused, so a person reading the
/// run's events can tell exactly which ask did not land.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCall {
    /// The tool, by its served name: `project_get`, `edit_apply`,
    /// `measure_loudness`.
    pub tool: String,
    /// The call's arguments, exactly as the tool's schema takes them.
    pub arguments: Value,
}

/// A tool call's refusal, as the caller sees it. What the caller knows
/// that the message alone does not: whether the same call could work
/// again, how long to wait before it could, and the JSON-RPC error
/// number the refusal carried, when it carried one.
#[derive(Clone, PartialEq, Debug, thiserror::Error)]
#[error("{message}")]
pub struct ToolError {
    /// The sentence a person would be shown.
    pub message: String,
    /// The caller's own word on whether the same call could work again.
    /// `None` - the common case, an adapter with no opinion - leaves the
    /// runner to decide the way the watcher does: the tool is one whose
    /// retries land, and the message sounds like the network's side.
    pub retryable: Option<bool>,
    /// How long the caller says to wait before trying again, when it says.
    pub retry_after: Option<Duration>,
    /// The JSON-RPC error number the refusal carried (-32000 downwards),
    /// when the caller knows it.
    pub code: Option<i64>,
}

/// The failure the state machine records: where the run stood, which ask
/// was refused, what it said, and whether - and when - the same ask could
/// work again. `context` carries anything the stage knew that the
/// message does not say: signal ids, slot ids, the plan's name.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
#[serde(rename_all = "camelCase")]
pub struct AutoEditError {
    /// The stage that was running when the failure landed.
    pub stage: Stage,
    /// The call that was refused, when the failure came from one.
    pub tool_call: Option<ToolCall>,
    /// The sentence a person would be shown.
    pub message: String,
    /// Whether the same call could work again - a retryable tool whose
    /// failure sounds like the network's side, or a caller that said so.
    pub retryable: bool,
    /// How long to wait before the same call could work, when it could.
    #[serde(with = "crate::state::optional_seconds", default)]
    pub retry_after: Option<Duration>,
    /// What the stage knew that the message does not say.
    #[serde(default)]
    pub context: Value,
}

/// Whether the same call could work again, the way the watcher decides:
/// the tool is one whose retries land, and the failure sounds like the
/// network's side of the contract. A refusal that says `not found` or
/// `unauthorized` is the plan's to fix, not the network's.
pub fn is_retryable(tool: &str, message: &str) -> bool {
    RETRYABLE_TOOLS.contains(&tool) && {
        let lowered = message.to_lowercase();
        RETRYABLE_MARKERS.iter().any(|marker| {
            // The numeric markers keep a word boundary: a "connection
            // reset" is the network's, but "clip 815024 not found" is a
            // clip's - a substring scan would retry three times over a
            // refusal that can never land.
            if marker.chars().all(|c| c.is_ascii_digit()) {
                lowered.match_indices(marker).any(|(at, _)| {
                    let before = lowered[..at].chars().next_back();
                    let after = lowered[at + marker.len()..].chars().next();
                    before.is_none_or(|c| !c.is_ascii_digit())
                        && after.is_none_or(|c| !c.is_ascii_digit())
                })
            } else {
                lowered.contains(marker)
            }
        })
    }
}

impl AutoEditError {
    /// The failure `error` was, at `stage`, answering `call`. The
    /// caller's own retryability word wins when it has one; otherwise
    /// the tool and the message decide, the watcher's way.
    pub fn new(stage: Stage, call: Option<ToolCall>, error: ToolError) -> AutoEditError {
        let retryable = match (&call, error.retryable) {
            (_, Some(word)) => word,
            (Some(call), None) => is_retryable(&call.tool, &error.message),
            (None, None) => false,
        };
        AutoEditError {
            stage,
            tool_call: call,
            message: error.message,
            retryable,
            retry_after: error.retry_after,
            context: error
                .code
                .map(|code| json!({ "code": code }))
                .unwrap_or(Value::Null),
        }
    }

    /// The failure as one line a warning list can carry: the stage, the
    /// tool, the sentence - `watch craft_critique: the contact sheet is
    /// blank` - the shape the revise loop's per-slot failures will read
    /// in.
    pub fn line(&self) -> String {
        match &self.tool_call {
            Some(call) => format!("{} {}: {}", self.stage.label(), call.tool, self.message),
            None => format!("{}: {}", self.stage.label(), self.message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_retry_is_a_tool_whose_retries_land_and_a_network_sounding_failure() {
        assert!(is_retryable("transcribe", "the connection was reset"));
        assert!(is_retryable("bgm_search", "OpenVid timed out"));
        // The tool retries safely, but nothing about the message says the
        // network refused: trying the identical call again would fail the
        // identical way.
        assert!(!is_retryable("transcribe", "the file is not audio"));
        // The message sounds transient, but the call mutates: a retry
        // could double-place what the first attempt already placed.
        assert!(!is_retryable("clip_add", "the connection was reset"));
        // The three doors the spine leans on most are the family's too:
        // a transient failure under a long sense call is the most
        // expensive moment to fail non-retryably - one dropped
        // connection inside one used to kill the whole run (audit A9).
        assert!(is_retryable("sense_visual", "the connection was reset"));
        assert!(is_retryable("sense_sound", "the connection was reset"));
        assert!(is_retryable(
            "sense_sound_model",
            "the connection was reset"
        ));
        // The doors joined the table, not a blanket over it: a refusal
        // the network did not make still stops the run.
        assert!(!is_retryable(
            "sense_visual",
            "the timeline has no video track"
        ));
    }

    #[test]
    fn the_spines_most_called_doors_retry_while_the_dead_action_names_match_nothing() {
        // The doors the spine leans on hardest used to sit outside the
        // table: `sense_visual` is the program's single most-called tool
        // (35 call sites), and a transient refusal in a vision reading
        // failed the stage it served.
        assert!(is_retryable("sense_visual", "the connection was reset"));
        assert!(is_retryable("sense_sound_model", "the door timed out"));
        assert!(is_retryable("sense_sound", "temporarily unreachable"));
        // The work the five dead names stood for still retries - through
        // the door the wire actually carries.
        assert!(is_retryable(
            "sense_audio_repair",
            "the connection was reset"
        ));
        // The five names this table inherited from the watcher are
        // actions, not tools: nothing on the wire carries them as a
        // `tool`, so keeping them was a bet on a card never dealt.
        for action in [
            "detect_music_segments",
            "identify_music",
            "enhance_speech",
            "remove_hiss_hum_rumble",
            "normalize_loudness",
        ] {
            assert!(
                !is_retryable(action, "the connection was reset"),
                "{action} is an action name, not a tool"
            );
        }
    }

    #[test]
    fn every_entry_names_a_tool_the_wire_can_carry() {
        // No entry twice: a duplicate is a seat a real tool never got.
        for (at, name) in RETRYABLE_TOOLS.iter().enumerate() {
            assert!(
                !RETRYABLE_TOOLS[..at].contains(name),
                "{name} sits in the table twice"
            );
        }
        // The spine's other readings and fetches: reads, analyses and
        // cache landings, the calls a transient blip must not kill.
        for tool in [
            "timeline_read",
            "analysis_wait",
            "measure_loudness",
            "analyze_beats",
            "analyze_scenes",
            "analyze_silence",
            "media_probe",
            "preview_frame",
            "footage_continuity",
            "motion_inspect",
            "motion_presets",
            "models_download",
            "openvid_fetch",
            "stock_fetch",
        ] {
            assert!(RETRYABLE_TOOLS.contains(&tool), "{tool} is missing");
        }
        // The mutations stay out, however the message sounds: a retry
        // could double-place what the first attempt already placed.
        for tool in [
            "clip_add",
            "clips_move",
            "clip_audio_levels_db",
            "edit_apply",
            "media_import",
            "project_save",
            "sounds_add",
            "tts_generate",
        ] {
            assert!(!RETRYABLE_TOOLS.contains(&tool), "{tool} must stay out");
        }
    }

    #[test]
    fn the_callers_own_word_about_retrying_wins() {
        let error = AutoEditError::new(
            Stage::Export,
            Some(ToolCall {
                tool: "export_start".to_owned(),
                arguments: json!({ "path": "/edits/Reel" }),
            }),
            ToolError {
                message: "the export queue is busy".to_owned(),
                retryable: Some(true),
                retry_after: Some(Duration::from_secs(3)),
                code: Some(-32004),
            },
        );
        assert!(error.retryable);
        assert_eq!(error.retry_after, Some(Duration::from_secs(3)));
        // The JSON-RPC number the refusal carried rides in the context,
        // where a reader of the record can find it.
        assert_eq!(error.context, json!({ "code": -32004 }));
    }

    #[test]
    fn a_failure_without_a_call_is_not_retryable() {
        let error = AutoEditError::new(
            Stage::Plan,
            None,
            ToolError {
                message: "the program has no stages to run".to_owned(),
                retryable: Some(false),
                retry_after: None,
                code: None,
            },
        );
        assert!(!error.retryable);
        assert_eq!(
            error.line(),
            "plan: the program has no stages to run".to_owned()
        );
    }

    #[test]
    fn a_warning_line_names_the_stage_the_tool_and_the_sentence() {
        let error = AutoEditError::new(
            Stage::Watch,
            Some(ToolCall {
                tool: "craft_critique".to_owned(),
                arguments: json!({ "overall": 6 }),
            }),
            ToolError {
                message: "the contact sheet is blank".to_owned(),
                retryable: None,
                retry_after: None,
                code: None,
            },
        );
        assert_eq!(
            error.line(),
            "watch craft_critique: the contact sheet is blank".to_owned()
        );
    }

    #[test]
    fn the_record_crosses_as_camel_case_json_with_seconds_as_numbers() {
        let error = AutoEditError::new(
            Stage::Gather,
            Some(ToolCall {
                tool: "openvid_search".to_owned(),
                arguments: json!({ "words": "harbor dawn" }),
            }),
            ToolError {
                message: "the index is temporarily unreachable".to_owned(),
                retryable: None,
                retry_after: None,
                code: None,
            },
        );
        let json = serde_json::to_value(&error).expect("an error is JSON");
        assert_eq!(json["stage"], "gather");
        assert_eq!(json["toolCall"]["tool"], "openvid_search");
        assert_eq!(json["toolCall"]["arguments"]["words"], "harbor dawn");
        assert_eq!(json["retryable"], true);
        assert_eq!(json["retryAfter"], serde_json::Value::Null);
        let back: AutoEditError =
            serde_json::from_value(json).expect("an error reads back from JSON");
        assert_eq!(back, error);
    }
}
