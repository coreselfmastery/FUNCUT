// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The MCP server as an agent meets it: a process spoken to over its
//! standard input and output, from the handshake through edits, a frame
//! and an export to the end of the session - headless, and through a
//! running server as the window's Automation page runs one.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{Value, json};

/// The server process and its two pipes.
struct Agent {
    child: Child,
    input: ChildStdin,
    lines: mpsc::Receiver<Value>,
    next: i64,
}

impl Agent {
    /// The MCP server with a scratch folder for a home, so it reads and
    /// writes nowhere real.
    fn spawn(home: &Path, mode: &str, extra: &[(&str, String)]) -> Agent {
        let mut command = Command::new(env!("CARGO_BIN_EXE_concat-mcp"));
        command
            .arg(mode)
            .env("HOME", home)
            .env("USERPROFILE", home)
            .env("APPDATA", home.join("AppData"))
            .env("LOCALAPPDATA", home.join("LocalAppData"))
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("XDG_DATA_HOME", home.join(".local/share"))
            .env_remove("CONCAT_API_ADDRESS")
            .env_remove("CONCAT_API_TOKEN")
            .env_remove("CONCAT_MCP_ROOTS")
            // The end-to-end walk is of the WHOLE server, not the
            // director's default surface: the specialist reads it
            // touches (motion_probe, scene_timeline) live behind `all`.
            .env("CONCAT_MCP_ALLOW", "all")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        for (key, value) in extra {
            command.env(key, value);
        }
        let mut child = command.spawn().expect("the MCP server starts");
        let input = child.stdin.take().expect("stdin");
        let output: ChildStdout = child.stdout.take().expect("stdout");
        let (send, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines() {
                let Ok(line) = line else { return };
                let value: Value = serde_json::from_str(&line)
                    .unwrap_or_else(|_| panic!("stdout carries only JSON-RPC: {line:?}"));
                if send.send(value).is_err() {
                    return;
                }
            }
        });
        Agent {
            child,
            input,
            lines,
            next: 1,
        }
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.input, "{message}").expect("writes");
        self.input.flush().expect("flushes");
    }

    fn line(&self) -> Value {
        self.lines
            .recv_timeout(Duration::from_secs(120))
            .expect("the server answers")
    }

    /// A request, and every line up to its answer: the notifications on
    /// the way, then the answer.
    fn ask(&mut self, method: &str, params: Value) -> (Vec<Value>, Value) {
        let id = self.next;
        self.next += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        let mut notes = Vec::new();
        loop {
            let line = self.line();
            if line.get("id") == Some(&json!(id)) {
                return (notes, line);
            }
            notes.push(line);
        }
    }

    /// A tool's result: its structured content when it has some, its text
    /// otherwise. Fails on a protocol error.
    fn tool(&mut self, name: &str, arguments: Value) -> Value {
        let (_, reply) = self.ask(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        );
        let result = reply
            .get("result")
            .unwrap_or_else(|| panic!("{name}: {reply}"))
            .clone();
        assert_eq!(result["isError"], false, "{name}: {result}");
        result
    }

    /// Closes the server's input and waits for it to go.
    fn end(mut self) {
        drop(self.input);
        for _ in 0..200 {
            if let Ok(Some(status)) = self.child.try_wait() {
                assert!(status.success(), "{status}");
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        panic!("the server did not exit when its input closed");
    }
}

#[test]
fn auto_edit_refuses_a_project_with_no_narration_audio() {
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path();
    let mut agent = Agent::spawn(
        home,
        "headless",
        &[("CONCAT_MCP_ROOTS", home.to_string_lossy().into_owned())],
    );
    let (_, welcome) = agent.ask(
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "e2e", "version": "1" },
        }),
    );
    assert!(welcome["result"]["capabilities"]["tools"].is_object());
    agent.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));

    agent.tool(
        "project_create",
        json!({
            "location": home.to_string_lossy(),
            "name": "Silent Cut",
            "video": { "width": 320, "height": 180, "rateNum": 30, "rateDen": 1 },
        }),
    );
    let path = home.join("Silent Cut").to_string_lossy().into_owned();
    let (_, reply) = agent.ask(
        "tools/call",
        json!({
            "name": "auto_edit",
            "arguments": { "path": path, "copy": false }
        }),
    );
    // The job model's door: the run starts, and the refusal comes from
    // the walk - a sentence, not a run that pays for models first. Poll
    // the way a watching agent would, until its answer lands.
    let result = &reply["result"];
    assert_eq!(result["isError"], false, "{result}");
    let said = &result["structuredContent"];
    assert_eq!(said["outcome"], json!("started"), "{said}");
    let job = said["job"].as_str().expect("the job id").to_owned();
    let deadline = std::time::Instant::now() + Duration::from_secs(60);
    let (result, _) = loop {
        let (_, reply) = agent.ask(
            "tools/call",
            json!({
                "name": "auto_edit_status",
                "arguments": { "job": job }
            }),
        );
        let result = reply["result"].clone();
        let said = result["structuredContent"].clone();
        if said["running"] == json!(false) {
            break (result, said);
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the started job never answered; last reading: {said}"
        );
        std::thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(result["isError"], true, "{result}");
    let text = result["content"][0]["text"].as_str().unwrap_or_default();
    assert!(text.contains("no narration audio"), "{text}");
    assert!(home.join("Silent Cut").is_dir(), "the source is untouched");
    agent.end();
}

#[test]
fn an_agent_edits_previews_and_exports_a_project_headless() {
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path();
    // The headless server works where it is told: the scratch home is
    // named in CONCAT_MCP_ROOTS, as an operator with a work area would
    // name theirs - the default is the directory the server starts in,
    // which is not where this test's projects live.
    let mut agent = Agent::spawn(
        home,
        "headless",
        &[("CONCAT_MCP_ROOTS", home.to_string_lossy().into_owned())],
    );

    let (_, welcome) = agent.ask(
        "initialize",
        json!({
            "protocolVersion": "2025-06-18",
            "capabilities": {},
            "clientInfo": { "name": "e2e", "version": "1" },
        }),
    );
    let welcome = &welcome["result"];
    assert_eq!(welcome["protocolVersion"], "2025-06-18");
    assert_eq!(welcome["serverInfo"]["name"], "concat");
    assert!(welcome["capabilities"]["tools"].is_object());
    assert!(
        welcome["instructions"]
            .as_str()
            .is_some_and(|text| text.contains("project"))
    );
    agent.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));

    let (_, listed) = agent.ask("tools/list", json!({}));
    let tools = listed["result"]["tools"].as_array().expect("tools");
    for name in [
        "project_create",
        "edit_apply",
        "title_add",
        "preview_frame",
        "export_wait",
        "plan_validate",
        "clip_audio_levels_db",
    ] {
        let tool = tools
            .iter()
            .find(|tool| tool["name"] == name)
            .unwrap_or_else(|| panic!("no {name}"));
        assert_eq!(tool["inputSchema"]["type"], "object");
    }
    let validated = agent.tool(
        "plan_validate",
        json!({
            "plan": {
                "aspect": "9:16",
                "mode": "reel",
                "audio": {},
                "grade": {
                    "filter": "concat.teal-orange",
                    "intensityKey": "amount",
                    "intensity": 65
                },
                "sections": [
                    { "role": "hook", "start": 0.0, "end": 2.0 }
                ],
                "segments": [{
                    "start": 0.0,
                    "end": 2.0,
                    "visual": {
                        "type": "broll",
                        "query": "sunlit ocean",
                        "description": "sunlit ocean swell rolling across a coral shelf, spray catching gold light"
                    }
                }]
            }
        }),
    );
    assert_eq!(validated["structuredContent"]["valid"], true);
    assert_eq!(validated["structuredContent"]["segmentCount"], 1);

    let version = agent.tool("concat_version", json!({}));
    assert_eq!(version["structuredContent"]["mcp"]["mode"], "headless");

    let created = agent.tool(
        "project_create",
        json!({
            "location": home.to_string_lossy(),
            "name": "Agent Cut",
            "video": { "width": 320, "height": 180, "rateNum": 30, "rateDen": 1 },
        }),
    );
    assert_eq!(created["structuredContent"]["project"]["name"], "Agent Cut");
    // The reply names the folder it made: every later tool takes that
    // path, and a caller that named only a location and a name has no
    // other way to learn it.
    let path = created["structuredContent"]["path"]
        .as_str()
        .expect("the created project's path")
        .to_owned();
    assert_eq!(path, home.join("Agent Cut").to_string_lossy());

    let titled = agent.tool(
        "title_add",
        json!({
            "path": path,
            "start": 0.0,
            "duration": 1.0,
            "above": true,
            "style": { "content": "Hello, agent", "background": "#202020ff" },
        }),
    );
    let title = titled["structuredContent"]["createdId"].clone();
    assert!(title.is_string(), "{titled}");

    // "agent" in yellow, and the summary says which words wear what.
    let styled = agent.tool(
        "title_style_words",
        json!({
            "path": path,
            "clipId": title,
            "start": 7,
            "end": 12,
            "patch": { "color": "#ffd400" },
        }),
    );
    let clips = styled["structuredContent"]["timeline"]["clips"]
        .as_array()
        .expect("clips");
    let runs = clips
        .iter()
        .find(|clip| clip["id"] == title)
        .map(|clip| clip["textRuns"].clone())
        .expect("the title");
    assert_eq!(
        runs,
        json!([{ "start": 7, "end": 12, "color": "#ffd400" }]),
        "{styled}"
    );

    let captioned = agent.tool(
        "captions_add",
        json!({
            "path": path,
            "captions": [
                { "start": 0.0, "end": 0.5, "text": "one" },
                { "start": 0.5, "end": 1.0, "text": "two" },
            ],
        }),
    );
    assert_eq!(captioned["structuredContent"]["canUndo"], true);

    let keyed = agent.tool(
        "keyframe_set",
        json!({ "path": path, "clipId": title, "property": "opacity", "at": 1.0, "value": 0.25 }),
    );
    let read = agent.tool("timeline_read", json!({ "path": path }));
    let clips = read["structuredContent"]["timeline"]["clips"]
        .as_array()
        .expect("clips")
        .clone();
    assert_eq!(clips.len(), 3, "{read}");
    let first = clips
        .iter()
        .find(|clip| clip["id"] == title)
        .expect("the title");
    assert_eq!(first["text"], "Hello, agent");
    assert_eq!(first["keyframed"], json!(["opacity"]));
    assert_eq!(
        keyed["structuredContent"]["timeline"],
        read["structuredContent"]["timeline"]
    );

    // A wrong argument is the agent's to correct: a tool error, not a
    // protocol one.
    let (_, wrong) = agent.ask(
        "tools/call",
        json!({ "name": "clip_speed", "arguments": { "path": path, "clipId": title, "speed": "fast" } }),
    );
    assert_eq!(wrong["result"]["isError"], true, "{wrong}");
    let (_, unknown) = agent.ask(
        "tools/call",
        json!({ "name": "make_it_pop", "arguments": {} }),
    );
    assert_eq!(unknown["error"]["code"], -32602);

    let undone = agent.tool("edit_undo", json!({ "path": path }));
    let after_undo = undone["structuredContent"]["timeline"]["clips"]
        .as_array()
        .and_then(|clips| clips.iter().find(|clip| clip["id"] == title))
        .expect("the title")
        .clone();
    assert!(
        after_undo.get("keyframed").is_none(),
        "the key is undone: {after_undo}"
    );

    let frame = agent.tool("preview_frame", json!({ "path": path, "time": 0.25 }));
    let image = &frame["content"][0];
    assert_eq!(image["type"], "image");
    assert_eq!(image["mimeType"], "image/png");
    assert!(
        image["data"]
            .as_str()
            .is_some_and(|data| data.starts_with("iVBORw0KGgo")),
        "a PNG"
    );
    assert_eq!(
        frame["structuredContent"]["width"], 320,
        "the timeline's own size fits"
    );

    agent.tool("project_save", json!({ "path": path }));
    let saved = std::fs::read_to_string(Path::new(&path).join("concat.json")).expect("saved");
    assert!(saved.contains("Hello, agent"));

    let output = home.join("agent.mp4").to_string_lossy().into_owned();
    let started = agent.tool(
        "export_start",
        json!({ "path": path, "output": output, "preset": "ultrafast" }),
    );
    let job = started["structuredContent"]["job"].clone();
    assert_eq!(job, "j1");
    let (notes, waited) = agent.ask(
        "tools/call",
        json!({
            "name": "export_wait",
            "arguments": { "job": job, "timeoutSeconds": 120 },
            "_meta": { "progressToken": "export" },
        }),
    );
    let status = &waited["result"]["structuredContent"];
    assert_ne!(status["state"], "running", "{waited}");
    assert!(!notes.is_empty(), "progress was reported");
    let mut last = -1.0;
    for note in &notes {
        assert_eq!(note["method"], "notifications/progress");
        assert_eq!(note["params"]["progressToken"], "export");
        let progress = note["params"]["progress"].as_f64().expect("a number");
        assert!(progress > last, "progress rises");
        last = progress;
    }
    if status["state"] == "done" {
        assert!(Path::new(&output).exists());
    }

    // Writes stay under the home this server was given.
    let (_, outside) = agent.ask(
        "tools/call",
        json!({ "name": "project_create", "arguments": { "location": "/", "name": "nope" } }),
    );
    assert_eq!(outside["result"]["isError"], true, "{outside}");

    let (_, pong) = agent.ask("ping", json!({}));
    assert_eq!(pong["result"], json!({}));
    agent.end();
}

#[test]
fn a_modern_client_discovers_and_is_told_which_versions_are_spoken() {
    let scratch = tempfile::tempdir().expect("scratch");
    let mut agent = Agent::spawn(scratch.path(), "headless", &[]);
    let meta = |version: &str| {
        json!({
            "io.modelcontextprotocol/protocolVersion": version,
            "io.modelcontextprotocol/clientInfo": { "name": "e2e", "version": "1" },
            "io.modelcontextprotocol/clientCapabilities": {},
        })
    };
    let (_, discovered) = agent.ask("server/discover", json!({ "_meta": meta("2026-07-28") }));
    let result = &discovered["result"];
    assert_eq!(result["resultType"], "complete");
    assert_eq!(result["ttlMs"], 0);
    assert_eq!(result["cacheScope"], "public");
    assert!(
        result["supportedVersions"]
            .as_array()
            .is_some_and(|versions| versions.contains(&json!("2026-07-28")))
    );
    assert_eq!(
        result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "concat"
    );

    let (_, listed) = agent.ask("tools/list", json!({ "_meta": meta("2026-07-28") }));
    assert_eq!(listed["result"]["resultType"], "complete");
    assert_eq!(listed["result"]["ttlMs"], 0);
    assert_eq!(listed["result"]["cacheScope"], "public");
    assert!(
        listed["result"]["tools"]
            .as_array()
            .is_some_and(|tools| tools.len() > 20)
    );

    let (_, refused) = agent.ask("tools/list", json!({ "_meta": meta("1900-01-01") }));
    assert_eq!(refused["error"]["code"], -32022);
    assert_eq!(refused["error"]["data"]["requested"], "1900-01-01");

    let (_, malformed) = agent.ask(
        "tools/list",
        json!({ "_meta": { "io.modelcontextprotocol/protocolVersion": "2026-07-28" } }),
    );
    assert_eq!(malformed["error"]["code"], -32602);

    agent.send(&json!({ "jsonrpc": "2.0", "id": 99, "method": "no/such" }));
    let missing = agent.line();
    assert_eq!(missing["error"]["code"], -32601);
    agent.send(&json!("not an object"));
    assert_eq!(agent.line()["error"]["code"], -32600);
    writeln!(agent.input, "{{ not json").expect("writes");
    assert_eq!(agent.line()["error"]["code"], -32700);
    agent.end();
}

#[test]
fn through_a_running_server_the_agent_shares_its_api() {
    use concat_api::{Api, AppDirs};
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path().to_path_buf();
    let dirs = AppDirs {
        config: home.join("server-config"),
        data: home.join("server-data"),
    };
    let server = concat_server::Server::start(
        concat_server::Config {
            json: Some("127.0.0.1:0".parse().expect("an address")),
            roots: vec![home.clone()],
            ..concat_server::Config::default()
        },
        move |events| Ok(Api::with_dirs(dirs, events)),
    )
    .expect("a server");
    let address = server.json_addr().expect("listening").to_string();
    let mut agent = Agent::spawn(
        &home,
        "window",
        &[
            ("CONCAT_API_ADDRESS", address.clone()),
            ("CONCAT_API_TOKEN", server.token().to_owned()),
        ],
    );
    let version = agent.tool("concat_version", json!({}));
    assert_eq!(version["structuredContent"]["mcp"]["mode"], "window");
    assert_eq!(version["structuredContent"]["mcp"]["address"], address);
    agent.tool(
        "project_create",
        json!({ "location": home.to_string_lossy(), "name": "Shared" }),
    );
    // The project the agent made is open in the server's API: another
    // caller of that server sees it.
    let mut other = concat_server::client::Client::connect(
        server.json_addr().expect("listening"),
        server.token(),
        Duration::from_secs(5),
    )
    .expect("in");
    let seen = other
        .call(&concat_api::Request::ProjectGet {
            path: home.join("Shared").to_string_lossy().into_owned(),
        })
        .expect("open there");
    assert!(seen["project"].is_object());
    agent.end();
    drop(other);
    server.stop();
}

#[test]
fn an_agent_measures_media_and_is_refused_honestly() {
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path().to_path_buf();
    let mut agent = Agent::spawn(&home, "headless", &[]);

    // A file that is not there is refused at once: no job, no waiting.
    let (_, reply) = agent.ask(
        "tools/call",
        json!({ "name": "analyze_scenes", "arguments": { "path": "/nowhere/a.mp4" } }),
    );
    let refused = reply.get("result").cloned().expect("a result");
    assert_eq!(refused["isError"], true, "{refused}");

    // A job that never ran is named, not spun on.
    let (_, reply) = agent.ask(
        "tools/call",
        json!({ "name": "analysis_wait", "arguments": { "job": "j0", "timeoutSeconds": 1 } }),
    );
    let refused = reply.get("result").cloned().expect("a result");
    assert_eq!(refused["isError"], true, "{refused}");

    // A whisper model that is not downloaded says so - when the job is
    // waited on, as the refusal of a started job, which is the honest shape:
    // the reply the agent hands the user, not a retry loop.
    let mut wav: Vec<u8> = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&116u32.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&8000u32.to_le_bytes());
    wav.extend_from_slice(&16000u32.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&80u32.to_le_bytes());
    wav.extend_from_slice(&[0u8; 80]);
    let voice = home.join("voice.wav");
    std::fs::write(&voice, &wav).expect("a wav");
    let heard = agent.tool(
        "transcribe",
        json!({ "path": voice.to_string_lossy(), "model": "tiny.en" }),
    );
    let job = heard["structuredContent"]["job"].as_str().expect("a job");
    // A job that ended failed is the wait's own refusal - the same
    // sentence the status carried, in the one place every caller reads.
    // The status used to travel as an Ok result only an agent that
    // parsed `state` could refuse; a caller reading nothing but isError
    // - an unattended run, driving the wait from a program written
    // before the job was named - would have taken the dead job for a
    // landed one.
    let (_, reply) = agent.ask(
        "tools/call",
        json!({ "name": "analysis_wait", "arguments": { "job": job, "timeoutSeconds": 30 } }),
    );
    let waited = reply.get("result").cloned().expect("a result");
    assert_eq!(waited["isError"], true, "{waited}");
    let said = waited["structuredContent"]["error"]["message"]
        .as_str()
        .expect("the refusal");
    assert!(said.contains("not downloaded"), "{said}");
    // And the refusal names the headless remedy, not only a Settings page
    // that is not there without a window.
    assert!(said.contains("models_download"), "{said}");

    agent.end();
}

#[test]
fn every_reply_is_structured_even_the_lists() {
    let scratch = tempfile::tempdir().expect("scratch");
    let mut agent = Agent::spawn(scratch.path(), "headless", &[]);

    // The list tools whose replies are bare arrays used to be the only
    // ones a structured client read nothing from: no object, no
    // structuredContent. Each lands under a name now, starting with the
    // one that needs no library: the projects list.
    let listed = agent.tool("project_list", json!({}));
    let projects = listed["structuredContent"]["projects"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    // A scratch home has no projects; the array is there, and named.
    assert!(projects.is_empty());

    // And the effect catalogue - a bigger array, under its own name.
    let effects = agent.tool("effects_list", json!({}));
    assert!(
        effects["structuredContent"]["packages"]
            .as_array()
            .is_some_and(|packages| !packages.is_empty()),
        "{}",
        effects
    );

    agent.end();
}

#[test]
fn an_agent_lists_models_and_is_refused_a_download_it_cannot_mean() {
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path().to_path_buf();
    let mut agent = Agent::spawn(&home, "headless", &[]);

    // The list knows every family and says which are on disk.
    let listed = agent.tool("models_list", json!({}));
    let tts = listed["structuredContent"]["tts"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let whisper = listed["structuredContent"]["transcriber"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(!tts.is_empty(), "{listed}");
    assert!(!whisper.is_empty(), "{listed}");
    assert!(
        tts.iter()
            .any(|model| model["id"] == json!("kokoro-int8-multi-lang-v1_0")),
        "{listed}"
    );
    assert!(
        whisper.iter().any(|model| model["id"] == json!("base.en")),
        "{listed}"
    );
    for model in tts.iter().chain(whisper.iter()) {
        assert!(model["downloaded"].is_boolean(), "{model}");
    }

    // The sound sets are the four the settings sheet lists: the reader's
    // pair of models and the three generators, each with its licence, so
    // a caller choosing a bed can see what it may be used for.
    let sound = listed["structuredContent"]["sound"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(sound.len(), 4, "{listed}");
    for id in ["sound-models", "sfx-small", "sfx-large", "bgm"] {
        let set = sound
            .iter()
            .find(|set| set["id"] == json!(id))
            .unwrap_or_else(|| panic!("{id} is not in {listed}"));
        assert!(
            set["licence"].as_str().is_some_and(|said| !said.is_empty()),
            "{set}"
        );
        assert!(set["downloaded"].is_boolean(), "{set}");
    }
    let bed = sound
        .iter()
        .find(|set| set["id"] == json!("bgm"))
        .expect("the music set");
    assert!(
        bed["licence"]
            .as_str()
            .is_some_and(|said| said.contains("CC-BY-NC")),
        "the music bed's licence is not the one it carries: {bed}"
    );

    // The picture set is one row the same shape as the sound rows: the four
    // files the picture reader spends on a first edit, licensed as visibly
    // as the sound sets are, and downloadable headlessly the same way.
    let picture = listed["structuredContent"]["visual"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(picture.len(), 1, "{listed}");
    let picture = &picture[0];
    assert_eq!(picture["id"], json!("picture-models"), "{picture}");
    assert!(
        picture["licence"]
            .as_str()
            .is_some_and(|said| said.contains("Apache-2.0") && said.contains("MIT")),
        "the picture set's licence is not the one its files carry: {picture}"
    );
    assert!(picture["downloaded"].is_boolean(), "{picture}");

    // A kind that is not one of the six is refused before a job is booked.
    let (_, reply) = agent.ask(
        "tools/call",
        json!({ "name": "models_download", "arguments": { "kind": "gpu", "id": "x" } }),
    );
    let refused = reply.get("result").cloned().expect("a result");
    assert_eq!(refused["isError"], true, "{refused}");
    let said = refused["content"][0]["text"].as_str().expect("the refusal");
    assert!(
        said.contains("tts, whisper, sound, picture, vlm or all"),
        "{said}"
    );

    // The whole-registry kind names no model, so a model id under it is
    // refused as the other half of a call that means something else -
    // one round trip before a job is booked, the same door the other
    // kinds keep.
    let (_, reply) = agent.ask(
        "tools/call",
        json!({ "name": "models_download", "arguments": { "kind": "all", "id": "gpu" } }),
    );
    let refused = reply.get("result").cloned().expect("a result");
    assert_eq!(refused["isError"], true, "{refused}");
    let said = refused["content"][0]["text"].as_str().expect("the refusal");
    assert!(said.contains("takes no model id"), "{said}");
    assert!(said.contains("id \"all\""), "{said}");

    // The vision critic's profiles are rows the same shape as the sound
    // sets: the ids `local_vlm` takes as `profile`, licensed as visibly,
    // and downloadable headlessly the same way - the one family whose
    // weights used to live behind a bounded call alone.
    let vlm = listed["structuredContent"]["vlm"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!(vlm.len(), 3, "{listed}");
    for id in ["mini", "image", "minicpm"] {
        let profile = vlm
            .iter()
            .find(|profile| profile["id"] == json!(id))
            .unwrap_or_else(|| panic!("{id} is not in {listed}"));
        assert!(
            profile["licence"]
                .as_str()
                .is_some_and(|said| !said.is_empty()),
            "{profile}"
        );
        assert!(profile["downloaded"].is_boolean(), "{profile}");
    }

    // The whole-registry spelling a cold machine's setup writes is the
    // kind alone: the tool's schema takes it without an id, and its
    // description tells an agent when to use it - the setup preflight -
    // and that the vision critic's profiles are a family it fetches
    // like the rest. (The download itself is not started here: a test
    // that downloaded gigabytes would be a test of the network, and
    // this suite is not.)
    let (_, listed) = agent.ask("tools/list", json!({}));
    let tools = listed["result"]["tools"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let tool = tools
        .iter()
        .find(|tool| tool["name"] == "models_download")
        .expect("models_download is listed");
    assert_eq!(
        tool["inputSchema"]["required"],
        json!(["kind"]),
        "only the kind is required - \"all\" names no model: {tool}"
    );
    assert!(
        tool["inputSchema"]["properties"]["id"].is_object(),
        "the id is still a field, only no longer required: {tool}"
    );
    let described = tool["description"].as_str().expect("described");
    assert!(described.contains("\"all\""), "{described}");
    assert!(
        described.to_lowercase().contains("preflight"),
        "says when to use it: {described}"
    );
    assert!(
        described.contains("vlm"),
        "names the vision critic's family among what a download fetches: {described}"
    );

    // The picture kind takes its id from the row the sheet shows: any other
    // id under that kind is named as unknown, the ids being in models.list.
    let (_, reply) = agent.ask(
        "tools/call",
        json!({ "name": "models_download", "arguments": { "kind": "picture", "id": "not-a-set" } }),
    );
    let refused = reply.get("result").cloned().expect("a result");
    assert_eq!(refused["isError"], true, "{refused}");
    let said = refused["content"][0]["text"].as_str().expect("the refusal");
    assert!(said.contains("models.list"), "{said}");

    // A model the tables do not know is named, with where the ids are.
    let (_, reply) = agent.ask(
        "tools/call",
        json!({
            "name": "models_download",
            "arguments": { "kind": "tts", "id": "not-a-model" }
        }),
    );
    let refused = reply.get("result").cloned().expect("a result");
    assert_eq!(refused["isError"], true, "{refused}");
    let said = refused["content"][0]["text"].as_str().expect("the refusal");
    assert!(said.contains("models.list"), "{said}");

    agent.end();
}

/// The chromium engine the server would find: the environment's hint,
/// then the usual places. The look-before-you-render tools are the
/// engine's own reader, so a machine without the engine has nothing true
/// to test and the test says so and passes.
fn engine() -> Option<std::path::PathBuf> {
    if let Some(bin) = std::env::var_os("CONCAT_GENEVA_BIN") {
        let bin = std::path::PathBuf::from(bin);
        if bin.is_file() {
            return Some(bin);
        }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for beside in [
            dir.join("geneva-chromium"),
            dir.join("chromium-engine/geneva-chromium"),
        ] {
            if beside.is_file() {
                return Some(beside);
            }
        }
        if let Some(parent) = dir.parent() {
            let beside = parent.join("chromium-engine/geneva-chromium");
            if beside.is_file() {
                return Some(beside);
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        for tail in [".local/bin/geneva-chromium", "bin/geneva-chromium"] {
            let bin = std::path::Path::new(&home).join(tail);
            if bin.is_file() {
                return Some(bin);
            }
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let bin = dir.join("geneva-chromium");
            if bin.is_file() {
                return Some(bin);
            }
        }
    }
    None
}

/// Half a second of 440 Hz, written by hand: a real file the engine
/// opens, without ffmpeg or any other tool having to make it.
fn tone_wav(path: &Path) {
    use std::io::Write;
    const RATE: u32 = 44100;
    let samples = RATE / 2;
    let data: Vec<u8> = (0..samples)
        .flat_map(|i| {
            let t = f64::from(i) / f64::from(RATE);
            let v = (12000.0 * (2.0 * std::f64::consts::PI * 440.0 * t).sin()) as i16;
            v.to_le_bytes()
        })
        .collect();
    let mut file = std::fs::File::create(path).expect("the wav is written");
    let mut write = |chunk: &[u8]| file.write_all(chunk).expect("the wav is written");
    write(b"RIFF");
    write(&(36 + data.len() as u32).to_le_bytes());
    write(b"WAVE");
    write(b"fmt ");
    write(&16u32.to_le_bytes());
    write(&1u16.to_le_bytes());
    write(&1u16.to_le_bytes());
    write(&RATE.to_le_bytes());
    write(&(RATE * 2).to_le_bytes());
    write(&2u16.to_le_bytes());
    write(&16u16.to_le_bytes());
    write(b"data");
    write(&(data.len() as u32).to_le_bytes());
    write(&data);
}

#[test]
fn an_agent_probes_media_and_reads_the_validated_timeline_before_rendering() {
    let Some(engine) = engine() else {
        eprintln!("skipping: no chromium motion engine on this machine");
        return;
    };
    let scratch = tempfile::tempdir().expect("scratch");
    let home = scratch.path().to_path_buf();
    let mut agent = Agent::spawn(
        &home,
        "headless",
        &[
            ("CONCAT_MCP_ROOTS", home.to_string_lossy().into_owned()),
            ("CONCAT_GENEVA_BIN", engine.to_string_lossy().into_owned()),
        ],
    );

    // The media, checked as the renderer will read it before anything
    // is built on it: the streams, the duration, the audio's own facts.
    tone_wav(&home.join("tone.wav"));
    let probed = agent.tool(
        "motion_probe",
        json!({ "path": home.join("tone.wav").to_string_lossy() }),
    );
    let probe = &probed["structuredContent"]["probe"];
    assert_eq!(probe["container"], "wav", "{probed}");
    assert_eq!(probe["duration"], 0.5, "{probed}");
    assert_eq!(probe["audio"]["sample_rate"], 44100, "{probed}");
    assert_eq!(probe["audio"]["channels"], 1, "{probed}");

    // A file that is not there is refused outright, before the engine
    // is ever asked.
    let (_, reply) = agent.ask(
        "tools/call",
        json!({ "name": "motion_probe", "arguments": { "path": "/nowhere/tone.wav" } }),
    );
    let refused = reply.get("result").cloned().expect("a result");
    assert_eq!(refused["isError"], true, "{refused}");
    let said = refused["content"][0]["text"].as_str().expect("the refusal");
    assert!(said.contains("no media file"), "{said}");

    // A file that is there but is not media is the engine's own refusal,
    // which says so in its words rather than a guess.
    std::fs::write(home.join("note.txt"), "just text").expect("the note");
    let (_, reply) = agent.ask(
        "tools/call",
        json!({ "name": "motion_probe", "arguments": { "path": home.join("note.txt").to_string_lossy() } }),
    );
    let refused = reply.get("result").cloned().expect("a result");
    assert_eq!(refused["isError"], true, "{refused}");
    let said = refused["content"][0]["text"].as_str().expect("the refusal");
    assert!(said.contains("Invalid data"), "{said}");

    // The storyboard, laid out and staged, handed to the engine's own
    // validator with the media opened: a comp scene over an audio bed.
    agent.tool(
        "project_create",
        json!({
            "location": home.to_string_lossy(),
            "name": "Read Back",
            "video": { "width": 320, "height": 180, "rateNum": 30, "rateDen": 1 },
        }),
    );
    let project = home.join("Read Back");
    tone_wav(&project.join("tone.wav"));
    let timeline = agent.tool(
        "scene_timeline",
        json!({
            "project": project.to_string_lossy(),
            "storyboard": {
                "scenes": [
                    { "preset": "funcut.sting.wordmark", "hold": 2.0 }
                ],
                "assets": { "tone": "tone.wav" },
                "audio": [ { "asset": "tone", "gain_db": -3.0 } ]
            }
        }),
    );
    let read = &timeline["structuredContent"];
    assert_eq!(read["scenes"], 1, "{timeline}");
    assert_eq!(read["duration"], 2.0, "{timeline}");
    assert_eq!(read["assets"], 1, "{timeline}");
    assert!(read["timeline"].is_object(), "{timeline}");
    let verdict = &read["asTheEngineReadsIt"];
    assert_eq!(verdict["ok"], true, "{timeline}");
    assert_eq!(verdict["summary"]["errors"], 0, "{timeline}");
    // The engine opened the bed: the loudness it measured is a note the
    // validator only writes for media it has actually read.
    assert!(
        verdict["diagnostics"]
            .as_array()
            .is_some_and(|notes| notes.iter().any(|note| note["message"]
                .as_str()
                .is_some_and(|text| text.contains("LUFS")))),
        "{timeline}"
    );

    // A storyboard that cannot be laid out is refused with its scene
    // named, before the engine is ever asked.
    let (_, reply) = agent.ask(
        "tools/call",
        json!({
            "name": "scene_timeline",
            "arguments": {
                "project": project.to_string_lossy(),
                "storyboard": {
                    "scenes": [
                        { "preset": "funcut.sting.wordmark", "hold": -2.0 }
                    ]
                }
            }
        }),
    );
    let refused = reply.get("result").cloned().expect("a result");
    assert_eq!(refused["isError"], true, "{refused}");
    let said = refused["content"][0]["text"].as_str().expect("the refusal");
    assert!(said.contains("scene 0"), "{said}");

    agent.end();
}
