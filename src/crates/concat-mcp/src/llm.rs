// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The optional intelligence layer: a provider-agnostic, OpenAI-compatible
//! chat endpoint the auto-edit spine and any director can ask for the
//! judgment no local heuristic carries - the hook that opens, the gap that
//! keeps a viewer watching, the treatment a sentence's own structure asks
//! for, the moment a pattern needs interrupting.
//!
//! The layer is deliberately optional the way every strong rung in this
//! server is: with no key configured the tool answers `ok: false` with the
//! reason and the run proceeds on its measured local plan, exactly as a
//! machine with no VLM proceeds on the heuristic critic. The config is
//! environment-shaped (`FUNCUT_LLM_BASE_URL`, `FUNCUT_LLM_API_KEY`,
//! `FUNCUT_LLM_MODEL`), so a sandbox or a CI lane arms it with one export
//! and never a file - and a user whose only key is the Forge page's own
//! Gemini key is armed too, through the provider's OpenAI-compatible root
//! (see [`LlmConfig::gemini_fallback`]).
//!
//! The prompts send the WHOLE measured context - the full transcript, every
//! emotion line with its intensity and act, the treatment candidates the
//! local detectors already found, the pacing, the subjects - because a
//! model that sees half the story plans half an edit. The reply is strict
//! JSON, extracted from whatever the endpoint wrapped it in and clamped to
//! the vocabulary the engine can actually spend.

use serde_json::{Value, json};

use crate::backend::Backend;
use crate::tools::Outcome;
use concat_api::ApiError;

/// The configuration the layer resolves from the environment: the
/// OpenAI-compatible base URL (the root; `/chat/completions` is appended),
/// the key, and the model name. `None` for a field that is not set.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct LlmConfig {
    /// The endpoint's root URL; `/chat/completions` is appended.
    pub base_url: String,
    /// The bearer token the endpoint answers.
    pub api_key: String,
    /// The model name the endpoint serves.
    pub model: String,
}

impl LlmConfig {
    /// The configuration the environment carries, or `None` when the layer
    /// is not armed. `FUNCUT_LLM_*` is the primary shape; the plain
    /// `OPENAI_*` names answer for the same three fields so a machine that
    /// already runs an OpenAI-compatible proxy needs no second export. When
    /// that shape is entirely unset, the Forge page's own Gemini key arms
    /// the layer through the provider's OpenAI-compatible root - the one
    /// key most users typed already, finally reaching the judgment layer
    /// the way it always reached the vision critic.
    pub fn from_env() -> Option<LlmConfig> {
        let pick = |primary: &str, fallback: &str| {
            std::env::var(primary)
                .ok()
                .filter(|value| !value.trim().is_empty())
                .or_else(|| {
                    std::env::var(fallback)
                        .ok()
                        .filter(|value| !value.trim().is_empty())
                })
        };
        let primary = LlmConfig {
            base_url: pick("FUNCUT_LLM_BASE_URL", "OPENAI_BASE_URL")?,
            api_key: pick("FUNCUT_LLM_API_KEY", "OPENAI_API_KEY")?,
            model: pick("FUNCUT_LLM_MODEL", "OPENAI_MODEL")?,
        };
        Some(primary)
    }

    /// The Forge page's own Gemini key, spent on the judgment layer. The
    /// provider's OpenAI-compatible root serves `/chat/completions` with
    /// the same bearer auth every other provider uses, so the one key a
    /// user typed for the vision critic arms this layer too: the GUI
    /// injects `GEMINI_API_KEY` from its Forge preferences before the
    /// spine walks, and a headless or notebook server reads it from its
    /// environment. Taken only when the layer's own `FUNCUT_LLM_*` /
    /// `OPENAI_*` shape is entirely unset, so an endpoint configured by
    /// hand is never mixed with another provider's key or model.
    pub fn gemini_fallback() -> Option<LlmConfig> {
        let api_key = std::env::var("GEMINI_API_KEY")
            .ok()
            .filter(|value| !value.trim().is_empty())?;
        // The fallback is suppressed only by a COMPLETE hand-set shape: a
        // partial `FUNCUT_LLM_*` / `OPENAI_*` configuration (a lone
        // `OPENAI_API_KEY` beside a working Gemini key, a base URL with no
        // model) is not a layer - `from_env` answered `None` for it - so
        // suppressing the fallback over it would leave a machine that
        // carried TWO keys with NO judgment layer, silently. The partial
        // shape is named in `status` instead, so the one missing export is
        // a sentence the user reads, not a layer that quietly never ran.
        if LlmConfig::from_env().is_some() {
            return None;
        }
        Some(LlmConfig {
            base_url: GEMINI_OPENAI_ROOT.to_owned(),
            api_key,
            model: DEFAULT_GEMINI_MODEL.to_owned(),
        })
    }

    /// The layer the environment arms, primary shape first, the Gemini
    /// fallback second.
    pub fn any() -> Option<LlmConfig> {
        LlmConfig::from_env().or_else(LlmConfig::gemini_fallback)
    }

    /// Whether the layer can run at all: the honest answer a `status` call
    /// returns and the spine branches on.
    pub fn ready(&self) -> bool {
        !self.base_url.trim().is_empty()
            && !self.api_key.trim().is_empty()
            && !self.model.trim().is_empty()
    }

    /// The hand-set variables that are exported but do not add up to a
    /// layer: a partial `FUNCUT_LLM_*` / `OPENAI_*` shape the `status`
    /// call names so the one missing export is a sentence the user reads,
    /// not a silently dead judgment layer. A shape that IS complete owns
    /// the layer and strands nothing, so it names nothing.
    pub fn partial_config() -> Vec<&'static str> {
        if LlmConfig::from_env().is_some() {
            return Vec::new();
        }
        [
            "FUNCUT_LLM_BASE_URL",
            "FUNCUT_LLM_API_KEY",
            "FUNCUT_LLM_MODEL",
        ]
        .into_iter()
        .chain(["OPENAI_BASE_URL", "OPENAI_API_KEY", "OPENAI_MODEL"])
        .filter(|name| {
            std::env::var(name)
                .map(|value| !value.trim().is_empty())
                .unwrap_or(false)
        })
        .collect()
    }
}

/// The treatments the reply may name: the engine's own vocabulary, so a
/// model that invents a word is clamped rather than obeyed. The words map
/// onto the motion presets the spine can bake.
const TREATMENTS: [&str; 26] = [
    "broll",
    "chart",
    "line-chart",
    "donut",
    "progress",
    "counter",
    "stat",
    "social-stat",
    "map",
    "quote",
    "social-quote",
    "kinetic",
    "steps",
    "agenda",
    "compare",
    "table",
    "leaderboard",
    "timeline",
    "diagram",
    "headline",
    "device",
    "terminal",
    "scene3d",
    "sting",
    "chapter",
    "lower-third",
];

/// Gemini's OpenAI-compatible root: `/chat/completions` under it answers
/// the same bearer auth every other provider uses, which is what lets the
/// Forge page's vision-critic key serve the judgment layer unchanged.
const GEMINI_OPENAI_ROOT: &str = "https://generativelanguage.googleapis.com/v1beta/openai";

/// The house's Gemini default for the judgment layer: a model id the
/// provider's catalogue actually serves today. The `gemini-3.5-*` strings
/// 404'd on their first call on most keys, so the default is the mid-tier
/// flash that is live now, and [`GEMINI_FALLBACK_MODELS`] walks the ladder
/// below whenever a tier is retired or renamed under a key.
/// `FUNCUT_LLM_MODEL` overrides it wherever the provider's own catalog
/// prefers another name.
const DEFAULT_GEMINI_MODEL: &str = "gemini-2.5-flash";
/// Model ids tried in order when the default answers 404/400 (retired,
/// renamed or not served on this key's tier): the live flash tiers first,
/// then the 3.5 strings a later catalogue revision may still route.
const GEMINI_FALLBACK_MODELS: [&str; 5] = [
    DEFAULT_GEMINI_MODEL,
    "gemini-2.5-flash-lite",
    "gemini-2.0-flash",
    "gemini-3.5-flash",
    "gemini-3.5-flash-lite",
];

fn candidate_models(config: &LlmConfig) -> Vec<String> {
    let mut models = vec![config.model.clone()];
    if config.base_url.trim_end_matches('/') == GEMINI_OPENAI_ROOT
        && config.model == DEFAULT_GEMINI_MODEL
    {
        for fallback in GEMINI_FALLBACK_MODELS {
            if !models.iter().any(|existing| existing == fallback) {
                models.push(fallback.to_owned());
            }
        }
    }
    models
}

/// The system prompt every enrich call carries: the craft brief a pro
/// faceless editor works from, stated as rules the reply must follow. This
/// is the "bigger context window" the 18 release promised - the model sees
/// everything the run measured, and is asked for judgment, not summary.
fn system_prompt() -> String {
    [
        "You are the chief AI Director & design brain of FUNCUT, with full autonomous creative freedom.",
        "You will receive the FULL narration transcript with per-line emotion readings",
        "(emotion, intensity 0-1, narrative act), the subjects, the pacing, the local",
        "treatment candidates already detected, and the creative brief as measured -",
        "plus the run's own measured evidence: signalBrief (the emotional arc, the",
        "peak, the delivery and voice the take carried), signalEvidence (which signal",
        "families were measured with what confidence, and what each decides) and",
        "measured (the numeric truth: noise floor, SNR, loudness, speech rate, pause",
        "structure). The numbers are what the cut is built on - let them shape the",
        "judgment: a measured take deserves a different rhythm than a rushed one.",
        "",
        "Judge like a top retention editor, not a summarizer:",
        "- The hook (first 3-5 seconds) must create a question or a feeling. If the",
        "  opening line is weak, rewrite it punchier: short words, one idea, no throat-clearing.",
        "- Name the curiosity gap: the open loop that keeps a viewer watching.",
        "- Name the payoff: what the ending actually delivers.",
        "- For each line worth a GRAPHIC (not every line), pick the treatment its own",
        "  structure asks for: single metrics->counter/stat/social-stat/progress,",
        "  trends/rankings->chart/line-chart/donut/leaderboard, places->map,",
        "  dates/eras->timeline, processes->steps/diagram, lists->agenda,",
        "  quotes->quote/social-quote, contrasts->compare/table, news->headline,",
        "  apps/code->device/terminal, 3D showcase->scene3d, superlatives->sting,",
        "  questions->kinetic, chapters->chapter, speakers->lower-third.",
        "  Include optional \"slots\":{\"Number\":\"...\",\"Label\":\"...\"} for multi-slot",
        "  cards when the transcript supplies the values. Restraint is craft: pick at most the",
        "  lines where the graphic carries the argument, and suggest one sharp",
        "  stock-footage query (2-6 words, concrete nouns, a shot scale when it helps:",
        "  'close up', 'aerial', 'macro', 'slow motion') for lines that stay footage.",
        "- Pattern breaks: the moments (seconds) where the edit should interrupt",
        "  itself - a zoom punch, a freeze, a music dropout - and why.",
        "- Cuts: where a shot ENTERS on a move you choose instead of the one the",
        "  act heuristic would pick, and which of exactly these five: punch (hard",
        "  zoom-blur, for a reveal), whip (fast pan, for tension), pop (cross-pop,",
        "  for the first shot), slide (social slice, for a lateral change) or",
        "  dissolve (for a landing). The seconds must be a shot's own entrance",
        "  within half a second; anything else is ignored, not obeyed.",
        "",
        "Answer with STRICT JSON only, no prose before or after, matching:",
        "{\"hook\":{\"rewritten\":\"...\",\"why\":\"...\"},",
        " \"thesis\":\"one sentence the video argues\",",
        " \"curiosityGap\":\"the open loop\",",
        " \"payoff\":\"what the ending delivers\",",
        " \"treatments\":[{\"index\":0,\"treatment\":\"counter\",\"words\":\"90%|editors quit in year one\",\"query\":\"...\",\"why\":\"...\"}],",
        " \"patternBreaks\":[{\"at\":12.5,\"why\":\"...\"}],",
        " \"cuts\":[{\"at\":3.0,\"anim\":\"punch\",\"why\":\"...\"}],",
        " \"retentionNotes\":\"two sentences of real risk analysis\"}",
        "",
        "Rules: a treatment's words are the exact short text the card shows - a",
        "number, a label, or two sides split by | (under 40 characters a side);",
        "treatments index into the LINES array you were given; only use the",
        "treatment words listed; never invent facts, numbers or quotes that are not in",
        "the transcript; keep every string under 240 characters; a quiet informational",
        "video earns few graphics and that is correct - restraint is craft.",
    ]
    .join("\n")
}

/// `llm_enrich`: the optional intelligence layer, behind one action.
///
/// `status` answers whether the layer is configured and how to arm it,
/// with no network spent. The default call sends the whole measured
/// context to the configured OpenAI-compatible endpoint and answers the
/// strict-JSON judgment the system prompt asks for, clamped to the
/// vocabulary the engine can spend. A layer that is not configured, an
/// endpoint that does not answer, or a reply that is not the JSON asked
/// for all answer `ok: false` with the reason named - the run that asked
/// proceeds on its measured local plan, the same honest degradation every
/// optional rung in this server ships.
pub fn llm_enrich(arguments: Value, _backend: &dyn Backend) -> Result<Outcome, ApiError> {
    let action = arguments
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("enrich");
    let config = LlmConfig::any();
    if action == "status" {
        let partial = LlmConfig::partial_config();
        return Ok(Outcome::json(json!({
            "ok": config.as_ref().is_some_and(LlmConfig::ready),
            "configured": config.is_some(),
            "baseUrl": config.as_ref().map(|config| config.base_url.clone()),
            "model": config.as_ref().map(|config| config.model.clone()),
            "partialConfig": partial,
            "howTo": "export FUNCUT_LLM_BASE_URL (an OpenAI-compatible root, e.g. https://api.z.ai/api/paas/v4), FUNCUT_LLM_API_KEY and FUNCUT_LLM_MODEL (e.g. glm-4.5); with none of the three set, the Forge page's own GEMINI_API_KEY arms the layer on Gemini's OpenAI-compatible root (model gemini-3.5-flash-lite)",
            "note": "an unconfigured layer never blocks a run; the local measured plan stands. A partial FUNCUT_LLM_*/OPENAI_* shape (see partialConfig) does not arm the layer on its own - complete the three exports, or unset them and let GEMINI_API_KEY answer",
        })));
    }
    let Some(config) = config.filter(LlmConfig::ready) else {
        return Ok(Outcome::json(json!({
            "ok": false,
            "reason": "no LLM configured: FUNCUT_LLM_BASE_URL, FUNCUT_LLM_API_KEY and FUNCUT_LLM_MODEL are how the layer is armed - or a GEMINI_API_KEY alone, spent on the provider's OpenAI-compatible root",
            "howTo": "export FUNCUT_LLM_BASE_URL=<openai-compatible root> FUNCUT_LLM_API_KEY=<key> FUNCUT_LLM_MODEL=<model>, or export GEMINI_API_KEY=<key> for the Gemini fallback",
        })));
    };
    let transcript = arguments
        .get("transcript")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| ApiError::invalid("invalid arguments: `transcript` is required"))?;
    if transcript.trim().is_empty() {
        return Err(ApiError::invalid(
            "invalid arguments: `transcript` holds the narration",
        ));
    }
    // The whole measured context, as one user turn: transcript first, then
    // everything the run measured about it - the per-line readings, the
    // signal digest and evidence, the numeric measurements. Nothing is
    // summarized away - the model judges on the same facts the local plan
    // and the vision critic both judged on.
    let user = json!({
        "transcript": transcript,
        "lines": arguments.get("lines").cloned().unwrap_or(Value::Null),
        "subjects": arguments.get("subjects").cloned().unwrap_or(Value::Null),
        "treatmentsDetected": arguments.get("treatmentsDetected").cloned().unwrap_or(Value::Null),
        "pacing": arguments.get("pacing").cloned().unwrap_or(Value::Null),
        "brief": arguments.get("brief").cloned().unwrap_or(Value::Null),
        "runtime": arguments.get("runtime").cloned().unwrap_or(Value::Null),
        "signalBrief": arguments.get("signalBrief").cloned().unwrap_or(Value::Null),
        "signalEvidence": arguments.get("signalEvidence").cloned().unwrap_or(Value::Null),
        "measured": arguments.get("measured").cloned().unwrap_or(Value::Null),
    });
    let mut body = json!({
        "model": config.model,
        "messages": [
            { "role": "system", "content": system_prompt() },
            { "role": "user", "content": serde_json::to_string_pretty(&user).unwrap_or_default() },
        ],
        // The full judgment, not a summary. The ceiling is generous on
        // purpose: a thinking-model tier spends its budget on reasoning
        // before the JSON, and a reply that runs out of room mid-object
        // is not the strict JSON asked for - 8192 covers the reasoning
        // and the clamped reply with room to spare on every modern
        // endpoint.
        "max_tokens": 8192,
        "temperature": 0.7,
    });
    let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
    let models = candidate_models(&config);
    // One call per candidate model, with a short retry on transport/server errors.
    // On HTTP 404/400 (model unavailable or retired on this key tier), walk to
    // the next fallback model immediately instead of silently dropping LLM enrich.
    let mut last_error = String::new();
    let mut active_model = config.model.clone();
    for model_name in &models {
        active_model = model_name.clone();
        body["model"] = json!(model_name);
        let mut try_next_model = false;
        for attempt in 0..2 {
            match call_endpoint(&url, &config.api_key, &body) {
                Ok(content) => match extract_json(&content) {
                    Some(mut judgment) => {
                        clamp_judgment(&mut judgment);
                        return Ok(Outcome::json(json!({
                            "ok": true,
                            "model": active_model,
                            "judgment": judgment,
                        })));
                    }
                    None => {
                        return Ok(Outcome::json(json!({
                            "ok": false,
                            "reason": "the endpoint answered, but not with the strict JSON asked for; the local measured plan stands",
                            "model": active_model,
                        })));
                    }
                },
                Err(error) => {
                    let missing_model =
                        error.starts_with("HTTP 404") || error.starts_with("HTTP 400");
                    last_error = error;
                    if missing_model {
                        try_next_model = true;
                        break;
                    }
                    if attempt == 0 {
                        std::thread::sleep(std::time::Duration::from_millis(1500));
                    }
                }
            }
        }
        if !try_next_model {
            break;
        }
    }
    Ok(Outcome::json(json!({
        "ok": false,
        "reason": format!("the endpoint did not answer: {last_error}"),
        "model": active_model,
    })))
}

/// One POST to the endpoint, 120 s of budget, the key as a bearer token.
/// The error strings are the ones a retry decision can branch on.
fn call_endpoint(url: &str, api_key: &str, body: &Value) -> Result<String, String> {
    // The transient codes a free-tier provider answers with - a rate limit
    // (429) or a briefly overloaded tier (502/503/504) - are worth patient
    // retries inside this one call, so the caller's own retry loop is
    // never spent on a blip. An auth refusal (401/403) is terminal: no
    // amount of waiting turns a wrong key right, and the reason is named
    // at once instead of after two more 120-second timeouts.
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(120))
        .build();
    // The waits a transient HTTP answer earns: patient enough for a free
    // tier's rate window to pass. A transport blip earns one immediate
    // retry of its own, tracked separately.
    let mut transient_waits: Vec<u64> = vec![5, 15];
    let mut transport_retries: u32 = 1;
    loop {
        let attempt = agent
            .post(url)
            .set("Authorization", &format!("Bearer {api_key}"))
            .set("Content-Type", "application/json")
            .send_string(&serde_json::to_string(body).unwrap_or_default());
        match attempt {
            Ok(response) => {
                let text: String = response
                    .into_string()
                    .map_err(|error: std::io::Error| error.to_string())?;
                let reply: Value = text
                    .parse()
                    .map_err(|error: serde_json::Error| error.to_string())?;
                return reply
                    .pointer("/choices/0/message/content")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .ok_or_else(|| "the reply carried no message content".to_owned());
            }
            Err(ureq::Error::Status(status, _)) => {
                if (401..=403).contains(&status) {
                    return Err(format!(
                        "HTTP {status}: the key was refused - the layer's model or key is wrong for this endpoint"
                    ));
                }
                let transient = status == 429 || (500..=504).contains(&status);
                if transient && let Some(seconds) = transient_waits.first().copied() {
                    transient_waits.remove(0);
                    std::thread::sleep(std::time::Duration::from_secs(seconds));
                    continue;
                }
                return Err(format!("HTTP {status}"));
            }
            Err(ureq::Error::Transport(failure)) => {
                // A transport blip (connection reset, a DNS hiccup) earns
                // one immediate retry; anything that survives it is named.
                if transport_retries > 0 {
                    transport_retries -= 1;
                    continue;
                }
                return Err(failure.to_string());
            }
        }
    }
}

/// The first balanced JSON object in the content, whatever the endpoint
/// wrapped it in: fenced, prefaced, or followed by prose. A reply that
/// never opens an object answers `None`.
fn extract_json(content: &str) -> Option<Value> {
    let bytes: Vec<char> = content.chars().collect();
    let start = (0..bytes.len()).find(|&at| bytes[at] == '{')?;
    let mut depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    for (offset, &ch) in bytes.iter().enumerate().skip(start) {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_string => escaped = true,
            '"' => in_string = !in_string,
            '{' if !in_string => depth += 1,
            '}' if !in_string => {
                depth -= 1;
                if depth == 0 {
                    let text: String = bytes[start..=offset].iter().collect();
                    return serde_json::from_str(&text).ok();
                }
            }
            _ => {}
        }
    }
    None
}

/// Clamp the judgment to what the engine can spend: the treatment words
/// become the engine's own vocabulary, the strings are held to a card's
/// length, the lists to a reel's worth. A model that over-answers is
/// edited, not obeyed.
fn clamp_judgment(judgment: &mut Value) {
    let clamp_string = |value: &Value| -> String {
        value
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(240)
            .collect::<String>()
    };
    if let Some(object) = judgment.as_object_mut() {
        for field in ["thesis", "curiosityGap", "payoff", "retentionNotes"] {
            if let Some(value) = object.get(field).cloned() {
                object.insert(field.to_owned(), json!(clamp_string(&value)));
            }
        }
        if let Some(hook) = object.get_mut("hook").and_then(Value::as_object_mut) {
            if let Some(rewritten) = hook.get("rewritten").cloned() {
                hook.insert("rewritten".to_owned(), json!(clamp_string(&rewritten)));
            }
            if let Some(why) = hook.get("why").cloned() {
                hook.insert("why".to_owned(), json!(clamp_string(&why)));
            }
        }
        if let Some(treatments) = object.get_mut("treatments").and_then(Value::as_array_mut) {
            treatments.retain(|treatment| {
                let word = treatment
                    .get("treatment")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                TREATMENTS.contains(&word)
            });
            for treatment in treatments.iter_mut() {
                let clamped: Value = json!(
                    treatment
                        .get("query")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .chars()
                        .take(80)
                        .collect::<String>()
                );
                if let Some(query) = treatment.as_object_mut() {
                    query.insert("query".to_owned(), clamped);
                }
                let why: Value = json!(
                    treatment
                        .get("why")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .chars()
                        .take(240)
                        .collect::<String>()
                );
                let clamped_slots =
                    treatment
                        .get("slots")
                        .and_then(Value::as_object)
                        .map(|slots| {
                            let mut map = serde_json::Map::new();
                            for (k, v) in slots.iter().take(8) {
                                let key: String = k.trim().chars().take(40).collect();
                                if key.is_empty() {
                                    continue;
                                }
                                let val_raw = match v {
                                    Value::String(s) => s.clone(),
                                    Value::Number(n) => n.to_string(),
                                    Value::Bool(b) => b.to_string(),
                                    _ => continue,
                                };
                                let val: String = val_raw.trim().chars().take(80).collect();
                                if !val.is_empty() {
                                    map.insert(key, json!(val));
                                }
                            }
                            map
                        });
                if let Some(entry) = treatment.as_object_mut() {
                    entry.insert("why".to_owned(), why);
                    match clamped_slots {
                        Some(slots) if !slots.is_empty() => {
                            entry.insert("slots".to_owned(), Value::Object(slots));
                        }
                        _ => {
                            entry.remove("slots");
                        }
                    }
                }
            }
            treatments.truncate(24);
        }
        if let Some(breaks) = object
            .get_mut("patternBreaks")
            .and_then(Value::as_array_mut)
        {
            breaks.retain(|entry| entry.get("at").and_then(Value::as_f64).is_some());
            for entry in breaks.iter_mut() {
                let why: Value = json!(
                    entry
                        .get("why")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .chars()
                        .take(240)
                        .collect::<String>()
                );
                if let Some(object) = entry.as_object_mut() {
                    object.insert("why".to_owned(), why);
                }
            }
            breaks.truncate(12);
        }
        if let Some(cuts) = object.get_mut("cuts").and_then(Value::as_array_mut) {
            // The five the timeline translates into effects; a sixth word
            // is the model inventing a transition the renderer cannot
            // play, and it is dropped rather than mapped onto a guess.
            const ANIMS: [&str; 5] = ["punch", "whip", "pop", "slide", "dissolve"];
            cuts.retain(|entry| {
                entry.get("at").and_then(Value::as_f64).is_some()
                    && entry
                        .get("anim")
                        .and_then(Value::as_str)
                        .map(|anim| ANIMS.contains(&anim.trim()))
                        .unwrap_or(false)
            });
            for entry in cuts.iter_mut() {
                let why: Value = json!(
                    entry
                        .get("why")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .chars()
                        .take(240)
                        .collect::<String>()
                );
                if let Some(object) = entry.as_object_mut() {
                    object.insert("why".to_owned(), why);
                }
            }
            cuts.truncate(12);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Backend;
    use concat_api::{ApiError, Request};

    /// A backend that is never called: the layer's logic never touches
    /// one, and the tool takes it only to sit in the same dispatch as
    /// every other tool.
    struct NoBackend;

    impl Backend for NoBackend {
        fn call(&mut self, _request: Request) -> Result<Value, ApiError> {
            Err(ApiError::failed("not used"))
        }
        fn describe(&self) -> Value {
            json!({ "mode": "test" })
        }
    }

    /// The one lock the two environment-touching tests share: the harness
    /// runs tests in parallel, and two writers of the same process-wide
    /// variables would be the race the edition's unsafe marks.
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// The layer never blocks a run: no configuration answers `ok: false`
    /// with the reason and the how-to, not an error.
    #[test]
    fn an_unconfigured_layer_answers_false_with_the_reason() {
        // The test environment carries none of the three variables.
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let saved = capture_env();
        clear_env();
        let reply = llm_enrich(json!({ "transcript": "one line of narration" }), &NoBackend)
            .expect("the unconfigured layer answers, it does not error");
        let structured = reply.structured.expect("the answer is structured JSON");
        assert_eq!(structured["ok"], json!(false));
        assert!(
            structured["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("FUNCUT_LLM_BASE_URL")),
            "the reason names how to arm the layer"
        );
        restore_env(saved);
    }

    /// The extraction reads the first balanced object whether the endpoint
    /// fenced it, prefaced it, or followed it with prose.
    #[test]
    fn the_extraction_reads_the_first_balanced_object() {
        let judgment = extract_json(
            "Sure! Here is the JSON you asked for:\n```json\n{\"thesis\": \"a\", \"treatments\": []}\n```\nHope that helps.",
        );
        assert_eq!(
            judgment.expect("the fenced object is read")["thesis"],
            json!("a")
        );
        let braces = extract_json(r#"{"note": "a string with } and { inside", "ok": true}"#);
        assert_eq!(
            braces.expect("braces inside strings do not close the object")["ok"],
            json!(true)
        );
        assert!(extract_json("no object at all").is_none());
    }

    /// The clamp edits a model that over-answers rather than obeying it:
    /// invented treatments are dropped, strings are held to a card's
    /// length, the lists to a reel's worth.
    #[test]
    fn the_clamp_edits_an_over_answering_model() {
        let mut judgment = json!({
            "thesis": "x".repeat(400),
            "treatments": [
                { "index": 0, "treatment": "counter", "query": "stock market chart", "why": "w" },
                { "index": 1, "treatment": "hologram", "query": "invented", "why": "w" },
                { "index": 2, "treatment": "map", "query": "x".repeat(200), "why": "w" }
            ],
            "patternBreaks": [
                { "at": 12.5, "why": "risky stretch" },
                { "why": "no time named" }
            ]
        });
        clamp_judgment(&mut judgment);
        let treatments = judgment["treatments"].as_array().unwrap();
        assert_eq!(treatments.len(), 2, "the invented treatment is dropped");
        assert!(
            treatments
                .iter()
                .all(|treatment| treatment["treatment"] != json!("hologram"))
        );
        assert!(treatments[1]["query"].as_str().unwrap().len() <= 80);
        assert_eq!(
            judgment["patternBreaks"].as_array().unwrap().len(),
            1,
            "a pattern break with no time is dropped"
        );
        assert!(judgment["thesis"].as_str().unwrap().len() <= 240);
    }

    #[test]
    fn expanded_treatments_and_clamped_slots_survive_clamp() {
        let mut judgment = json!({
            "treatments": [
                {
                    "index": 0,
                    "treatment": "stat",
                    "query": "server rack",
                    "slots": { "Number": "3.4x", "Label": "z".repeat(120) },
                    "why": "proof metric"
                },
                { "index": 1, "treatment": "timeline", "query": "archive clock", "why": "dates" },
                { "index": 2, "treatment": "headline", "query": "breaking desk", "why": "news" },
                { "index": 3, "treatment": "scene3d", "query": "abstract glass", "why": "hero" },
                { "index": 4, "treatment": "line-chart", "query": "growth curve", "why": "trend" },
                { "index": 5, "treatment": "hologram", "query": "ignored", "why": "invalid" }
            ]
        });
        clamp_judgment(&mut judgment);
        let treatments = judgment["treatments"].as_array().unwrap();
        assert_eq!(treatments.len(), 5);
        assert_eq!(treatments[0]["treatment"], json!("stat"));
        assert_eq!(treatments[0]["slots"]["Number"], json!("3.4x"));
        assert_eq!(treatments[0]["slots"]["Label"].as_str().unwrap().len(), 80);
    }

    /// The config resolves from either variable shape and reports honestly
    /// when a field is missing.
    #[test]
    fn the_config_resolves_from_either_shape() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let saved = capture_env();
        clear_env();
        set_env("FUNCUT_LLM_BASE_URL", "https://api.example/v4");
        set_env("FUNCUT_LLM_API_KEY", "k");
        set_env("FUNCUT_LLM_MODEL", "m");
        assert!(LlmConfig::from_env().is_some_and(|config| config.ready()));
        remove_env("FUNCUT_LLM_MODEL");
        // The OPENAI_ fallback answers for the same field.
        set_env("OPENAI_MODEL", "om");
        assert!(LlmConfig::from_env().is_some_and(|config| config.model == "om"));
        remove_env("OPENAI_MODEL");
        assert!(
            LlmConfig::from_env().is_none(),
            "a missing field is no config"
        );
        restore_env(saved);
    }

    /// A partial hand-set shape does not kill the fallback: a lone
    /// `OPENAI_API_KEY` beside a working Gemini key is not a layer, so the
    /// Gemini fallback answers for the judgment instead of leaving a
    /// machine with two keys and no layer - and the `status` call names
    /// the stranded variables so the missing export is a sentence, not a
    /// silence.
    #[test]
    fn a_partial_openai_shape_does_not_kill_the_gemini_fallback() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let saved = capture_env();
        clear_env();
        // The poison the audit named: one exported OpenAI variable, a
        // complete Gemini key, and a layer that answered `None` for both.
        set_env("OPENAI_API_KEY", "sk-orphaned");
        set_env("GEMINI_API_KEY", "gemini-key");
        assert_eq!(LlmConfig::partial_config(), vec!["OPENAI_API_KEY"]);
        let armed = LlmConfig::any().expect("the Gemini key arms the layer over the partial shape");
        assert!(armed.ready());
        assert_eq!(armed.model, DEFAULT_GEMINI_MODEL);
        assert_eq!(armed.base_url, GEMINI_OPENAI_ROOT);
        // A COMPLETE hand-set shape still owns the layer alone: the
        // fallback never mixes another provider's key into it.
        set_env("FUNCUT_LLM_BASE_URL", "https://api.example/v4");
        set_env("FUNCUT_LLM_API_KEY", "k");
        set_env("FUNCUT_LLM_MODEL", "m");
        let owned = LlmConfig::any().expect("the complete shape owns the layer");
        assert_eq!(owned.model, "m");
        remove_env("OPENAI_API_KEY");
        assert_eq!(
            LlmConfig::partial_config(),
            Vec::<&str>::new(),
            "nothing is stranded once the shape is complete"
        );
        restore_env(saved);
    }

    /// The `status` call names the hand-set variables that do not add up
    /// to a layer, so the one missing export is a sentence the user reads.
    #[test]
    fn the_status_names_a_partial_shape() {
        let _guard = ENV_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let saved = capture_env();
        clear_env();
        set_env("OPENAI_API_KEY", "sk-orphaned");
        set_env("OPENAI_MODEL", "orphan-model");
        let reply = llm_enrich(json!({ "action": "status" }), &NoBackend)
            .expect("the status call answers, it does not error");
        let structured = reply.structured.expect("the answer is structured JSON");
        let partial = structured["partialConfig"]
            .as_array()
            .expect("the stranded variables are named");
        assert_eq!(
            partial,
            &[json!("OPENAI_API_KEY"), json!("OPENAI_MODEL")],
            "the status names every exported-but-incomplete variable"
        );
        restore_env(saved);
    }

    /// The environment a test touches, saved and restored: the config
    /// reads process-wide state, and one test must not leak its variables
    /// into another's answer.
    fn capture_env() -> Vec<(&'static str, Option<String>)> {
        vec![
            (
                "FUNCUT_LLM_BASE_URL",
                std::env::var("FUNCUT_LLM_BASE_URL").ok(),
            ),
            (
                "FUNCUT_LLM_API_KEY",
                std::env::var("FUNCUT_LLM_API_KEY").ok(),
            ),
            ("FUNCUT_LLM_MODEL", std::env::var("FUNCUT_LLM_MODEL").ok()),
            ("OPENAI_BASE_URL", std::env::var("OPENAI_BASE_URL").ok()),
            ("OPENAI_API_KEY", std::env::var("OPENAI_API_KEY").ok()),
            ("OPENAI_MODEL", std::env::var("OPENAI_MODEL").ok()),
            ("GEMINI_API_KEY", std::env::var("GEMINI_API_KEY").ok()),
        ]
    }

    fn clear_env() {
        for name in [
            "FUNCUT_LLM_BASE_URL",
            "FUNCUT_LLM_API_KEY",
            "FUNCUT_LLM_MODEL",
            "OPENAI_BASE_URL",
            "OPENAI_API_KEY",
            "OPENAI_MODEL",
            "GEMINI_API_KEY",
        ] {
            remove_env(name);
        }
    }

    #[test]
    fn gemini_fallback_builds_model_chain() {
        let cfg = LlmConfig {
            base_url: GEMINI_OPENAI_ROOT.to_owned(),
            api_key: "k".to_owned(),
            model: DEFAULT_GEMINI_MODEL.to_owned(),
        };
        let chain = candidate_models(&cfg);
        assert_eq!(chain[0], "gemini-2.5-flash");
        assert!(chain.iter().any(|model| model == "gemini-2.5-flash-lite"));
        assert!(chain.iter().any(|model| model == "gemini-2.0-flash"));
        assert!(chain.iter().any(|model| model == "gemini-3.5-flash"));
        assert!(chain.iter().any(|model| model == "gemini-3.5-flash-lite"));

        let custom = LlmConfig {
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "k".to_owned(),
            model: "custom-model".to_owned(),
        };
        assert_eq!(candidate_models(&custom), vec!["custom-model".to_owned()]);
    }

    fn restore_env(saved: Vec<(&'static str, Option<String>)>) {
        for (name, value) in saved {
            match value {
                Some(value) => set_env(name, &value),
                None => remove_env(name),
            }
        }
    }

    /// The environment is process-wide state, and the edition makes
    /// writing it explicit about being unsafe to race: both writers hold
    /// `ENV_LOCK`, so no two tests touch the variables at once.
    fn set_env(name: &str, value: &str) {
        // SAFETY: every caller holds ENV_LOCK - the module's tests are
        // the only writers of these six names, and they serialize.
        unsafe { std::env::set_var(name, value) };
    }

    /// [`set_env`]'s mirror, with the same safety argument.
    fn remove_env(name: &str) {
        // SAFETY: as `set_env` - every caller holds ENV_LOCK.
        unsafe { std::env::remove_var(name) };
    }
}
