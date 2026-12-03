// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The acceptance receipt: what the run actually did, written down as
//! evidence rather than reported as a green word.
//!
//! A run's terminal state says it shipped. It does not say whether the
//! edit was measured, whether the B-roll was shopped on a licensed shelf,
//! whether the captions were timed to words, or which capability the
//! program was built with and never reached. Those are the questions a
//! person - or the next agent - asks before trusting the file, and the
//! answer has to come from the run's own record, not from a prompt that
//! asked for it.
//!
//! Three things are derived here, all from the reply log and the stage
//! record the runner already keeps:
//!
//! - **Coverage** - which capability areas were exercised. A capability
//!   is *consumed* when a tool that provides it answered successfully,
//!   and *unreached* when the program was built with it and no call
//!   landed. Unreached is not a failure by itself: a run with no music
//!   gate to answer, or a project with no graphics to bake, is honest.
//!   It is recorded so nobody has to guess later.
//! - **Gates** - independent checks, one per craft dimension, each
//!   answered from a measured fact (a loudness reading, a craft score, a
//!   verified transcript). A gate whose evidence never arrived is
//!   `Skipped`, never `Pass`: an unmeasured edit is not a measured one.
//! - **Verdict** - `Accepted` only when every required gate passed. A
//!   failed gate is `Rejected` whatever the craft score said, and a
//!   required gate with no evidence is `Incomplete`. A 9/10 craft score
//!   cannot hide a missing narration track.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::ToolCall;
use crate::stage::Stage;

/// The receipt schema's own name, so a reader can tell which shape it
/// holds.
pub const SCHEMA: &str = "funcut.acceptance-receipt/1";

/// What became of one stage in the run.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StageOutcome {
    /// The stage's calls landed and its gates, if any, passed.
    Completed,
    /// The stage was skipped by the resume record: a prior run on this
    /// runner did the work.
    Skipped,
    /// The stage's calls failed under the warn policy; the run shipped
    /// without it.
    Warned,
    /// The stage failed and the run stopped.
    Failed,
    /// The stage was never reached because an earlier one stopped the
    /// run.
    NotReached,
}

impl StageOutcome {
    /// The word the receipt carries.
    pub fn label(self) -> &'static str {
        match self {
            StageOutcome::Completed => "completed",
            StageOutcome::Skipped => "skipped",
            StageOutcome::Warned => "warned",
            StageOutcome::Failed => "failed",
            StageOutcome::NotReached => "not-reached",
        }
    }

    /// Whether the stage's work is on the timeline.
    pub fn landed(self) -> bool {
        matches!(self, StageOutcome::Completed | StageOutcome::Skipped)
    }
}

/// One stage's line in the receipt: what it was asked to do, what it
/// did, and every tool that answered.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StageRecord {
    /// The stage.
    pub stage: Stage,
    /// What became of it.
    pub outcome: StageOutcome,
    /// Every tool that answered successfully, in call order.
    pub calls: Vec<String>,
    /// The failure's sentence, when it warned or failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<String>,
    /// Wall-clock milliseconds the stage spent. `None` for a stage that
    /// never ran; `Some(0)` for a resumed stage the record skipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elapsed_ms: Option<u64>,
}

impl StageRecord {
    /// A record for `stage` that landed, with the tools it called.
    pub fn completed(stage: Stage, calls: Vec<String>) -> StageRecord {
        StageRecord {
            stage,
            outcome: StageOutcome::Completed,
            calls,
            failure: None,
            elapsed_ms: None,
        }
    }

    /// A record for a stage the resume record skipped.
    pub fn skipped(stage: Stage) -> StageRecord {
        StageRecord {
            stage,
            outcome: StageOutcome::Skipped,
            calls: Vec::new(),
            failure: None,
            elapsed_ms: Some(0),
        }
    }

    /// The same record, with the time the stage spent.
    pub fn with_elapsed(mut self, elapsed: std::time::Duration) -> StageRecord {
        self.elapsed_ms = Some(elapsed.as_millis().min(u128::from(u64::MAX)) as u64);
        self
    }
}

/// A capability area of the editor: the group of tools one kind of
/// decision is made with. The areas are the director's own - the
/// measured voice, the plan, the footage, the motion, the words on
/// screen, the sound, the look, and the review that judges them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Capability {
    /// The voice measured: transcription, delivery, emotion, discourse.
    Measurement,
    /// The plan: the creative brief, the edit plan and its gate.
    Planning,
    /// The picture: stock search, inspection, continuity, footage gaps.
    Footage,
    /// The motion engine: presets, frames, bakes, reels, overlays.
    Motion,
    /// The words on screen: captions, word timing, titles.
    Captions,
    /// The bed: music search, import, loudness, ducking.
    Music,
    /// The accents: the sound shelf and its placements.
    Sfx,
    /// The look: effects, layers, keyed grades.
    Grade,
    /// The review: the contact sheet, the craft score, the vision critic.
    Review,
    /// The output: the saved editable project, or an explicitly requested export.
    Delivery,
}

impl Capability {
    /// Every area, in the order the receipt lists them.
    pub const ALL: [Capability; 10] = [
        Capability::Measurement,
        Capability::Planning,
        Capability::Footage,
        Capability::Motion,
        Capability::Captions,
        Capability::Music,
        Capability::Sfx,
        Capability::Grade,
        Capability::Review,
        Capability::Delivery,
    ];

    /// The word the receipt carries.
    pub fn label(self) -> &'static str {
        match self {
            Capability::Measurement => "measurement",
            Capability::Planning => "planning",
            Capability::Footage => "footage",
            Capability::Motion => "motion",
            Capability::Captions => "captions",
            Capability::Music => "music",
            Capability::Sfx => "sfx",
            Capability::Grade => "grade",
            Capability::Review => "review",
            Capability::Delivery => "delivery",
        }
    }

    /// The capability a tool serves, when it serves one of these areas.
    /// A tool nobody lists here is an editing operation, not a reading -
    /// `clip_add` places a clip, it does not decide anything - and is
    /// recorded in the stage's call list without claiming an area.
    pub fn of_tool(tool: &str) -> Option<Capability> {
        Some(match tool {
            "transcribe"
            | "voice_signals"
            | "emotion"
            | "sense_audio_repair"
            | "sense_discourse"
            | "sense_voice_quality"
            | "sense_prosody_style"
            | "sense_captions"
            | "analyze_beats"
            | "analyze_scenes"
            | "analyze_silence" => Capability::Measurement,
            "creative_brief" | "plan_validate" | "footage_plan_suggest" => Capability::Planning,
            "stock_search"
            | "stock_fetch"
            | "stock_import"
            | "stock_contact_sheet"
            | "footage_continuity"
            | "openvid_search"
            | "openvid_search_batch"
            | "openvid_rank_for_slot"
            | "openvid_get"
            | "openvid_fetch"
            | "openvid_import"
            | "openvid_status"
            | "openvid_prepare" => Capability::Footage,
            "motion_presets" | "motion_inspect" | "motion_frame" | "motion_bake"
            | "motion_reel" | "motion_import" | "motion_overlay" | "motion_preview"
            | "motion_probe" | "scene_analysis" | "scene_timeline" => Capability::Motion,
            "captions_add"
            | "captions_animate"
            | "title_add"
            | "title_style_words"
            | "title_clear_word_styles" => Capability::Captions,
            "bgm_search" | "bgm_fetch" | "bgm_import" | "bgm_status" | "bgm_prepare"
            | "measure_loudness" => Capability::Music,
            "sounds_search" | "sounds_add" => Capability::Sfx,
            "effects_list" | "effect_layer_add" | "effect_key_set" => Capability::Grade,
            "watch_render" | "craft_critique" | "local_vlm" | "preview_frame" => Capability::Review,
            "export_start" | "export_wait" | "export_status" | "collision_check"
            | "project_save" | "timeline_read" => Capability::Delivery,
            _ => return None,
        })
    }
}

/// What one capability area did in the run.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityRecord {
    /// The area.
    pub capability: Capability,
    /// Whether a tool serving it answered successfully.
    pub consumed: bool,
    /// The tools of it that answered, in call order, deduplicated.
    pub tools: Vec<String>,
}

/// How one quality gate answered.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GateStatus {
    /// Measured, and it met the bar.
    Pass,
    /// Measured, and it did not.
    Fail,
    /// The evidence the gate reads never arrived. Not a pass: an
    /// unmeasured dimension is unknown, and unknown is not good.
    Skipped,
}

impl GateStatus {
    /// The word the receipt carries.
    pub fn label(self) -> &'static str {
        match self {
            GateStatus::Pass => "pass",
            GateStatus::Fail => "fail",
            GateStatus::Skipped => "skipped",
        }
    }
}

/// One independent quality gate: a single craft dimension, the fact that
/// answers it, and the answer.
///
/// The gates are independent on purpose. A craft score of 9/10 is one
/// number about the picture; it cannot speak for the audio, the export's
/// integrity or the narration's presence. Each dimension answers for
/// itself, so a flaw in one is never averaged away by strength in
/// another.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GateRecord {
    /// The dimension's own name: `story`, `audio`, `export-integrity`.
    pub gate: String,
    /// The answer.
    pub status: GateStatus,
    /// The measured fact the answer was read from, said plainly.
    pub evidence: String,
    /// Whether the run is incomplete without this gate. A required gate
    /// that was skipped makes the verdict `Incomplete`; an optional one
    /// that was skipped is only recorded.
    pub required: bool,
}

impl GateRecord {
    /// A gate answered from `evidence`.
    pub fn new(
        gate: &str,
        status: GateStatus,
        evidence: impl Into<String>,
        required: bool,
    ) -> GateRecord {
        GateRecord {
            gate: gate.to_owned(),
            status,
            evidence: evidence.into(),
            required,
        }
    }
}

/// The run's standing, read from its gates rather than from its exit.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    /// Every gate that answered passed, and every required one answered.
    Accepted,
    /// No gate failed, but at least one required gate had no evidence.
    Incomplete,
    /// A gate failed: the file may exist, the edit is not accepted.
    Rejected,
}

impl Verdict {
    /// The word the receipt carries.
    pub fn label(self) -> &'static str {
        match self {
            Verdict::Accepted => "accepted",
            Verdict::Incomplete => "incomplete",
            Verdict::Rejected => "rejected",
        }
    }
}

/// One asset the run brought into the project, with the rights it stands
/// on. A licensed shelf's hit carries its licence in the search page and
/// its import's reply; the research index (OpenVid) carries none, which
/// is why it is recorded as unrecorded rather than assumed clean.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetRecord {
    /// Which shelf it came from: `pexels`, `pixabay`, `openvid`, `bgm`,
    /// `sounds`, `magick`, `motion`.
    pub provider: String,
    /// The clip's or track's id on that shelf.
    pub id: String,
    /// The licence the shelf's own reply spelled, when it spelled one.
    /// `None` is the honest answer for an index with no per-clip record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    /// Who made it, when the shelf named them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// The URL the asset was taken from, when the run knows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Whether the rights allow a monetized edit. `None` is unknown, and
    /// unknown is not permission.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commercial_ok: Option<bool>,
}

/// Every asset the run imported, read from the import calls' own replies
/// and arguments. A run that imported nothing has an empty list, which
/// is the truth about a project that used only its own media.
pub fn provenance_of(observed: &[(ToolCall, Value)]) -> Vec<AssetRecord> {
    let mut assets: Vec<AssetRecord> = Vec::new();
    // The music shelf's own licence records, remembered from the search
    // and fetch replies the run made before it imported: bgm_import's
    // reply carries media ids and a view, never a licence, so the
    // import arm below used to read a key that never exists and record
    // every bed as an asset with unrecorded rights - on the one asset
    // the receipt exists to vouch for.
    let mut bgm_rights: std::collections::HashMap<String, (Option<String>, Option<String>)> =
        std::collections::HashMap::new();
    let text = |value: &Value, key: &str| {
        value
            .get(key)
            .and_then(Value::as_str)
            .filter(|word| !word.trim().is_empty())
            .map(str::to_owned)
    };
    // The ids an import call named: the live shelves take one `id`, the
    // research index and the music shelf take an `ids` array.
    let ids_of = |arguments: &Value| -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        if let Some(id) = text(arguments, "id") {
            ids.push(id);
        }
        if let Some(list) = arguments.get("ids").and_then(Value::as_array) {
            for id in list {
                let id = match id {
                    Value::String(word) => word.clone(),
                    Value::Number(number) => number.to_string(),
                    _ => continue,
                };
                if !id.trim().is_empty() && !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        ids
    };
    for (call, reply) in observed {
        let provider = text(&call.arguments, "provider");
        let url = text(&call.arguments, "url");
        let ids = ids_of(&call.arguments);
        let id = ids.first().cloned();
        if call.tool.as_str() == "bgm_search" || call.tool.as_str() == "bgm_fetch" {
            let tracks: Vec<&Value> = if call.tool.as_str() == "bgm_search" {
                reply
                    .get("tracks")
                    .and_then(Value::as_array)
                    .map(|list| list.iter().collect())
                    .unwrap_or_default()
            } else {
                std::iter::once(reply).collect()
            };
            for track in tracks {
                if let Some(track_id) = text(track, "id") {
                    bgm_rights.insert(track_id, (text(track, "license"), text(track, "artist")));
                }
            }
        }
        let record = match call.tool.as_str() {
            // The live shelves' import: the licence travels in the reply.
            // A reply that spelled no licence is not a monetizable asset:
            // the receipt recorded `commercial_ok: true` with a null
            // licence - "safe to sell, licence unknown" - and the
            // unlicensed count never listed it.
            "stock_import" => {
                let license = text(reply, "license");
                Some(AssetRecord {
                    provider: provider.clone().unwrap_or_else(|| "stock".to_owned()),
                    id: id.clone().unwrap_or_default(),
                    // The credit the licence asks to keep: the import's
                    // own reply names the author it wrote into the
                    // document, and a reply from before it spelled one
                    // is read from the call's own argument - the search
                    // hit's author, passed through by the spine.
                    author: text(reply, "author").or_else(|| text(&call.arguments, "author")),
                    url: url.clone(),
                    commercial_ok: Some(license.is_some()),
                    license,
                })
            }
            // The research index: no per-clip record, and the import tool
            // refuses a monetized edit, so commercial use is unknown.
            // The research index takes many ids at once; each is its own
            // asset with its own (absent) record.
            "openvid_import" => {
                for id in &ids {
                    if !assets
                        .iter()
                        .any(|asset| asset.provider == "openvid" && &asset.id == id)
                    {
                        assets.push(AssetRecord {
                            provider: "openvid".to_owned(),
                            id: id.clone(),
                            license: None,
                            author: None,
                            url: url.clone(),
                            commercial_ok: None,
                        });
                    }
                }
                None
            }
            "bgm_import" => {
                // One asset per track the import named: the licence each
                // track carries was spelled by the search or fetch reply
                // that chose it (bgm_import's own reply never carries
                // one), and commercial_ok is the licence's own verdict -
                // CC0 permits a monetized edit, MobyGratis refuses it.
                for track_id in &ids {
                    let (license, artist) =
                        bgm_rights.get(track_id).cloned().unwrap_or((None, None));
                    let commercial_ok = match license.as_deref() {
                        Some("CC0-1.0") => Some(true),
                        Some(_) => Some(false),
                        None => None,
                    };
                    if !assets
                        .iter()
                        .any(|asset| asset.provider == "bgm" && &asset.id == track_id)
                    {
                        assets.push(AssetRecord {
                            provider: "bgm".to_owned(),
                            id: track_id.clone(),
                            license,
                            author: artist,
                            url: None,
                            commercial_ok,
                        });
                    }
                }
                None
            }
            "sounds_add" => Some(AssetRecord {
                provider: "sounds".to_owned(),
                id: id.clone().unwrap_or_default(),
                // The bundled shelf is CC0 throughout; the reply says so.
                license: text(reply, "license").or_else(|| Some("CC0-1.0".to_owned())),
                author: None,
                url: None,
                commercial_ok: Some(true),
            }),
            "magick_add" => Some(AssetRecord {
                provider: "magick".to_owned(),
                id: id.clone().unwrap_or_default(),
                license: text(reply, "license"),
                author: None,
                url: None,
                commercial_ok: None,
            }),
            "motion_import" | "motion_bake" => Some(AssetRecord {
                provider: "motion".to_owned(),
                id: text(reply, "hash")
                    .or_else(|| text(&call.arguments, "preset"))
                    .unwrap_or_default(),
                license: None,
                author: None,
                url: None,
                commercial_ok: Some(true),
            }),
            // The voice the run itself spoke, sealed with its own
            // provenance record: the sha256 the seal pinned to the
            // finished take, the licence the policy spelled, and a
            // commercial verdict the licence's own words decide. The
            // seal is the one asset whose rights the RUN authored, and
            // the receipt is where it vouches for its own work.
            "sense_captions"
                if text(&call.arguments, "action").as_deref() == Some("seal_voice") =>
            {
                let sha = text(reply, "sha256");
                let license = reply
                    .get("policy")
                    .and_then(|policy| text(policy, "license"));
                let commercial_ok = match license.as_deref() {
                    Some(word) if word.contains("Apache") => Some(true),
                    Some(word) if word.contains("NC") || word.contains("NonCommercial") => {
                        Some(false)
                    }
                    Some(_) => None,
                    None => None,
                };
                Some(AssetRecord {
                    provider: "voice".to_owned(),
                    id: sha.clone().unwrap_or_default(),
                    license,
                    author: None,
                    url: None,
                    commercial_ok,
                })
            }
            // The kept bed's own measured descriptor: an offline
            // fingerprint - tempo, key, mood tags, the query the
            // library itself would answer - recorded as what the mix
            // actually carries. It is NOT a licence: the row stands
            // beside the shelf's own licensed record, the measurement
            // under the claim.
            "sense_audio_repair"
                if text(&call.arguments, "action").as_deref() == Some("identify_music") =>
            {
                Some(AssetRecord {
                    provider: "music-measured".to_owned(),
                    id: text(reply, "libraryQuery").unwrap_or_default(),
                    license: None,
                    author: None,
                    url: None,
                    commercial_ok: None,
                })
            }
            _ => None,
        };
        if let Some(record) = record
            && !record.id.is_empty()
            && !assets
                .iter()
                .any(|asset| asset.provider == record.provider && asset.id == record.id)
        {
            assets.push(record);
        }
    }
    assets
}

/// What one run did, as evidence.
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AcceptanceReceipt {
    /// The schema's own name.
    pub schema: String,
    /// The project the run edited.
    pub project: String,
    /// Where the export landed.
    pub export: String,
    /// Every stage, in the program's order.
    pub stages: Vec<StageRecord>,
    /// Every capability area, whether it was consumed and by what.
    pub capabilities: Vec<CapabilityRecord>,
    /// The quality gates, one per dimension.
    pub gates: Vec<GateRecord>,
    /// Every warn-policy failure, one line each.
    pub warnings: Vec<String>,
    /// Every asset the run brought into the project, with the rights it
    /// stands on: the provenance manifest a monetized edit is published
    /// from.
    #[serde(default)]
    pub assets: Vec<AssetRecord>,
    /// Where the run's rendered file landed, when one did: the file the
    /// export job actually wrote, as the wait that settled it named it.
    /// Distinct from `export`, which is the program's own deliverable -
    /// "timeline" when the editable project is the thing that ships -
    /// so a receipt reader who wants the MP4 to play finds it here
    /// instead of parsing stage evidence for the path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rendered_export: Option<String>,
    /// The standing the gates earn.
    pub verdict: Verdict,
}

impl AcceptanceReceipt {
    /// The receipt for a run that walked `stages` over `project`,
    /// exporting to `export`, with `gates` and `warnings`.
    ///
    /// The capability coverage is derived from the stages' own call
    /// lists, so the receipt cannot claim a capability the run did not
    /// reach: the tools that answered are the only evidence there is.
    pub fn new(
        project: impl Into<String>,
        export: impl Into<String>,
        stages: Vec<StageRecord>,
        gates: Vec<GateRecord>,
        warnings: Vec<String>,
    ) -> AcceptanceReceipt {
        let mut capabilities = Vec::new();
        for capability in Capability::ALL {
            let mut tools: Vec<String> = Vec::new();
            for record in &stages {
                for tool in &record.calls {
                    let named_capability = Capability::of_tool(tool) == Some(capability);
                    // The built-in caption composer deliberately emits a
                    // custom edit_apply batch for per-group styles and
                    // word accents instead of captions_add. Its stage is
                    // the reliable capability identity for that call.
                    let stage_capability = (record.stage == Stage::Captions
                        && tool == "edit_apply"
                        && capability == Capability::Captions)
                        || (record.stage == Stage::Transcribe
                            && tool == "analysis_wait"
                            && capability == Capability::Measurement);
                    if (named_capability || stage_capability) && !tools.contains(tool) {
                        tools.push(tool.clone());
                    }
                }
            }
            capabilities.push(CapabilityRecord {
                capability,
                consumed: !tools.is_empty(),
                tools,
            });
        }
        let verdict = verdict_of(&gates);
        AcceptanceReceipt {
            schema: SCHEMA.to_owned(),
            project: project.into(),
            export: export.into(),
            stages,
            capabilities,
            gates,
            warnings,
            assets: Vec::new(),
            rendered_export: None,
            verdict,
        }
    }

    /// The capability areas the program was built with and the run never
    /// reached, each with the reason a person would want. A run is not
    /// wrong for having one - a project with no graphics to bake has no
    /// motion to make - but the receipt says so rather than leaving it
    /// to be discovered.
    pub fn unreached(&self) -> Vec<&CapabilityRecord> {
        self.capabilities
            .iter()
            .filter(|record| !record.consumed)
            .collect()
    }

    /// The receipt with the run's asset provenance attached.
    pub fn with_assets(mut self, assets: Vec<AssetRecord>) -> AcceptanceReceipt {
        self.assets = assets;
        self
    }

    /// The receipt with the rendered file the run shipped attached, when
    /// it shipped one: the builder form of the field the runner derives
    /// from the evidence, so a receipt built by hand stays honest by
    /// carrying nothing it cannot prove.
    pub fn with_rendered_export(mut self, rendered: Option<String>) -> AcceptanceReceipt {
        self.rendered_export = rendered;
        self
    }

    /// The assets whose rights do not permit a monetized edit: the list a
    /// publisher has to answer for before the video earns money.
    pub fn unlicensed(&self) -> Vec<&AssetRecord> {
        self.assets
            .iter()
            .filter(|asset| asset.commercial_ok != Some(true))
            .collect()
    }

    /// Whether every required gate answered with evidence.
    pub fn complete(&self) -> bool {
        self.gates
            .iter()
            .filter(|gate| gate.required)
            .all(|gate| gate.status != GateStatus::Skipped)
    }

    /// The receipt as JSON: the artifact written beside the edit.
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({ "schema": SCHEMA }))
    }

    /// One paragraph a person reads: the verdict, the gate that decided
    /// it, and what was never reached. The pane's own status line.
    pub fn summary(&self) -> String {
        let failed: Vec<&GateRecord> = self
            .gates
            .iter()
            .filter(|gate| gate.status == GateStatus::Fail)
            .collect();
        let missing: Vec<&GateRecord> = self
            .gates
            .iter()
            .filter(|gate| gate.required && gate.status == GateStatus::Skipped)
            .collect();
        let unreached: Vec<&str> = self
            .unreached()
            .iter()
            .map(|record| record.capability.label())
            .collect();
        let mut line = format!("{}:", self.verdict.label());
        if !failed.is_empty() {
            line.push_str(&format!(
                " {} gate(s) failed ({})",
                failed.len(),
                failed
                    .iter()
                    .map(|gate| gate.gate.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if !missing.is_empty() {
            line.push_str(&format!(
                " {} required gate(s) unmeasured ({})",
                missing.len(),
                missing
                    .iter()
                    .map(|gate| gate.gate.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if !self.warnings.is_empty() {
            line.push_str(&format!(" {} warning(s)", self.warnings.len()));
        }
        if !unreached.is_empty() {
            line.push_str(&format!(" never reached: {}", unreached.join(", ")));
        }
        let unlicensed = self.unlicensed();
        if !unlicensed.is_empty() {
            line.push_str(&format!(
                " {} asset(s) with unrecorded rights ({})",
                unlicensed.len(),
                unlicensed
                    .iter()
                    .map(|asset| format!("{}:{}", asset.provider, asset.id))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        line
    }
}

/// The gates every run is held to, answered from the replies the run's
/// own calls drew. Each dimension is read from the tool that measures it,
/// so a gate can only pass on evidence the run actually produced:
///
/// - **story** - the plan validated as both structurally valid and
///   creatively ready. A run that never validated a plan has no story
///   gate to pass.
/// - **words** - the export's words re-read and compared to what the
///   edit placed (`emotion {action: verify}`). A render whose narration
///   does not match is rejected however good it looks.
/// - **audio** - the mix measured against the platform's loudness
///   target.
/// - **export-integrity** - the rendered file opened by the media
///   reader, which refuses a missing or unreadable file. This is the
///   gate a craft score can never stand in for: a 9/10 sheet of a broken
///   file is still a broken file.
/// - **visual** - the craft score against the bar. Optional: a run whose
///   critic could not see the frames is recorded, not rejected, because
///   the other gates still speak for the file.
/// - **captions** and **motion** - optional, and answered only when the
///   run made them: a project with no graphics to bake has no motion to
///   prove.
///
/// Validate the editable timeline against the editor's actual summary
/// contract. A non-empty clips array is not enough: every clip must have a
/// valid lane and time span, every file-backed clip must resolve to a media
/// bin item, and every referenced source file must still exist on disk.
pub fn timeline_integrity(view: &Value) -> Result<String, String> {
    let clips = view
        .pointer("/timeline/clips")
        .and_then(Value::as_array)
        .ok_or_else(|| "timeline_read did not return timeline.clips".to_owned())?;
    let tracks = view
        .pointer("/timeline/tracks")
        .and_then(Value::as_array)
        .ok_or_else(|| "timeline_read did not return timeline.tracks".to_owned())?;
    let media = view
        .get("media")
        .and_then(Value::as_array)
        .ok_or_else(|| "timeline_read did not return the media bin".to_owned())?;

    if clips.is_empty() {
        return Err("the saved timeline contains no clips".to_owned());
    }

    let mut track_ids = std::collections::HashSet::new();
    for (index, track) in tracks.iter().enumerate() {
        let id = track
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
            .ok_or_else(|| format!("track {} has no id", index + 1))?;
        if !track_ids.insert(id) {
            return Err(format!("duplicate track id `{id}`"));
        }
    }

    let mut media_by_id = std::collections::HashMap::new();
    for (index, item) in media.iter().enumerate() {
        let id = item
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
            .ok_or_else(|| format!("media item {} has no id", index + 1))?;
        let path = item
            .get("path")
            .and_then(Value::as_str)
            .filter(|path| !path.trim().is_empty())
            .ok_or_else(|| format!("media item `{id}` has no source path"))?;
        let duration = item.get("duration").and_then(Value::as_f64);
        if media_by_id.insert(id, (path, duration)).is_some() {
            return Err(format!("duplicate media id `{id}`"));
        }
    }

    let mut clip_ids = std::collections::HashSet::new();
    let mut checked_sources = std::collections::HashSet::new();
    let mut file_backed = 0usize;

    for (index, clip) in clips.iter().enumerate() {
        let label = format!("clip {}", index + 1);
        let id = clip
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.trim().is_empty())
            .ok_or_else(|| format!("{label} has no id"))?;
        if !clip_ids.insert(id) {
            return Err(format!("{label} duplicates clip id `{id}`"));
        }

        let track = clip
            .get("track")
            .and_then(Value::as_str)
            .filter(|track| !track.trim().is_empty())
            .ok_or_else(|| format!("clip `{id}` has no track id"))?;
        if !track_ids.contains(track) {
            return Err(format!("clip `{id}` references missing track `{track}`"));
        }

        let start = clip
            .get("start")
            .and_then(Value::as_f64)
            .ok_or_else(|| format!("clip `{id}` has no numeric start"))?;
        let duration = clip
            .get("duration")
            .and_then(Value::as_f64)
            .ok_or_else(|| format!("clip `{id}` has no numeric duration"))?;
        if !start.is_finite() || start < 0.0 {
            return Err(format!("clip `{id}` has invalid start {start}"));
        }
        if !duration.is_finite() || duration <= 0.0 || !(start + duration).is_finite() {
            return Err(format!("clip `{id}` has invalid duration {duration}"));
        }

        let kind = clip.get("kind").and_then(Value::as_str).unwrap_or_default();
        let media_id = clip.get("media").and_then(Value::as_str);
        if matches!(kind, "video" | "audio" | "image") && media_id.is_none() {
            return Err(format!(
                "file-backed {kind} clip `{id}` has no media reference"
            ));
        }
        if let Some(media_id) = media_id {
            let (source, source_duration) = media_by_id
                .get(media_id)
                .copied()
                .ok_or_else(|| format!("clip `{id}` references missing media `{media_id}`"))?;
            if checked_sources.insert(source) && !std::path::Path::new(source).is_file() {
                return Err(format!(
                    "clip `{id}` media `{media_id}` source file is missing: {source}"
                ));
            }
            let source_start = clip
                .get("sourceStart")
                .and_then(Value::as_f64)
                .ok_or_else(|| format!("clip `{id}` has no numeric sourceStart"))?;
            let speed = clip.get("speed").and_then(Value::as_f64).unwrap_or(1.0);
            if !source_start.is_finite() || source_start < 0.0 {
                return Err(format!(
                    "clip `{id}` has invalid sourceStart {source_start}"
                ));
            }
            if !speed.is_finite() || speed <= 0.0 {
                return Err(format!("clip `{id}` has invalid playback speed {speed}"));
            }
            if let Some(source_duration) = source_duration
                && source_start + duration * speed > source_duration + 0.05
            {
                return Err(format!(
                    "clip `{id}` reads past media `{media_id}`: source end {:.3}s exceeds {:.3}s",
                    source_start + duration * speed,
                    source_duration
                ));
            }
            file_backed += 1;
        }
    }

    Ok(format!(
        "{} clips, {} tracks, {} file-backed clips; all referenced sources exist",
        clips.len(),
        tracks.len(),
        file_backed
    ))
}

/// Whether the canonical edit plan represents narration. It may be a
/// generated voiceover, an already-placed audio clip, or a plan whose
/// signal log explicitly records voice readings.
pub fn plan_has_voiceover(plan: &Value) -> bool {
    let generated = plan
        .pointer("/audio/voiceover")
        .is_some_and(|voiceover| !voiceover.is_null() && voiceover != &Value::Bool(false));
    let placed = plan
        .get("audioClipId")
        .and_then(Value::as_str)
        .is_some_and(|id| !id.trim().is_empty());
    let logged = plan
        .get("signalLog")
        .and_then(Value::as_array)
        .is_some_and(|entries| !entries.is_empty());
    generated || placed || logged
}

/// A narration edit is not complete if the saved timeline contains
/// only titles: it must carry the voiceover and at least one visual source.
/// The deeper timeline-integrity gate separately verifies every media id,
/// source path, trim and track reference.
pub fn timeline_content_gate(view: &Value) -> (GateStatus, String) {
    let Some(clips) = view.pointer("/timeline/clips").and_then(Value::as_array) else {
        return (
            GateStatus::Skipped,
            "timeline_read did not return clips for the voiceover/visual check".to_owned(),
        );
    };
    let has_voiceover = clips
        .iter()
        .any(|clip| clip.get("kind").and_then(Value::as_str) == Some("audio"));
    let has_visual = clips.iter().any(|clip| {
        matches!(
            clip.get("kind").and_then(Value::as_str),
            Some("video" | "image")
        )
    });
    let status = if has_voiceover && has_visual {
        GateStatus::Pass
    } else {
        GateStatus::Fail
    };
    (
        status,
        format!("saved timeline contains voiceover={has_voiceover}, visual={has_visual}"),
    )
}

/// Map the Director's accepted signal-log vocabulary to the confidence
/// family the voice profile actually returns. Discourse and emotion signals
/// are measured by their own tools and are deliberately not guessed here.
fn measured_voice_family(signal: &str) -> Option<&'static str> {
    // Formants are a distinct confidence family even though the catalogue
    // reading lives under the forensic namespace.
    if signal == "forensic.formantsHz" {
        return Some("formants");
    }
    let family = signal.split(['.', '[', '=']).next()?;
    Some(match family {
        // The arc is the one family not measured by the voice profile:
        // the emotion extract's own reply is its evidence, and the gate
        // reads it there. Without the arm the arc signal was skipped,
        // the log cited no measurable family, and the gate could never
        // pass no matter what the extract had measured.
        "arc" => "arc",
        "pause" | "speechRatio" => "pauses",
        "emphasisWords" | "rhythmLayers" | "prosody" => "prosody",
        "speechRate" => "speechRate",
        "words" => "wordConfidence",
        "language" => "language",
        "sentence" => "sentenceType",
        "entities" => "entities",
        "motifs" => "motifs",
        "fillers" => "fillers",
        "forensic" | "noiseFloor" => "forensic",
        "speaker" | "speakerChanges" => "speaker",
        "loudness" => "loudness",
        "formants" => "formants",
        _ => return None,
    })
}

/// Verify that voice-signal families claimed in the saved plan were
/// actually measured on at least one narration take. The plan validator
/// checks vocabulary and confidence shape; this independent gate checks
/// the claims against fresh profile replies instead of trusting a number
/// the Director wrote into its own signalLog.
fn signal_evidence_gate(
    plan: &Value,
    profiles: &[Value],
    emotion_arc: Option<&Value>,
) -> (GateStatus, String) {
    let entries = plan
        .get("signalLog")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    if entries.is_empty() {
        return (
            GateStatus::Fail,
            "the voiceover plan has no signalLog entries to verify".to_owned(),
        );
    }

    let mut measured = std::collections::HashMap::<&str, f64>::new();
    for profile in profiles {
        if profile.get("ok").and_then(Value::as_bool) != Some(true) {
            continue;
        }
        for row in profile
            .pointer("/signalConfidence/perSignal")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let (Some(family), Some(confidence)) = (
                row.get("signal").and_then(Value::as_str),
                row.get("confidence")
                    .and_then(Value::as_f64)
                    .filter(|value| (0.0..=1.0).contains(value)),
            ) {
                measured
                    .entry(family)
                    .and_modify(|best| *best = best.max(confidence))
                    .or_insert(confidence);
            }
        }
    }

    // The arc is measured by emotion.py, not inferred by the voice
    // profile. Its own extract reply is the evidence the voice profile
    // would carry if the arc were passed through at extract time.
    if emotion_arc.is_some_and(|reply| {
        reply.get("ok").and_then(Value::as_bool) == Some(true)
            && reply
                .pointer("/arc/arcShape")
                .and_then(Value::as_str)
                .is_some()
            && reply
                .pointer("/arc/arcScore")
                .and_then(Value::as_f64)
                .is_some()
    }) {
        measured.insert("arc", 0.8);
    }

    let mut claimed = std::collections::BTreeSet::new();
    let mut failures = Vec::new();
    // The Rust ears: a reading taken without the voice-signals binary
    // says so in its own `degradations` - the same field the reply's
    // `VoiceRead` parses and the runner's warning list carries - and
    // the run lost more than half its readings: every accent, the
    // duck's deepening, the tighten guards, the entity cards, while
    // the Python half still answered. The packaged app ships the
    // binary; a from-source build that lacks it still edits, but the
    // edit is a warned one, not an accepted one, and the gate names
    // the half that was read.
    let earless = profiles
        .iter()
        .filter(|profile| {
            profile.get("ok").and_then(Value::as_bool) == Some(true)
                && profile
                    .get("degradations")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .any(|degradation| {
                        degradation
                            .as_str()
                            .is_some_and(|said| said.contains("voice-signals binary absent"))
                    })
        })
        .count();
    if earless > 0 {
        failures.push(format!(
            "{earless} of {} take profile(s) were read without the voice-signals binary - \
             prosody, forensics, speakers and NER entities were absent from the reading; \
             build it with `cargo build -p voice-signals`",
            profiles.len()
        ));
    }
    for (index, entry) in entries.iter().enumerate() {
        let confidence = entry.get("confidence").and_then(Value::as_f64);
        for signal in entry
            .get("signals")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            let Some(family) = measured_voice_family(signal) else {
                continue;
            };
            claimed.insert(family);
            match measured.get(family).copied().filter(|value| *value > 0.0) {
                Some(actual) => {
                    if confidence
                        .is_some_and(|claimed_confidence| claimed_confidence > actual + 0.05)
                    {
                        failures.push(format!(
                            "entry {} claims confidence {:.2} above measured {} confidence {:.2}",
                            index + 1,
                            confidence.unwrap_or_default(),
                            family,
                            actual
                        ));
                    }
                }
                None => failures.push(format!(
                    "entry {} cites {}, but the voice profile did not measure {}",
                    index + 1,
                    signal,
                    family
                )),
            }
        }
    }

    if claimed.is_empty() {
        return (
            GateStatus::Fail,
            "the signalLog cites no independently measurable voice-signal family".to_owned(),
        );
    }
    if !failures.is_empty() {
        return (GateStatus::Fail, failures.join("; "));
    }
    (
        GateStatus::Pass,
        format!(
            "{} claimed voice-signal families verified against {} measured take profile(s): {}",
            claimed.len(),
            profiles
                .iter()
                .filter(|profile| profile.get("ok").and_then(Value::as_bool) == Some(true))
                .count(),
            claimed.into_iter().collect::<Vec<_>>().join(", ")
        ),
    )
}

/// Derive the acceptance gates from the tool calls a run actually made,
/// in the order the receipt lists them: the story plan's structure, the
/// narration signal evidence, the encoded file when an export was
/// requested, the saved timeline's integrity and content, and the final
/// craft score. A gate whose call never happened is recorded as skipped,
/// never silently passed, so an incomplete run stays visibly incomplete.
pub fn derive_gates(observed: &[(ToolCall, Value)]) -> Vec<GateRecord> {
    let last = |tool: &str| -> Option<&Value> {
        observed
            .iter()
            .rev()
            .find(|(call, _)| call.tool == tool)
            .map(|(_, reply)| reply)
    };
    let mut gates = Vec::new();

    // The story: a plan that passed the structural gate. creativeReady is
    // the DIRECTOR's bar - an unattended run cannot invent an audience or
    // a goal, so its honest answer is `false`, and a gate that demanded
    // it made every deterministic run's verdict Rejected no matter how
    // good the edit was. The readiness travels in the note; the gate
    // itself asks whether the plan's structure held.
    match last("plan_validate") {
        Some(reply) => {
            let valid = reply.get("valid").and_then(Value::as_bool).unwrap_or(false);
            let ready = reply
                .get("creativeReady")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let score = reply
                .get("craftScore")
                .or_else(|| reply.get("score"))
                .and_then(Value::as_f64)
                .map(|score| format!("{score}"))
                .unwrap_or_else(|| "unscored".to_owned());
            gates.push(GateRecord::new(
                "story",
                if valid {
                    GateStatus::Pass
                } else {
                    GateStatus::Fail
                },
                format!("plan_validate valid={valid} creativeReady={ready} craftScore={score}"),
                true,
            ));
        }
        None => gates.push(GateRecord::new(
            "story",
            GateStatus::Skipped,
            "the run never validated a plan",
            true,
        )),
    }

    // The fixed AUTO EDIT renders its own MP4, so a whole run's
    // encoded-file gates are required: the export stage's render, probes
    // and words-verify are exactly the evidence they read. A partial
    // program - a resume, a probe, a unit test's stages - may carry no
    // export, and for it the timeline gates remain the required ones.
    let has_export = observed.iter().any(|(call, _)| {
        matches!(
            call.tool.as_str(),
            "export_start" | "motion_probe" | "measure_loudness"
        )
    });

    let plan = observed
        .iter()
        .rev()
        .find(|(call, _)| call.tool == "plan_validate")
        .and_then(|(call, _)| call.arguments.get("plan"));
    let voiceover_required = plan.is_some_and(plan_has_voiceover);
    if voiceover_required {
        let profiles: Vec<Value> = observed
            .iter()
            .filter(|(call, _)| call.tool == "voice_signals")
            .map(|(_, reply)| reply.clone())
            .collect();
        let failed_profile = profiles
            .iter()
            .any(|profile| profile.get("ok").and_then(Value::as_bool) != Some(true));
        let (status, evidence) = if profiles.is_empty() || failed_profile {
            (
                GateStatus::Skipped,
                "one or more narration voice profiles could not be independently measured"
                    .to_owned(),
            )
        } else if let Some(plan) = plan {
            let emotion_arc = observed
                .iter()
                .rev()
                .find(|(call, reply)| {
                    call.tool == "emotion"
                        && reply.get("ok").and_then(Value::as_bool) == Some(true)
                        && reply
                            .pointer("/arc/arcShape")
                            .and_then(Value::as_str)
                            .is_some()
                })
                .map(|(_, reply)| reply);
            signal_evidence_gate(plan, &profiles, emotion_arc)
        } else {
            (
                GateStatus::Skipped,
                "the saved plan was not available for signal verification".to_owned(),
            )
        };
        gates.push(GateRecord::new("signal-evidence", status, evidence, true));
    }

    // A rendered file can prove its words; a timeline-only deliverable
    // cannot. Never turn the absence of a render into a false pass.
    let verification = observed
        .iter()
        .rev()
        .find(|(call, reply)| call.tool == "emotion" && reply.get("verdict").is_some())
        .map(|(_, reply)| reply);
    if has_export {
        match verification {
            Some(reply) => {
                let verdict = reply
                    .get("verdict")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                gates.push(GateRecord::new(
                    "words",
                    if verdict == "pass" {
                        GateStatus::Pass
                    } else {
                        GateStatus::Fail
                    },
                    format!("the export's words read back as verdict={verdict}"),
                    true,
                ));
            }
            None => gates.push(GateRecord::new(
                "words",
                GateStatus::Skipped,
                "the run never compared the export's words to the edit",
                true,
            )),
        }
    } else {
        gates.push(GateRecord::new(
            "words",
            GateStatus::Skipped,
            "no export was requested; the saved editable timeline is the deliverable",
            false,
        ));
    }

    // The mix: only an encoded export can be measured against the final
    // platform loudness target. The preview still receives an audio-aware
    // craft review, but is not misreported as a final encode measurement.
    if has_export {
        match last("measure_loudness") {
            Some(reply) => {
                let met = reply
                    .get("platformTargetMet")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                let integrated = reply
                    .get("integratedLufs")
                    .and_then(Value::as_f64)
                    .map(|lufs| format!("{lufs:.1} LUFS"))
                    .unwrap_or_else(|| "unread".to_owned());
                gates.push(GateRecord::new(
                    "audio",
                    if met {
                        GateStatus::Pass
                    } else {
                        GateStatus::Fail
                    },
                    format!("the mix measured {integrated}, platformTargetMet={met}"),
                    true,
                ));
            }
            None => gates.push(GateRecord::new(
                "audio",
                GateStatus::Skipped,
                "the export mix was never measured",
                true,
            )),
        }
        match last("motion_probe") {
            Some(reply) => {
                let has_probe = reply.get("probe").is_some();
                gates.push(GateRecord::new(
                    "export-integrity",
                    if has_probe {
                        GateStatus::Pass
                    } else {
                        GateStatus::Fail
                    },
                    if has_probe {
                        "the rendered file opened and reported its streams"
                    } else {
                        "the reader answered without a probe: the file is unreadable"
                    },
                    true,
                ));
            }
            None => gates.push(GateRecord::new(
                "export-integrity",
                GateStatus::Skipped,
                "the rendered file was never opened by the media reader",
                true,
            )),
        }
    } else {
        gates.push(GateRecord::new(
            "audio",
            GateStatus::Skipped,
            "no export was requested; final encoded loudness is not yet measurable",
            false,
        ));
        gates.push(GateRecord::new(
            "export-integrity",
            GateStatus::Skipped,
            "no export was requested; the saved timeline is the deliverable",
            false,
        ));
    }

    let timeline_view = last("timeline_read");
    let (timeline_status, timeline_evidence) = match timeline_view {
        Some(view) => match timeline_integrity(view) {
            Ok(evidence) => (GateStatus::Pass, evidence),
            Err(error) => (GateStatus::Fail, error),
        },
        None => (
            GateStatus::Skipped,
            "the run never read the saved timeline".to_owned(),
        ),
    };
    gates.push(GateRecord::new(
        "timeline-integrity",
        timeline_status,
        timeline_evidence,
        true,
    ));
    if voiceover_required {
        let (status, evidence) = timeline_view.map(timeline_content_gate).unwrap_or((
            GateStatus::Skipped,
            "the run never read the saved timeline's audio and visual clips".to_owned(),
        ));
        gates.push(GateRecord::new(
            "content-completeness",
            status,
            evidence,
            true,
        ));
    }

    // The picture: the final craft score after the last watch_render.
    // In timeline mode this is the final editable-project preview; in an
    // explicit render mode it is the post-export preview.
    let last_watch = observed
        .iter()
        .rposition(|(call, _)| call.tool == "watch_render");
    let last_critique = observed
        .iter()
        .rposition(|(call, _)| call.tool == "craft_critique")
        .filter(|at| Some(*at) > last_watch);
    match last_critique.and_then(|at| observed[at].1.get("overall")) {
        Some(score) => {
            let overall = score.as_f64();
            gates.push(GateRecord::new(
                "visual",
                match overall {
                    Some(overall) if overall >= 7.0 => GateStatus::Pass,
                    _ => GateStatus::Fail,
                },
                format!(
                    "craft_critique scored {}",
                    overall
                        .map(|overall| format!("{overall}"))
                        .unwrap_or_else(|| score.to_string())
                ),
                !has_export,
            ));
        }
        None => gates.push(GateRecord::new(
            "visual",
            GateStatus::Skipped,
            "no craft score was taken of the final timeline or export preview",
            !has_export,
        )),
    }

    // The lanes: two clips may not share the same stretch of track. A
    // timeline-ready AUTO EDIT requires this gate because an edit the user
    // cannot keep editing is not a finished deliverable.
    match last("collision_check") {
        Some(reply) => {
            let clean = reply.get("clean").and_then(Value::as_bool).unwrap_or(false);
            let count = reply.get("count").and_then(Value::as_u64).unwrap_or(0);
            gates.push(GateRecord::new(
                "collisions",
                if clean {
                    GateStatus::Pass
                } else {
                    GateStatus::Fail
                },
                format!("collision_check clean={clean} count={count}"),
                !has_export,
            ));
        }
        None => gates.push(GateRecord::new(
            "collisions",
            GateStatus::Skipped,
            "the run never checked the timeline for shared lanes",
            !has_export,
        )),
    }

    // The named caption tool is the Director's normal route. The
    // deterministic runner's custom caption composer is certified from
    // its StageRecord by derive_gates_with_stages below.
    if observed.iter().any(|(call, _)| call.tool == "captions_add") {
        gates.push(GateRecord::new(
            "captions",
            GateStatus::Pass,
            "captions_add answered",
            voiceover_required,
        ));
    } else if voiceover_required {
        gates.push(GateRecord::new(
            "captions",
            GateStatus::Skipped,
            "the Director plan requires captions but no captions_add call answered",
            true,
        ));
    }
    if observed.iter().any(|(call, _)| call.tool == "motion_bake") {
        gates.push(GateRecord::new(
            "motion",
            GateStatus::Pass,
            "motion_bake answered",
            false,
        ));
    }
    gates
}

/// Add evidence from the runner's stage ledger. Some built-in stages
/// intentionally use lower-level edit_apply batches rather than a named
/// MCP tool (notably the caption composer), so tool-name-only coverage
/// would incorrectly report that those features were never consumed.
pub fn derive_gates_with_stages(
    observed: &[(ToolCall, Value)],
    stages: &[StageRecord],
) -> Vec<GateRecord> {
    let mut gates = derive_gates(observed);
    if let Some(stage) = stages.iter().find(|stage| stage.stage == Stage::Captions) {
        gates.retain(|gate| gate.gate != "captions");
        let voiceover_required = observed
            .iter()
            .rev()
            .find(|(call, _)| call.tool == "plan_validate")
            .and_then(|(call, _)| call.arguments.get("plan"))
            .is_some_and(plan_has_voiceover);
        let (status, evidence) = match stage.outcome {
            StageOutcome::Completed | StageOutcome::Skipped if !stage.calls.is_empty() => (
                GateStatus::Pass,
                format!(
                    "the caption stage landed through {} successful edit call(s)",
                    stage.calls.len()
                ),
            ),
            StageOutcome::Completed | StageOutcome::Skipped => (
                if voiceover_required {
                    GateStatus::Fail
                } else {
                    GateStatus::Skipped
                },
                "the caption stage completed without placing caption edits".to_owned(),
            ),
            StageOutcome::Warned | StageOutcome::Failed => (
                GateStatus::Fail,
                stage
                    .failure
                    .clone()
                    .unwrap_or_else(|| "the caption stage did not finish cleanly".to_owned()),
            ),
            StageOutcome::NotReached => (
                GateStatus::Skipped,
                "the caption stage was not reached".to_owned(),
            ),
        };
        gates.push(GateRecord::new(
            "captions",
            status,
            evidence,
            voiceover_required,
        ));
    }
    // The motion gate's own evidence, from the stage ledger the runner
    // kept: "motion_bake answered" could not tell a graphics-rich cut
    // from a chapters-only one, and the receipt is where the difference
    // is meant to be readable. A stage that baked no cards says so in
    // its evidence - the gate stays informational (required=false), the
    // count makes it honest.
    if let Some(stage) = stages.iter().find(|stage| stage.stage == Stage::Motion) {
        gates.retain(|gate| gate.gate != "motion");
        let bakes = stage
            .calls
            .iter()
            .filter(|tool| tool.as_str() == "motion_bake")
            .count();
        let evidence = if bakes > 0 {
            format!("the motion stage baked {bakes} card(s) onto the timeline")
        } else {
            "the motion stage baked no cards: the run's graphic layer is captions and picture only"
                .to_owned()
        };
        gates.push(GateRecord::new("motion", GateStatus::Pass, evidence, false));
    }
    // The picture over the words: a narration span the timeline plays
    // with no picture over it is a voiceover over a black screen - the
    // flaw the verify stage's repair stretches a neighbouring shot
    // across, and the span no honest stretch could reach is named here,
    // span by span, rather than shipped silently. The narration spans
    // are the words-verify's own expected takes (the voiceover clips as
    // the edit placed them, in the export stage's coordinates) and the
    // picture is the final read-back's own clips, so the gate measures
    // the timeline the run actually saved - the repair's outcome, not
    // its intention. A run that named no narration spans, or read no
    // timeline back, is recorded as unmeasured: an unmeasured edit is
    // not a measured one.
    let expected_takes = observed
        .iter()
        .rev()
        .find(|(call, _)| {
            call.tool == "emotion"
                && call.arguments.get("action").and_then(Value::as_str) == Some("verify")
                && call.arguments.get("expectedTakes").is_some()
        })
        .and_then(|(call, _)| {
            call.arguments
                .get("expectedTakes")
                .and_then(Value::as_array)
        });
    if let Some(takes) = expected_takes {
        let view = observed
            .iter()
            .rev()
            .find(|(call, _)| call.tool == "timeline_read")
            .map(|(_, reply)| reply);
        let (status, evidence, required) = match view {
            Some(view) => {
                // The picture the final view shows over the words:
                // footage, stills, motion cards and shapes, the kinds
                // that put pixels on screen. Titles are not picture - a
                // caption over black is not coverage.
                let mut picture: Vec<(f64, f64)> = view
                    .pointer("/timeline/clips")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter(|clip| {
                        matches!(
                            clip["kind"].as_str(),
                            Some("video" | "image" | "motion" | "shape")
                        )
                    })
                    .filter_map(|clip| {
                        let start = clip["start"].as_f64()?;
                        let duration = clip["duration"].as_f64()?;
                        Some((start, start + duration))
                    })
                    .collect();
                picture.sort_by(|left, right| left.0.total_cmp(&right.0));
                // The holes, merged and named: the same 0.3 s floor the
                // program's own coverage repair keeps, so the two never
                // disagree over what a hole is.
                let mut measured = 0usize;
                let mut holes: Vec<(f64, f64)> = Vec::new();
                for row in takes {
                    let (Some(start), Some(source_in), Some(source_out)) = (
                        row.get("start").and_then(Value::as_f64),
                        row.get("sourceIn").and_then(Value::as_f64),
                        row.get("sourceOut").and_then(Value::as_f64),
                    ) else {
                        continue;
                    };
                    let speed = row.get("speed").and_then(Value::as_f64).unwrap_or(1.0);
                    if speed <= 0.0 || source_out <= source_in {
                        continue;
                    }
                    measured += 1;
                    let end = start + (source_out - source_in) / speed;
                    let mut cursor = start;
                    for (shown_from, shown_to) in &picture {
                        if *shown_to <= cursor {
                            continue;
                        }
                        if *shown_from >= end {
                            break;
                        }
                        if *shown_from > cursor {
                            holes.push((cursor, shown_from.min(end)));
                        }
                        cursor = cursor.max(shown_to.min(end));
                        if cursor >= end {
                            break;
                        }
                    }
                    if cursor < end {
                        holes.push((cursor, end));
                    }
                }
                holes.retain(|(from, to)| to - from > 0.3);
                holes.sort_by(|left, right| left.0.total_cmp(&right.0));
                let mut merged: Vec<(f64, f64)> = Vec::new();
                for (from, to) in holes {
                    match merged.last_mut() {
                        Some((_, until)) if *until + 1e-6 >= from => *until = (*until).max(to),
                        _ => merged.push((from, to)),
                    }
                }
                if merged.is_empty() && measured > 0 {
                    (
                        GateStatus::Pass,
                        format!(
                            "every narration span plays over picture \
                             ({measured} voiceover span(s) measured)"
                        ),
                        true,
                    )
                } else if measured == 0 {
                    // Nothing was measured: every `expectedTakes` row was
                    // malformed, or the array came in empty. A pass with
                    // "(0 spans measured)" is a gate that waved itself
                    // through - the comparison never ran, and the honest
                    // answer for a comparison that never ran is Skipped,
                    // not Pass. (The spine's own rows are always well
                    // formed; this is the door a foreign program's rows
                    // keep shut.)
                    (
                        GateStatus::Skipped,
                        "the words gate measured nothing: every expected \
                         voiceover span was unreadable"
                            .to_owned(),
                        false,
                    )
                } else {
                    (
                        GateStatus::Fail,
                        format!(
                            "narration {} plays over no picture",
                            merged
                                .iter()
                                .map(|(from, to)| format!("{from:.1}-{to:.1}s"))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ),
                        true,
                    )
                }
            }
            None => (
                GateStatus::Skipped,
                "the final timeline was never read back; picture coverage was not measured"
                    .to_owned(),
                false,
            ),
        };
        gates.push(GateRecord::new("coverage", status, evidence, required));
    }
    gates
}

/// The standing the gates earn: a failure rejects whatever else passed, a
/// required gate with no evidence leaves the run incomplete, and only a
/// fully answered set is accepted.
fn verdict_of(gates: &[GateRecord]) -> Verdict {
    if gates.iter().any(|gate| gate.status == GateStatus::Fail) {
        return Verdict::Rejected;
    }
    if gates
        .iter()
        .any(|gate| gate.required && gate.status == GateStatus::Skipped)
    {
        return Verdict::Incomplete;
    }
    Verdict::Accepted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stage_reports_the_time_it_spent() {
        let stage = StageRecord::completed(Stage::Captions, vec!["edit_apply".to_owned()])
            .with_elapsed(std::time::Duration::from_millis(1234));
        assert_eq!(stage.elapsed_ms, Some(1234));
        let wire = serde_json::to_value(&stage).expect("a stage serializes");
        assert_eq!(wire["elapsedMs"], 1234);

        let resumed = StageRecord::skipped(Stage::Transcribe);
        assert_eq!(resumed.elapsed_ms, Some(0));
        let never = StageRecord::completed(Stage::Export, Vec::new());
        assert_eq!(never.elapsed_ms, None);
    }

    fn gate(name: &str, status: GateStatus, required: bool) -> GateRecord {
        GateRecord::new(name, status, "measured", required)
    }

    #[test]
    fn a_failed_gate_rejects_the_run_whatever_else_passed() {
        let gates = vec![
            gate("story", GateStatus::Pass, true),
            gate("audio", GateStatus::Fail, true),
        ];
        let receipt = AcceptanceReceipt::new("/p", "/p/out.mp4", Vec::new(), gates, Vec::new());
        assert_eq!(receipt.verdict, Verdict::Rejected);
        assert!(receipt.summary().starts_with("rejected:"));
        assert!(receipt.summary().contains("audio"));
    }

    #[test]
    fn a_required_gate_nobody_measured_leaves_the_run_incomplete() {
        let gates = vec![
            gate("story", GateStatus::Pass, true),
            gate("export-integrity", GateStatus::Skipped, true),
        ];
        let receipt = AcceptanceReceipt::new("/p", "/p/out.mp4", Vec::new(), gates, Vec::new());
        assert_eq!(receipt.verdict, Verdict::Incomplete);
        assert!(!receipt.complete());
    }

    #[test]
    fn an_optional_gate_nobody_measured_does_not_block_acceptance() {
        let gates = vec![
            gate("story", GateStatus::Pass, true),
            gate("motion", GateStatus::Skipped, false),
        ];
        let receipt = AcceptanceReceipt::new("/p", "/p/out.mp4", Vec::new(), gates, Vec::new());
        assert_eq!(receipt.verdict, Verdict::Accepted);
        assert!(receipt.complete());
    }

    #[test]
    fn a_run_the_critic_could_not_see_is_accepted_when_the_required_gates_answered() {
        let call = |tool: &str| ToolCall {
            tool: tool.to_owned(),
            arguments: json!({}),
        };
        let observed = vec![
            (
                call("plan_validate"),
                json!({ "valid": true, "creativeReady": true, "score": 8.5 }),
            ),
            (call("emotion"), json!({ "verdict": "pass", "matched": 12 })),
            (
                call("measure_loudness"),
                json!({ "platformTargetMet": true, "integratedLufs": -14.1 }),
            ),
            (
                call("motion_probe"),
                json!({ "file": "/p/out.mp4", "probe": {} }),
            ),
            (
                call("timeline_read"),
                json!({
                    "timeline": {
                        "tracks": [{"id":"titles"}],
                        "clips": [{
                            "id":"title-1","kind":"text","track":"titles",
                            "start":0.0,"duration":2.0
                        }]
                    },
                    "media": []
                }),
            ),
        ];
        let gates = derive_gates(&observed);
        let receipt = AcceptanceReceipt::new("/p", "/p/out.mp4", Vec::new(), gates, Vec::new());
        assert_eq!(
            receipt.verdict,
            Verdict::Accepted,
            "the four required gates answered; a missing craft score is recorded, not a refusal"
        );
        let visual = receipt
            .gates
            .iter()
            .find(|gate| gate.gate == "visual")
            .expect("the visual gate is recorded");
        assert_eq!(visual.status, GateStatus::Skipped);
        assert!(!visual.required);
    }

    #[test]
    fn plan_voiceover_detection_covers_generated_placed_and_logged_voice() {
        assert!(plan_has_voiceover(&json!({
            "audio":{"voiceover":{"source":"tts"}}
        })));
        assert!(plan_has_voiceover(&json!({"audioClipId":"voice-1"})));
        assert!(plan_has_voiceover(&json!({
            "signalLog":[{"signals":["pause"],"confidence":0.7}]
        })));
        assert!(!plan_has_voiceover(&json!({
            "audio":{"voiceover":null},
            "audioClipId":"",
            "signalLog":[]
        })));
    }

    #[test]
    fn voiceover_timeline_requires_both_audio_and_visual_content() {
        let complete = json!({
            "timeline": {"clips": [
                {"kind":"audio","media":"voice"},
                {"kind":"video","media":"footage"},
                {"kind":"text"}
            ]}
        });
        let (status, evidence) = timeline_content_gate(&complete);
        assert_eq!(status, GateStatus::Pass);
        assert!(evidence.contains("voiceover=true, visual=true"));

        let title_only = json!({
            "timeline": {"clips": [{"kind":"text"}]}
        });
        let (status, evidence) = timeline_content_gate(&title_only);
        assert_eq!(status, GateStatus::Fail);
        assert!(evidence.contains("voiceover=false, visual=false"));

        let missing = json!({});
        let (status, _) = timeline_content_gate(&missing);
        assert_eq!(status, GateStatus::Skipped);
    }

    #[test]
    fn signal_evidence_gate_accepts_only_measured_profile_families() {
        let plan = json!({
            "signalLog": [
                {"signals":["pause.class=dead_air","words"],"confidence":0.7}
            ]
        });
        let profiles = [json!({
            "ok": true,
            "signalConfidence": {
                "perSignal": [
                    {"signal":"pauses","confidence":0.8},
                    {"signal":"wordConfidence","confidence":0.75}
                ]
            }
        })];
        let (status, evidence) = signal_evidence_gate(&plan, &profiles, None);
        assert_eq!(status, GateStatus::Pass);
        assert!(evidence.contains("2 claimed voice-signal families"));
    }

    #[test]
    fn signal_evidence_gate_rejects_unmeasured_or_inflated_confidence() {
        let plan = json!({
            "signalLog": [
                {"signals":["pause","words"],"confidence":0.95}
            ]
        });
        let profiles = [json!({
            "ok": true,
            "signalConfidence": {
                "perSignal": [
                    {"signal":"pauses","confidence":0.8}
                ]
            }
        })];
        let (status, evidence) = signal_evidence_gate(&plan, &profiles, None);
        assert_eq!(status, GateStatus::Fail);
        assert!(evidence.contains("did not measure wordConfidence"));
        assert!(evidence.contains("above measured pauses confidence"));
    }

    /// A reading taken without the voice-signals binary answers with the
    /// Python half and a note saying so: the receipt must not accept an
    /// edit whose accents, duck deepening, tighten guards and entity
    /// cards were silently absent, and the sentence names the fix.
    #[test]
    fn a_profile_read_without_the_rust_ears_is_a_rejected_signal_gate() {
        let plan = json!({
            "signalLog": [
                {"signals":["pause.class=dead_air","words"],"confidence":0.7}
            ]
        });
        let earless = json!({
            "ok": true,
            "status": "degraded",
            "degradations": [
                "voice-signals binary absent: prosody/forensics/speakers/NER missing"
            ],
            "notes": [],
            "signalConfidence": {
                "perSignal": [
                    {"signal":"pauses","confidence":0.8},
                    {"signal":"wordConfidence","confidence":0.75}
                ]
            }
        });
        // One halved reading among two whole ones is still a halved run.
        let whole = json!({
            "ok": true,
            "signalConfidence": {
                "perSignal": [
                    {"signal":"pauses","confidence":0.8},
                    {"signal":"prosody","confidence":0.7}
                ]
            }
        });
        let (status, evidence) = signal_evidence_gate(&plan, &[earless, whole.clone()], None);
        assert_eq!(status, GateStatus::Fail);
        assert!(
            evidence.contains("1 of 2 take profile(s) were read without the voice-signals binary"),
            "{evidence}"
        );
        assert!(
            evidence.contains("cargo build -p voice-signals"),
            "{evidence}"
        );
        // The same profiles with the degradation gone pass: the check
        // rides on the field the reading itself wrote, never on a guess.
        let healed = json!({
            "ok": true,
            "status": "ok",
            "degradations": [],
            "signalConfidence": {
                "perSignal": [
                    {"signal":"pauses","confidence":0.8},
                    {"signal":"wordConfidence","confidence":0.75}
                ]
            }
        });
        let (status, _) = signal_evidence_gate(&plan, &[healed, whole], None);
        assert_eq!(status, GateStatus::Pass);
    }

    #[test]
    fn arc_signal_requires_the_independent_emotion_extract() {
        let plan = json!({
            "signalLog": [{"signals":["arc"],"confidence":0.7}]
        });
        let profiles = [json!({
            "ok": true,
            "signalConfidence": {
                "perSignal": [{"signal":"arc","confidence":0.0}]
            }
        })];
        let emotion = json!({
            "ok": true,
            "arc": {"arcShape":"rise","arcScore":8.2}
        });
        let (status, evidence) = signal_evidence_gate(&plan, &profiles, Some(&emotion));
        assert_eq!(status, GateStatus::Pass);
        assert!(evidence.contains("arc"));

        let (status, evidence) = signal_evidence_gate(&plan, &profiles, None);
        assert_eq!(status, GateStatus::Fail);
        assert!(evidence.contains("did not measure arc"));
    }

    #[test]
    fn signal_evidence_gate_rejects_empty_logs_and_unrated_families() {
        let empty = json!({"signalLog":[]});
        let (status, evidence) = signal_evidence_gate(&empty, &[], None);
        assert_eq!(status, GateStatus::Fail);
        assert!(evidence.contains("no signalLog entries"));

        let plan = json!({
            "signalLog": [{"signals":["speaker"],"confidence":0.7}]
        });
        let profiles = [json!({
            "ok": true,
            "signalConfidence": {
                "perSignal": [{"signal":"speaker","confidence":0.0}]
            }
        })];
        let (status, evidence) = signal_evidence_gate(&plan, &profiles, None);
        assert_eq!(status, GateStatus::Fail);
        assert!(evidence.contains("did not measure speaker"));
    }

    #[test]
    fn signal_family_aliases_match_the_voice_profile_confidence_keys() {
        assert_eq!(
            measured_voice_family("pause.class=dead_air"),
            Some("pauses")
        );
        assert_eq!(measured_voice_family("words"), Some("wordConfidence"));
        assert_eq!(measured_voice_family("sentence.type"), Some("sentenceType"));
        assert_eq!(measured_voice_family("speechRatio"), Some("pauses"));
        assert_eq!(
            measured_voice_family("loudness.truePeakDbfs"),
            Some("loudness")
        );
        assert_eq!(
            measured_voice_family("prosody.emphasisWords"),
            Some("prosody")
        );
        assert_eq!(
            measured_voice_family("forensic.formantsHz"),
            Some("formants")
        );
        assert_eq!(measured_voice_family("noiseFloor.snr_db"), Some("forensic"));
        assert_eq!(measured_voice_family("speakerChanges"), Some("speaker"));
        assert_eq!(measured_voice_family("speechActs"), None);
    }

    #[test]
    fn caption_stage_edits_are_counted_even_when_they_use_edit_apply() {
        let call = |tool: &str, arguments: Value| ToolCall {
            tool: tool.to_owned(),
            arguments,
        };
        let observed = vec![
            (
                call(
                    "plan_validate",
                    json!({
                        "plan": {
                            "audio": {"voiceover": true},
                            "signalLog": [{"signals":["pause"],"confidence":0.5}]
                        }
                    }),
                ),
                json!({"valid":true,"creativeReady":true}),
            ),
            (
                call("voice_signals", json!({"audio":"/voice.wav"})),
                json!({
                    "ok":true,
                    "signalConfidence":{"perSignal":[
                        {"signal":"pauses","confidence":0.7}
                    ]}
                }),
            ),
        ];
        let completed = [StageRecord::completed(
            Stage::Captions,
            vec!["edit_apply".to_owned()],
        )];
        let gates = derive_gates_with_stages(&observed, &completed);
        let captions = gates.iter().find(|gate| gate.gate == "captions").unwrap();
        assert_eq!(captions.status, GateStatus::Pass);
        assert!(captions.required);

        let empty = [StageRecord::completed(Stage::Captions, Vec::new())];
        let gates = derive_gates_with_stages(&observed, &empty);
        let captions = gates.iter().find(|gate| gate.gate == "captions").unwrap();
        assert_eq!(captions.status, GateStatus::Fail);
        assert!(captions.required);
    }

    #[test]
    fn a_timeline_ready_run_can_be_accepted_without_an_export() {
        let call = |tool: &str, arguments: Value| ToolCall {
            tool: tool.to_owned(),
            arguments,
        };
        let observed = vec![
            (
                call("plan_validate", json!({ "plan": { "signalLog": [] } })),
                json!({ "valid": true, "creativeReady": true }),
            ),
            (
                call("timeline_read", json!({ "path": "/p" })),
                json!({
                    "timeline": {
                        "tracks": [{"id":"titles"}],
                        "clips": [{
                            "id":"title-1","kind":"text","track":"titles",
                            "start":0.0,"duration":2.0
                        }]
                    },
                    "media": []
                }),
            ),
            (
                call("collision_check", json!({ "path": "/p" })),
                json!({ "clean": true, "count": 0 }),
            ),
            (
                call("watch_render", json!({ "project": "/p", "audio": true })),
                json!({ "pngPath": "/p/preview.png" }),
            ),
            (
                call("craft_critique", json!({ "project": "/p" })),
                json!({ "overall": 8.1 }),
            ),
        ];
        let gates = derive_gates(&observed);
        let receipt = AcceptanceReceipt::new("/p", "timeline", Vec::new(), gates, Vec::new());
        assert_eq!(receipt.verdict, Verdict::Accepted);
        for name in ["story", "timeline-integrity", "collisions", "visual"] {
            assert_eq!(
                receipt
                    .gates
                    .iter()
                    .find(|gate| gate.gate == name)
                    .unwrap()
                    .status,
                GateStatus::Pass,
                "{name} must pass for timeline delivery"
            );
        }
        for name in ["words", "audio", "export-integrity"] {
            assert_eq!(
                receipt
                    .gates
                    .iter()
                    .find(|gate| gate.gate == name)
                    .unwrap()
                    .status,
                GateStatus::Skipped,
                "{name} is honestly skipped without an export"
            );
            assert!(
                !receipt
                    .gates
                    .iter()
                    .find(|gate| gate.gate == name)
                    .unwrap()
                    .required
            );
        }
    }

    #[test]
    fn an_optional_gate_that_failed_still_rejects_the_run() {
        let call = |tool: &str| ToolCall {
            tool: tool.to_owned(),
            arguments: json!({}),
        };
        let observed = vec![
            (
                call("plan_validate"),
                json!({ "valid": true, "creativeReady": true }),
            ),
            (call("emotion"), json!({ "verdict": "pass" })),
            (
                call("measure_loudness"),
                json!({ "platformTargetMet": true }),
            ),
            (call("motion_probe"), json!({ "probe": {} })),
            (call("craft_critique"), json!({ "overall": 6.0 })),
        ];
        let gates = derive_gates(&observed);
        let receipt = AcceptanceReceipt::new("/p", "/p/out.mp4", Vec::new(), gates, Vec::new());
        assert_eq!(
            receipt.verdict,
            Verdict::Rejected,
            "optional means not required to run, not that a measured failure is ignored"
        );
    }

    #[test]
    fn coverage_is_read_from_the_tools_that_answered_not_from_intent() {
        let stages = vec![
            StageRecord::completed(
                Stage::Transcribe,
                vec!["transcribe".to_owned(), "analysis_wait".to_owned()],
            ),
            StageRecord::completed(Stage::Gather, vec!["stock_search".to_owned()]),
            // A stage that planned to bake motion and never got there.
            StageRecord {
                stage: Stage::Motion,
                outcome: StageOutcome::Warned,
                calls: Vec::new(),
                failure: Some("motion bake refused".to_owned()),
                elapsed_ms: None,
            },
        ];
        let receipt = AcceptanceReceipt::new("/p", "/p/out.mp4", stages, Vec::new(), Vec::new());
        let consumed = |capability: Capability| {
            receipt
                .capabilities
                .iter()
                .find(|record| record.capability == capability)
                .is_some_and(|record| record.consumed)
        };
        assert!(consumed(Capability::Measurement));
        assert!(consumed(Capability::Footage));
        assert!(!consumed(Capability::Motion));
        assert_eq!(
            receipt
                .unreached()
                .iter()
                .map(|record| record.capability)
                .collect::<Vec<_>>(),
            vec![
                Capability::Planning,
                Capability::Motion,
                Capability::Captions,
                Capability::Music,
                Capability::Sfx,
                Capability::Grade,
                Capability::Review,
                Capability::Delivery,
            ]
        );
    }

    #[test]
    fn analysis_wait_is_attributed_to_the_stage_that_owns_the_job() {
        let preflight = [StageRecord::completed(
            Stage::Preflight,
            vec!["analysis_wait".to_owned()],
        )];
        let receipt =
            AcceptanceReceipt::new("/p", "timeline", preflight.to_vec(), Vec::new(), Vec::new());
        let measurement = receipt
            .capabilities
            .iter()
            .find(|record| record.capability == Capability::Measurement)
            .expect("measurement capability is listed");
        assert!(!measurement.consumed);

        let transcription = [StageRecord::completed(
            Stage::Transcribe,
            vec!["analysis_wait".to_owned()],
        )];
        let receipt = AcceptanceReceipt::new(
            "/p",
            "timeline",
            transcription.to_vec(),
            Vec::new(),
            Vec::new(),
        );
        let measurement = receipt
            .capabilities
            .iter()
            .find(|record| record.capability == Capability::Measurement)
            .expect("measurement capability is listed");
        assert!(measurement.consumed);
        assert_eq!(measurement.tools, vec!["analysis_wait".to_owned()]);
    }

    #[test]
    fn caption_stage_edit_batches_consume_caption_capability() {
        let stages = vec![StageRecord::completed(
            Stage::Captions,
            vec!["edit_apply".to_owned()],
        )];
        let receipt = AcceptanceReceipt::new("/p", "timeline", stages, Vec::new(), Vec::new());
        let captions = receipt
            .capabilities
            .iter()
            .find(|record| record.capability == Capability::Captions)
            .expect("caption capability is listed");
        assert!(captions.consumed);
        assert_eq!(captions.tools, vec!["edit_apply".to_owned()]);
    }

    #[test]
    fn saving_and_reading_the_project_consumes_delivery_capability() {
        let stages = vec![StageRecord::completed(
            Stage::TimelineReady,
            vec!["project_save".to_owned(), "timeline_read".to_owned()],
        )];
        let receipt = AcceptanceReceipt::new("/p", "timeline", stages, Vec::new(), Vec::new());
        let delivery = receipt
            .capabilities
            .iter()
            .find(|record| record.capability == Capability::Delivery)
            .expect("delivery capability is listed");
        assert!(delivery.consumed);
        assert!(delivery.tools.contains(&"project_save".to_owned()));
        assert!(delivery.tools.contains(&"timeline_read".to_owned()));
    }

    #[test]
    fn an_editing_operation_is_not_a_capability() {
        // clip_add places a clip; it decides nothing, so it claims no
        // area - otherwise every run would look fully covered.
        assert_eq!(Capability::of_tool("clip_add"), None);
        assert_eq!(Capability::of_tool("edit_apply"), None);
        assert_eq!(
            Capability::of_tool("stock_contact_sheet"),
            Some(Capability::Footage)
        );
        assert_eq!(
            Capability::of_tool("craft_critique"),
            Some(Capability::Review)
        );
    }

    #[test]
    fn a_gate_can_only_pass_on_evidence_the_run_produced() {
        let gates = derive_gates(&[]);
        // Nothing measured: every required dimension is skipped, never a
        // pass the run did not earn.
        for name in ["story", "timeline-integrity"] {
            let gate = gates
                .iter()
                .find(|gate| gate.gate == name)
                .expect("every required gate is listed");
            assert_eq!(gate.status, GateStatus::Skipped, "{name} was not measured");
            assert!(gate.required);
        }
        for name in ["words", "audio", "export-integrity"] {
            let gate = gates
                .iter()
                .find(|gate| gate.gate == name)
                .expect("the optional export gate is listed");
            assert_eq!(gate.status, GateStatus::Skipped, "{name} was not measured");
            assert!(!gate.required);
        }
        // The final visual review is required when the timeline itself is
        // the deliverable: no MP4 is needed, but the open edit must be seen.
        let visual = gates
            .iter()
            .find(|gate| gate.gate == "visual")
            .expect("the visual gate is listed");
        assert_eq!(visual.status, GateStatus::Skipped);
        assert!(visual.required);
        let receipt = AcceptanceReceipt::new("/p", "/p/out.mp4", Vec::new(), gates, Vec::new());
        assert_eq!(receipt.verdict, Verdict::Incomplete);
    }

    #[test]
    fn a_high_craft_score_cannot_hide_a_broken_file_or_a_failed_mix() {
        let call = |tool: &str| ToolCall {
            tool: tool.to_owned(),
            arguments: json!({}),
        };
        let observed = vec![
            (
                call("plan_validate"),
                json!({ "valid": true, "creativeReady": true, "score": 8.5 }),
            ),
            (call("emotion"), json!({ "verdict": "pass", "matched": 12 })),
            (
                call("measure_loudness"),
                json!({ "platformTargetMet": false, "integratedLufs": -22.4 }),
            ),
            // The reader answered without a probe: the file is unreadable.
            (call("motion_probe"), json!({ "file": "/p/out.mp4" })),
            (call("craft_critique"), json!({ "overall": 9.2 })),
        ];
        let gates = derive_gates(&observed);
        let receipt = AcceptanceReceipt::new("/p", "/p/out.mp4", Vec::new(), gates, Vec::new());
        assert_eq!(receipt.verdict, Verdict::Rejected);
        let failed: Vec<&str> = receipt
            .gates
            .iter()
            .filter(|gate| gate.status == GateStatus::Fail)
            .map(|gate| gate.gate.as_str())
            .collect();
        assert!(failed.contains(&"audio"));
        assert!(failed.contains(&"export-integrity"));
        // The craft score itself passed - and still did not save the run.
        assert_eq!(
            receipt
                .gates
                .iter()
                .find(|gate| gate.gate == "visual")
                .map(|gate| gate.status),
            Some(GateStatus::Pass)
        );
    }

    /// The seal a spoken run writes is the one asset whose rights the
    /// run itself authored: the receipt vouches for the voice it
    /// synthesised - the sha256 the seal pinned, the licence the policy
    /// spelled, and the commercial verdict that licence's own words
    /// decide.
    #[test]
    fn the_sealed_voice_is_an_asset_the_run_vouches_for() {
        let observed = vec![(
            ToolCall {
                tool: "sense_captions".to_owned(),
                arguments: json!({
                    "action": "seal_voice",
                    "audio": "/edits/Reel/audio/speech-x.wav",
                    "policy": {
                        "allowedUses": ["editing in this project"],
                        "license": "Apache-2.0 (Kokoro TTS)",
                        "syntheticVoiceDisclosure": true,
                    },
                }),
            },
            json!({
                "tool": "seal_voice",
                "sealed": true,
                "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
                "bytes": 12345,
                "policy": {
                    "allowedUses": ["editing in this project"],
                    "license": "Apache-2.0 (Kokoro TTS)",
                    "syntheticVoiceDisclosure": true,
                },
            }),
        )];
        let assets = provenance_of(&observed);
        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0].provider, "voice");
        assert_eq!(
            assets[0].id,
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            assets[0].license.as_deref(),
            Some("Apache-2.0 (Kokoro TTS)")
        );
        assert_eq!(assets[0].commercial_ok, Some(true));
    }

    /// A digest proves which bytes were sealed; it does not grant rights.
    /// Unknown, defaulted, or absent policy terms must remain unknown in
    /// the receipt so the publishing gate cannot mistake integrity for
    /// commercial permission.
    #[test]
    fn an_unknown_or_missing_voice_license_is_not_commercial_permission() {
        let policies = [
            Some(json!({ "license": "unspecified" })),
            Some(json!({ "license": "MPL-2.0" })),
            None,
        ];
        for policy in policies {
            let mut reply = json!({
                "tool": "seal_voice",
                "sealed": true,
                "sha256": "0123456789abcdef",
                "bytes": 12345,
            });
            if let Some(policy) = policy {
                reply["policy"] = policy;
            }
            let observed = vec![(
                ToolCall {
                    tool: "sense_captions".to_owned(),
                    arguments: json!({
                        "action": "seal_voice",
                        "audio": "/edits/Reel/audio/speech-x.wav",
                    }),
                },
                reply,
            )];
            let assets = provenance_of(&observed);
            assert_eq!(assets.len(), 1);
            assert_eq!(assets[0].provider, "voice");
            assert_eq!(assets[0].commercial_ok, None);
            let receipt = AcceptanceReceipt::new(
                "/edits/Reel",
                "/edits/Reel/export/reel.mp4",
                Vec::new(),
                Vec::new(),
                Vec::new(),
            )
            .with_assets(assets);
            assert_eq!(receipt.unlicensed().len(), 1);
        }
    }

    /// The kept bed's measured descriptor is the measurement under the
    /// shelf's claim: an offline fingerprint recorded as what the mix
    /// actually carries, never mistaken for a licence.
    #[test]
    fn the_bed_s_measured_descriptor_is_recorded_without_inventing_a_licence() {
        let observed = vec![(
            ToolCall {
                tool: "sense_audio_repair".to_owned(),
                arguments: json!({
                    "action": "identify_music",
                    "audio": "/edits/Reel/bgm/freepd-abc123.mp3",
                }),
            },
            json!({
                "tool": "identify_music",
                "tempo": { "bpm": 96, "strength": 0.7 },
                "key": { "tonic": "C", "mode": "minor", "confidence": 0.6 },
                "moodTags": ["moody", "cinematic"],
                "libraryQuery": "96 bpm C minor moody cinematic",
            }),
        )];
        let assets = provenance_of(&observed);
        assert_eq!(assets.len(), 1);
        assert_eq!(assets[0].provider, "music-measured");
        assert_eq!(assets[0].id, "96 bpm C minor moody cinematic");
        assert_eq!(assets[0].license, None);
        assert_eq!(assets[0].commercial_ok, None);
    }

    #[test]
    fn provenance_records_the_licence_a_shelf_gave_and_admits_the_one_it_did_not() {
        let call = |tool: &str, arguments: Value| ToolCall {
            tool: tool.to_owned(),
            arguments,
        };
        let observed = vec![
            (
                call(
                    "stock_import",
                    json!({
                        "provider": "pexels",
                        "id": "2499611",
                        "url": "https://x/y.mp4",
                        "author": "Grizzly Bear Films"
                    }),
                ),
                json!({
                    "mediaIds": ["m1"],
                    "license": "Pexels License",
                    "author": "Grizzly Bear Films"
                }),
            ),
            (
                call("openvid_import", json!({ "ids": [820338756299i64] })),
                json!({ "mediaIds": ["m2"] }),
            ),
            (
                call("sounds_add", json!({ "id": "impact-glass-heavy" })),
                json!({ "license": "CC0-1.0" }),
            ),
        ];
        let assets = provenance_of(&observed);
        assert_eq!(assets.len(), 3);
        let pexels = &assets[0];
        assert_eq!(pexels.provider, "pexels");
        assert_eq!(pexels.license.as_deref(), Some("Pexels License"));
        assert_eq!(pexels.commercial_ok, Some(true));
        // The credit the licence asks to keep: the import's own reply
        // names the author the document now holds.
        assert_eq!(pexels.author.as_deref(), Some("Grizzly Bear Films"));
        // OpenVid carries no per-clip record, and the manifest says so
        // rather than assuming the clip is clean.
        let openvid = &assets[1];
        assert_eq!(openvid.provider, "openvid");
        assert_eq!(openvid.license, None);
        assert_eq!(openvid.commercial_ok, None);
        let receipt =
            AcceptanceReceipt::new("/p", "/p/out.mp4", Vec::new(), Vec::new(), Vec::new())
                .with_assets(assets);
        assert_eq!(receipt.unlicensed().len(), 1);
        assert!(receipt.summary().contains("unrecorded rights"));
    }

    #[test]
    fn a_beds_licence_rides_the_search_that_chose_it() {
        // bgm_import's reply carries media ids and a view, never a
        // licence: the licence was spelled by the search reply that
        // chose the track. A bed imported without a search on the
        // record is an asset with unrecorded rights, not a laundering
        // of whatever the reply happened to omit.
        let call = |tool: &str, arguments: Value| ToolCall {
            tool: tool.to_owned(),
            arguments,
        };
        let observed = vec![
            (
                call("bgm_search", json!({ "query": "city night pulse" })),
                json!({ "tracks": [
                    { "id": "freepd-123", "artist": "Kevin MacLeod",
                      "license": "CC0-1.0" },
                    { "id": "lofi-9", "artist": "Moby",
                      "license": "MobyGratis-NonCommercial" },
                ] }),
            ),
            (
                call("bgm_import", json!({ "path": "/p", "ids": ["freepd-123"] })),
                json!({ "mediaIds": ["m-bed"], "view": {} }),
            ),
            (
                // The Lo-Fi shelf's track was on the same page: its
                // non-commercial terms are read, not laundered.
                call("bgm_import", json!({ "path": "/p", "ids": ["lofi-9"] })),
                json!({ "mediaIds": ["m-other"], "view": {} }),
            ),
            (
                // A bed nobody searched for: the honest absent record.
                call("bgm_import", json!({ "path": "/p", "ids": ["mystery-1"] })),
                json!({ "mediaIds": ["m-mystery"], "view": {} }),
            ),
        ];
        let assets = provenance_of(&observed);
        assert_eq!(assets.len(), 3);
        assert_eq!(assets[0].provider, "bgm");
        assert_eq!(assets[0].id, "freepd-123");
        assert_eq!(assets[0].license.as_deref(), Some("CC0-1.0"));
        assert_eq!(assets[0].author.as_deref(), Some("Kevin MacLeod"));
        assert_eq!(assets[0].commercial_ok, Some(true));
        // The Lo-Fi shelf's terms are real and non-commercial: the
        // record says so instead of vouching for a bed it never read.
        assert_eq!(assets[1].id, "lofi-9");
        assert_eq!(
            assets[1].license.as_deref(),
            Some("MobyGratis-NonCommercial")
        );
        assert_eq!(assets[1].commercial_ok, Some(false));
        // And the one the record never saw: unknown, and unknown is not
        // permission.
        assert_eq!(assets[2].id, "mystery-1");
        assert_eq!(assets[2].license, None);
        assert_eq!(assets[2].commercial_ok, None);
    }

    #[test]
    fn the_receipt_crosses_as_json_with_its_schema_and_verdict() {
        let receipt = AcceptanceReceipt::new(
            "/p",
            "/p/out.mp4",
            vec![StageRecord::skipped(Stage::Transcribe)],
            vec![gate("story", GateStatus::Pass, true)],
            vec!["music bgm_search: the shelf is empty".to_owned()],
        );
        let wire = receipt.to_json();
        assert_eq!(wire["schema"], SCHEMA);
        assert_eq!(wire["verdict"], "accepted");
        assert_eq!(wire["stages"][0]["outcome"], "skipped");
        assert_eq!(wire["capabilities"].as_array().unwrap().len(), 10);
        assert_eq!(wire["warnings"][0], "music bgm_search: the shelf is empty");
        let back: AcceptanceReceipt =
            serde_json::from_value(wire).expect("a receipt reads back from JSON");
        assert_eq!(back, receipt);
    }
}
