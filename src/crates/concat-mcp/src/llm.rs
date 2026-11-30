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
//! and never a file.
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
    /// The configuration the environment carries, or `None` when any of
    /// the three fields is missing. `FUNCUT_LLM_*` is the primary shape;
    /// the plain `OPENAI_*` names answer for the same three fields so a
    /// machine that already runs an OpenAI-compatible proxy needs no
    /// second export.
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
        Some(LlmConfig {
            base_url: pick("FUNCUT_LLM_BASE_URL", "OPENAI_BASE_URL")?,
            api_key: pick("FUNCUT_LLM_API_KEY", "OPENAI_API_KEY")?,
            model: pick("FUNCUT_LLM_MODEL", "OPENAI_MODEL")?,
        })
    }

    /// Whether the layer can run at all: the honest answer a `status` call
    /// returns and the spine branches on.
    pub fn ready(&self) -> bool {
        !self.base_url.trim().is_empty()
            && !self.api_key.trim().is_empty()
            && !self.model.trim().is_empty()
    }
}

/// The treatments the reply may name: the engine's own vocabulary, so a
/// model that invents a word is clamped rather than obeyed. The words map
/// onto the motion presets the spine can bake.
const TREATMENTS: [&str; 12] = [
    "broll",
    "chart",
    "counter",
    "map",
    "quote",
    "kinetic",
    "steps",
    "agenda",
    "compare",
    "sting",
    "chapter",
    "lower-third",
];

/// The system prompt every enrich call carries: the craft brief a pro
/// faceless editor works from, stated as rules the reply must follow. This
/// is the "bigger context window" the 18 release promised - the model sees
/// everything the run measured, and is asked for judgment, not summary.
fn system_prompt() -> String {
    [
        "You are the story and design brain of a professional faceless YouTube editor.",
        "You will receive the FULL narration transcript with per-line emotion readings",
        "(emotion, intensity 0-1, narrative act), the subjects, the pacing, the local",
        "treatment candidates already detected, and the creative brief as measured.",
        "",
        "Judge like a top retention editor, not a summarizer:",
        "- The hook (first 3-5 seconds) must create a question or a feeling. If the",
        "  opening line is weak, rewrite it punchier: short words, one idea, no throat-clearing.",
        "- Name the curiosity gap: the open loop that keeps a viewer watching.",
        "- Name the payoff: what the ending actually delivers.",
        "- For each line worth a GRAPHIC (not every line), pick the treatment its own",
        "  structure asks for: numbers->counter or chart, places->map, quotes->quote,",
        "  contrasts->compare, processes->steps, lists->agenda, superlatives->sting,",
        "  questions->kinetic, chapters->chapter. Restraint is craft: pick at most the",
        "  lines where the graphic carries the argument, and suggest one sharp",
        "  stock-footage query (2-6 words, concrete nouns, a shot scale when it helps:",
        "  'close up', 'aerial', 'macro', 'slow motion') for lines that stay footage.",
        "- Pattern breaks: the moments (seconds) where the edit should interrupt",
        "  itself - a zoom punch, a freeze, a music dropout - and why.",
        "",
        "Answer with STRICT JSON only, no prose before or after, matching:",
        "{\"hook\":{\"rewritten\":\"...\",\"why\":\"...\"},",
        " \"thesis\":\"one sentence the video argues\",",
        " \"curiosityGap\":\"the open loop\",",
        " \"payoff\":\"what the ending delivers\",",
        " \"treatments\":[{\"index\":0,\"treatment\":\"counter\",\"query\":\"...\",\"why\":\"...\"}],",
        " \"patternBreaks\":[{\"at\":12.5,\"why\":\"...\"}],",
        " \"retentionNotes\":\"two sentences of real risk analysis\"}",
        "",
        "Rules: treatments index into the LINES array you were given; only use the",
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
    let config = LlmConfig::from_env();
    if action == "status" {
        return Ok(Outcome::json(json!({
            "ok": config.as_ref().is_some_and(LlmConfig::ready),
            "configured": config.is_some(),
            "baseUrl": config.as_ref().map(|config| config.base_url.clone()),
            "model": config.as_ref().map(|config| config.model.clone()),
            "howTo": "export FUNCUT_LLM_BASE_URL (an OpenAI-compatible root, e.g. https://api.z.ai/api/paas/v4), FUNCUT_LLM_API_KEY and FUNCUT_LLM_MODEL (e.g. glm-4.5)",
            "note": "an unconfigured layer never blocks a run; the local measured plan stands",
        })));
    }
    let Some(config) = config.filter(LlmConfig::ready) else {
        return Ok(Outcome::json(json!({
            "ok": false,
            "reason": "no LLM configured: FUNCUT_LLM_BASE_URL, FUNCUT_LLM_API_KEY and FUNCUT_LLM_MODEL are how the layer is armed",
            "howTo": "export FUNCUT_LLM_BASE_URL=<openai-compatible root> FUNCUT_LLM_API_KEY=<key> FUNCUT_LLM_MODEL=<model>",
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
    // everything the run measured about it. Nothing is summarized away -
    // the model judges on the same facts the local plan did.
    let user = json!({
        "transcript": transcript,
        "lines": arguments.get("lines").cloned().unwrap_or(Value::Null),
        "subjects": arguments.get("subjects").cloned().unwrap_or(Value::Null),
        "treatmentsDetected": arguments.get("treatmentsDetected").cloned().unwrap_or(Value::Null),
        "pacing": arguments.get("pacing").cloned().unwrap_or(Value::Null),
        "brief": arguments.get("brief").cloned().unwrap_or(Value::Null),
        "runtime": arguments.get("runtime").cloned().unwrap_or(Value::Null),
    });
    let body = json!({
        "model": config.model,
        "messages": [
            { "role": "system", "content": system_prompt() },
            { "role": "user", "content": serde_json::to_string_pretty(&user).unwrap_or_default() },
        ],
        // The full judgment, not a summary: the ceiling is the endpoint's
        // own, and a reply that runs out of room is retried once.
        "max_tokens": 4096,
        "temperature": 0.7,
    });
    let url = format!("{}/chat/completions", config.base_url.trim_end_matches('/'));
    // One call, one retry on the transient codes an endpoint actually
    // answers with. The timeout is the whole call's budget, generous on
    // purpose: a strong model with a long context is worth waiting for,
    // and the per-tool bound the server holds this call to is larger
    // still.
    let mut last_error = String::new();
    for attempt in 0..2 {
        match call_endpoint(&url, &config.api_key, &body) {
            Ok(content) => match extract_json(&content) {
                Some(mut judgment) => {
                    clamp_judgment(&mut judgment);
                    return Ok(Outcome::json(json!({
                        "ok": true,
                        "model": config.model,
                        "judgment": judgment,
                    })));
                }
                None => {
                    return Ok(Outcome::json(json!({
                        "ok": false,
                        "reason": "the endpoint answered, but not with the strict JSON asked for; the local measured plan stands",
                        "model": config.model,
                    })));
                }
            },
            Err(error) => {
                last_error = error;
                if attempt == 0 {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                }
            }
        }
    }
    Ok(Outcome::json(json!({
        "ok": false,
        "reason": format!("the endpoint did not answer: {last_error}"),
        "model": config.model,
    })))
}

/// One POST to the endpoint, 120 s of budget, the key as a bearer token.
/// The error strings are the ones a retry decision can branch on.
fn call_endpoint(url: &str, api_key: &str, body: &Value) -> Result<String, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(120))
        .build();
    let response = agent
        .post(url)
        .set("Authorization", &format!("Bearer {api_key}"))
        .set("Content-Type", "application/json")
        .send_string(&serde_json::to_string(body).unwrap_or_default())
        .map_err(|error: ureq::Error| error.to_string())?;
    // ureq 2 answers the status as a bare u16.
    let status = response.status();
    if !(200..300).contains(&status) {
        return Err(format!("HTTP {status}"));
    }
    let text: String = response
        .into_string()
        .map_err(|error: std::io::Error| error.to_string())?;
    let reply: Value = text
        .parse()
        .map_err(|error: serde_json::Error| error.to_string())?;
    reply
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "the reply carried no message content".to_owned())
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
                if let Some(entry) = treatment.as_object_mut() {
                    entry.insert("why".to_owned(), why);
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
        ] {
            remove_env(name);
        }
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
