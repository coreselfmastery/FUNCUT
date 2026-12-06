// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! A project as an agent reads it: the active timeline's lanes and clips
//! in time order, the bin, and what the last edit made - a page of JSON
//! where the editor's view is the whole document.
//!
//! Read from the view's JSON, not its Rust types, so it reads a view from
//! the window's server exactly as one from this process. It decides
//! nothing about the edit; it only leaves out what an agent rarely needs:
//! a field at its default, a title's whole style, which `project_get`
//! still returns in full. The one thing an agent may ask back is its own
//! work: [`Detail::Keys`] carries each keyframed property's keys, so a
//! ride that was placed can be read - and rebased - rather than cleared.

use serde_json::{Map, Value, json};

/// How much of a clip's keys the summary carries. The names only, which
/// is every edit's reply and the default a `timeline_read` without a
/// `detail` answers - or the keys themselves, each keyed property's ride
/// as the numbers `setClipKey` placed, which is what `timeline_read
/// {detail: "keys"}` answers: the read-back that lets an agent rebase a
/// ride instead of clearing it and keying it anew.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Detail {
    /// The property names only; `project_get` still returns every value.
    #[default]
    Names,
    /// Each keyed property's keys, under the clip's `keys`.
    Keys,
}

/// The summary of an editor view (`project.get`'s reply, and every
/// edit's).
pub fn view(view: &Value) -> Value {
    view_of(view, Detail::Names)
}

/// The summary with the keys an agent placed made readable - every keyed
/// clip carries its rides, as a `timeline_read {detail: "keys"}` reads
/// them back.
pub fn view_keys(view: &Value) -> Value {
    view_of(view, Detail::Keys)
}

fn view_of(view: &Value, detail: Detail) -> Value {
    let project = &view["project"];
    let settings = &view["settings"];
    let active = project["activeTimelineId"].as_str().unwrap_or_default();
    let timelines = project["timelines"].as_array().cloned().unwrap_or_default();
    let timeline = timelines
        .iter()
        .find(|timeline| timeline["id"].as_str() == Some(active))
        .or_else(|| timelines.first())
        .cloned()
        .unwrap_or(Value::Null);

    let mut clips: Vec<&Value> = timeline["clips"]
        .as_array()
        .map(|clips| clips.iter().collect())
        .unwrap_or_default();
    clips.sort_by(|left, right| {
        let start = |clip: &Value| clip["start"].as_f64().unwrap_or(0.0);
        start(left).total_cmp(&start(right))
    });
    let length = clips
        .iter()
        .map(|clip| {
            clip["start"].as_f64().unwrap_or(0.0) + clip["duration"].as_f64().unwrap_or(0.0)
        })
        .fold(0.0_f64, f64::max);

    let rate_num = settings["rateNum"].as_f64().unwrap_or(0.0);
    let rate_den = settings["rateDen"].as_f64().unwrap_or(1.0).max(1.0);
    let mut summary = json!({
        "project": {
            "name": settings["name"],
            "width": settings["width"],
            "height": settings["height"],
            "fps": round(rate_num / rate_den, 3),
        },
        "canUndo": view["canUndo"],
        "canRedo": view["canRedo"],
        "timeline": {
            "id": timeline["id"],
            "name": timeline["name"],
            "duration": round(length, 3),
            "tracks": timeline["tracks"]
                .as_array()
                .map(|tracks| tracks.iter().enumerate().map(|(index, track)| track_of(index, track)).collect::<Vec<_>>())
                .unwrap_or_default(),
            "clips": clips
                .into_iter()
                .map(|clip| clip_of(clip, detail))
                .collect::<Vec<_>>(),
        },
        "media": project["media"]
            .as_array()
            .map(|media| media.iter().map(media_of).collect::<Vec<_>>())
            .unwrap_or_default(),
    });
    if let Some(background) = timeline.get("background").filter(|value| !value.is_null()) {
        summary["timeline"]["background"] = background.clone();
    }
    if let Some(video) = timeline.get("video").filter(|value| !value.is_null()) {
        summary["timeline"]["video"] = video.clone();
    }
    if timelines.len() > 1 {
        summary["timelines"] = timelines
            .iter()
            .map(|timeline| json!({ "id": timeline["id"], "name": timeline["name"] }))
            .collect();
    }
    if let Some(created) = view.get("createdId").filter(|id| !id.is_null()) {
        summary["createdId"] = created.clone();
    }
    // The folder the view is of: the path every later tool takes, and the
    // one thing `project_create`'s reply has to carry for a caller that
    // named only a location and a name.
    if let Some(path) = view.get("path").filter(|path| !path.is_null()) {
        summary["path"] = path.clone();
    }
    summary
}

fn track_of(index: usize, track: &Value) -> Value {
    let mut out = json!({ "id": track["id"], "index": index });
    if track["visible"] == json!(false) {
        out["hidden"] = json!(true);
    }
    if track["muted"] == json!(true) {
        out["muted"] = json!(true);
    }
    out
}

/// One clip: where it is, what it is, and whatever about it is not the
/// default.
fn clip_of(clip: &Value, detail: Detail) -> Value {
    let start = clip["start"].as_f64().unwrap_or(0.0);
    let duration = clip["duration"].as_f64().unwrap_or(0.0);
    let mut out = Map::new();
    out.insert("id".into(), clip["id"].clone());
    out.insert("kind".into(), clip["kind"].clone());
    out.insert("track".into(), clip["trackId"].clone());
    out.insert("start".into(), json!(round(start, 4)));
    out.insert("duration".into(), json!(round(duration, 4)));
    out.insert("end".into(), json!(round(start + duration, 4)));
    if let Some(name) = clip["name"].as_str().filter(|name| !name.is_empty()) {
        out.insert("name".into(), json!(name));
    }
    if let Some(media) = clip["mediaId"].as_str().filter(|media| !media.is_empty()) {
        out.insert("media".into(), json!(media));
        out.insert(
            "sourceStart".into(),
            json!(round(clip["sourceStart"].as_f64().unwrap_or(0.0), 4)),
        );
    }
    if let Some(text) = clip.pointer("/text/content") {
        out.insert("text".into(), text.clone());
    }
    // Words in a look of their own, as the document has them: characters
    // into the text, and only the fields each overrides.
    if let Some(runs) = clip
        .pointer("/text/runs")
        .filter(|runs| runs.as_array().is_some_and(|runs| !runs.is_empty()))
    {
        out.insert("textRuns".into(), runs.clone());
    }
    if let Some(shape) = clip.pointer("/shape/kind") {
        out.insert("shape".into(), shape.clone());
    }
    if let Some(text) = clip.get("text").filter(|value| !value.is_null()) {
        out.insert("textStyle".into(), text.clone());
    }
    if let Some(shape) = clip.get("shape").filter(|value| !value.is_null()) {
        out.insert("shapeStyle".into(), shape.clone());
    }
    for (key, default) in [
        ("speed", 1.0),
        ("volume", 1.0),
        ("opacity", 1.0),
        ("scale", 1.0),
        ("offsetX", 0.0),
        ("offsetY", 0.0),
        ("rotation", 0.0),
        ("fadeIn", 0.0),
        ("fadeOut", 0.0),
    ] {
        if let Some(value) = clip[key].as_f64()
            && (value - default).abs() > 1e-9
        {
            out.insert(key.into(), json!(round(value, 4)));
        }
    }
    if clip["muted"] == json!(true) {
        out.insert("muted".into(), json!(true));
    }
    for (key, default) in [("stretchX", 1.0), ("stretchY", 1.0)] {
        if let Some(value) = clip[key].as_f64()
            && (value - default).abs() > 1e-9
        {
            out.insert(key.into(), json!(round(value, 4)));
        }
    }
    for key in ["flipH", "flipV", "preservePitch"] {
        if clip[key].is_boolean() && clip[key] != json!(key == "preservePitch") {
            out.insert(key.into(), clip[key].clone());
        }
    }
    if clip["blend"]
        .as_str()
        .is_some_and(|blend| !blend.is_empty())
    {
        out.insert("blend".into(), clip["blend"].clone());
    }
    for (key, name) in [("videoEffects", "effects"), ("filters", "audioFilters")] {
        let ids: Vec<Value> = clip[key]
            .as_array()
            .map(|chain| chain.iter().map(|link| link["id"].clone()).collect())
            .unwrap_or_default();
        if !ids.is_empty() {
            out.insert(name.into(), Value::Array(ids));
            out.insert(key.into(), clip[key].clone());
        }
    }
    for key in [
        "crop",
        "mask",
        "stabilize",
        "speedCurve",
        "audioStream",
        "detachedFrom",
        "transitionIn",
        "background",
        "enhanced",
        "keys",
    ] {
        if let Some(value) = clip.get(key).filter(|value| !value.is_null()) {
            let nonempty = value.as_array().is_none_or(|items| !items.is_empty());
            if nonempty {
                out.insert(key.into(), value.clone());
            }
        }
    }
    if let Some(cutout) = clip.get("cutout").filter(|value| !value.is_null()) {
        out.insert("cutoutSettings".into(), cutout.clone());
    }
    if let Some(keys) = clip["keys"].as_array().filter(|keys| !keys.is_empty()) {
        let mut properties: Vec<Value> = Vec::new();
        for key in keys {
            if !properties.contains(&key["property"]) {
                properties.push(key["property"].clone());
            }
        }
        out.insert("keyframed".into(), Value::Array(properties));
        // The rides themselves, only when asked for: the numbers that
        // placed them, so a ride can be read back and rebased. Bounded by
        // [`KEYS_SHOWN`], with the cut said beside it, so a document keyed
        // frame by frame still reads as a bounded reply.
        if detail == Detail::Keys {
            let (rides, cut) = keys_of(keys);
            out.insert("keys".into(), rides);
            if let Some(cut) = cut {
                out.insert("keysCut".into(), cut);
            }
        }
    }
    if clip.get("cutout").is_some_and(|cutout| !cutout.is_null()) {
        out.insert("cutout".into(), json!(true));
    }
    // The comp a motion clip shows, with the file and cache key an agent
    // needs to re-author or re-bake exactly this card: the motion tools
    // take `comp` by that name, and without it here a chat that wants to
    // change one card's animation cannot even name it.
    if let Some(motion) = clip.get("motion").filter(|motion| !motion.is_null()) {
        let mut card = Map::new();
        if let Some(comp) = motion["comp"].as_str().filter(|comp| !comp.is_empty()) {
            card.insert("comp".into(), json!(comp));
        }
        if let Some(hash) = motion["hash"].as_str().filter(|hash| !hash.is_empty()) {
            card.insert("hash".into(), json!(hash));
        }
        if let Some(engine) = motion["engine"]
            .as_str()
            .filter(|engine| !engine.is_empty())
        {
            card.insert("engine".into(), json!(engine));
        }
        if !card.is_empty() {
            out.insert("motion".into(), Value::Object(card));
        }
    }
    Value::Object(out)
}

/// How many keys of one property the `keys` detail shows. A clip's keys
/// are sorted by `at`, so the ones kept are the ride's shape from its
/// start; a property keyed past this says how many were cut, and
/// `project_get` still has every one.
const KEYS_SHOWN: usize = 64;

/// One clip's rides: each keyed property to its keys, `{at, value, ease}`
/// (the same numbers `setClipKey` placed, rounded like the rest of the
/// summary). A property keyed past [`KEYS_SHOWN`] is cut and counted in
/// the second value, so the read-back stays bounded and honest.
fn keys_of(keys: &[Value]) -> (Value, Option<Value>) {
    let mut rides: Map<String, Value> = Map::new();
    let mut cut: Map<String, Value> = Map::new();
    for key in keys {
        let Some(property) = key["property"].as_str() else {
            continue;
        };
        let ride = rides
            .entry(property.to_owned())
            .or_insert_with(|| Value::Array(Vec::new()));
        let Some(held) = ride.as_array_mut() else {
            continue;
        };
        if held.len() < KEYS_SHOWN {
            held.push(key_of(key));
        } else {
            let count = cut
                .get(property)
                .and_then(Value::as_u64)
                .unwrap_or_default()
                + 1;
            cut.insert(property.to_owned(), json!(count));
        }
    }
    (
        Value::Object(rides),
        (!cut.is_empty()).then_some(Value::Object(cut)),
    )
}

/// One key, as the read-back: where in the clip (a fraction of it) and
/// the value there, with the ease the engine plays it through when the
/// document carries one.
fn key_of(key: &Value) -> Value {
    let mut out = Map::new();
    out.insert(
        "at".into(),
        json!(round(key["at"].as_f64().unwrap_or(0.0), 4)),
    );
    out.insert(
        "value".into(),
        json!(round(key["value"].as_f64().unwrap_or(0.0), 4)),
    );
    if let Some(ease) = key.get("ease").filter(|ease| !ease.is_null()) {
        out.insert("ease".into(), ease.clone());
    }
    Value::Object(out)
}

fn media_of(item: &Value) -> Value {
    let mut out = json!({
        "id": item["id"],
        "name": item["name"],
        "kind": item["kind"],
        "path": item["path"],
    });
    if let Some(duration) = item["duration"].as_f64() {
        out["duration"] = json!(round(duration, 3));
    }
    if item["width"].is_number() {
        out["width"] = item["width"].clone();
        out["height"] = item["height"].clone();
    }
    if item["hasAudio"] == json!(true) {
        out["hasAudio"] = json!(true);
    }
    if item["placeholder"] == json!(true) {
        out["placeholder"] = json!(true);
    }
    for key in ["audioTracks", "colorRange", "colorSpace", "origin"] {
        if let Some(value) = item.get(key).filter(|value| !value.is_null()) {
            let nonempty = value.as_array().is_none_or(|items| !items.is_empty());
            if nonempty {
                out[key] = value.clone();
            }
        }
    }
    out
}

fn round(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_reads_as_the_active_timeline_in_time_order() {
        let view = json!({
            "project": {
                "media": [{ "id": "m1", "name": "a.mp4", "kind": "video", "path": "/a.mp4",
                            "duration": 12.5, "width": 1920, "height": 1080, "hasAudio": true }],
                "activeTimelineId": "tl2",
                "timelines": [
                    { "id": "tl1", "name": "One", "tracks": [], "clips": [] },
                    { "id": "tl2", "name": "Two",
                      "tracks": [{ "id": "t1", "visible": true, "muted": false },
                                 { "id": "t2", "visible": false, "muted": true }],
                      "clips": [
                        { "id": "c2", "kind": "text", "trackId": "t1", "start": 4.0, "duration": 2.0,
                          "name": "Hi", "mediaId": "", "volume": 1.0, "opacity": 0.5, "speed": 1.0,
                          "muted": false, "text": { "content": "Hi" } },
                        { "id": "c1", "kind": "video", "trackId": "t2", "start": 0.0, "duration": 5.0,
                          "mediaId": "m1", "sourceStart": 1.0, "volume": 1.0, "opacity": 1.0, "speed": 2.0,
                          "stretchX": 1.2, "flipH": true, "preservePitch": false,
                          "crop": { "left": 0.1 }, "mask": { "shape": "circle", "width": 0.5 },
                          "muted": true,
                          "cutout": { "mode": "custom", "feather": 0.1 },
                          "stabilize": { "smoothness": 0.7 },
                          "videoEffects": [{ "id": "concat.warm", "params": { "amount": 0.4 } }],
                          "keys": [{ "property": "scale", "at": 0.0, "value": 1.0 },
                                   { "property": "scale", "at": 1.0, "value": 2.0 }] }
                      ] }
                ]
            },
            "canUndo": true, "canRedo": false,
            "settings": { "name": "P", "width": 1920, "height": 1080, "rateNum": 30000, "rateDen": 1001 },
            "createdId": "c2"
        });
        let summary = super::view(&view);
        assert_eq!(summary["project"]["fps"], 29.97);
        assert_eq!(summary["timeline"]["id"], "tl2");
        assert_eq!(summary["timeline"]["duration"], 6.0);
        assert_eq!(summary["createdId"], "c2");
        assert_eq!(summary["timelines"].as_array().map(Vec::len), Some(2));
        let clips = summary["timeline"]["clips"].as_array().expect("clips");
        assert_eq!(clips[0]["id"], "c1", "time order");
        assert_eq!(clips[0]["speed"], 2.0);
        assert_eq!(clips[0]["effects"], json!(["concat.warm"]));
        assert_eq!(clips[0]["videoEffects"][0]["params"]["amount"], 0.4);
        assert_eq!(clips[0]["keys"][1]["value"], 2.0);
        assert_eq!(clips[0]["stretchX"], 1.2);
        assert_eq!(clips[0]["mask"]["shape"], "circle");
        assert_eq!(clips[0]["cutout"], true);
        assert_eq!(clips[0]["cutoutSettings"]["mode"], "custom");
        assert_eq!(clips[0]["stabilize"]["smoothness"], 0.7);
        assert_eq!(clips[0]["crop"]["left"], 0.1);
        assert_eq!(clips[0]["flipH"], true);
        assert_eq!(clips[0]["preservePitch"], false);
        assert_eq!(clips[0]["muted"], true);
        assert_eq!(clips[0]["keyframed"], json!(["scale"]));
        assert!(
            clips[0].get("keys").is_none(),
            "the default summary leaves the rides out"
        );
        assert!(clips[0].get("volume").is_none(), "a default is left out");
        assert_eq!(clips[1]["text"], "Hi");
        assert_eq!(clips[1]["opacity"], 0.5);
        assert!(clips[1].get("muted").is_none(), "a default is left out");
        assert!(clips[1].get("media").is_none());
        let tracks = summary["timeline"]["tracks"].as_array().expect("tracks");
        assert_eq!(
            tracks[1],
            json!({ "id": "t2", "index": 1, "hidden": true, "muted": true })
        );
        assert_eq!(summary["media"][0]["hasAudio"], true);
    }

    /// `detail: "keys"`: the rides an agent placed come back as the
    /// numbers that placed them - `{at, value, ease}` per property - while
    /// the default summary stays the names (A9-6).
    #[test]
    fn detail_keys_reads_the_rides_back() {
        let view = json!({
            "project": {
                "media": [],
                "activeTimelineId": "tl1",
                "timelines": [
                    { "id": "tl1", "name": "One",
                      "tracks": [{ "id": "t1", "visible": true, "muted": false }],
                      "clips": [
                        { "id": "c1", "kind": "video", "trackId": "t1", "start": 0.0, "duration": 5.0,
                          "mediaId": "m1", "volume": 1.0, "opacity": 1.0, "speed": 1.0,
                          "keys": [
                              { "property": "scale", "at": 0.0, "value": 1.0,
                                "ease": [0.16, 1.0, 0.3, 1.0] },
                              { "property": "scale", "at": 1.0, "value": 1.04,
                                "ease": [0.16, 1.0, 0.3, 1.0] },
                              { "property": "opacity", "at": 0.5, "value": 0.9 }
                          ] }
                      ] }
                ]
            },
            "canUndo": true, "canRedo": false,
            "settings": { "name": "P", "width": 1920, "height": 1080, "rateNum": 30, "rateDen": 1 }
        });
        let summary = super::view_keys(&view);
        let clips = summary["timeline"]["clips"].as_array().expect("clips");
        assert_eq!(clips[0]["keyframed"], json!(["scale", "opacity"]));
        assert_eq!(
            clips[0]["keys"],
            json!({
                "scale": [
                    { "at": 0.0, "value": 1.0, "ease": [0.16, 1.0, 0.3, 1.0] },
                    { "at": 1.0, "value": 1.04, "ease": [0.16, 1.0, 0.3, 1.0] }
                ],
                "opacity": [{ "at": 0.5, "value": 0.9 }]
            })
        );
        // The default is unchanged: the names only, so nothing an agent
        // has not asked for grows the reply.
        let plain = super::view(&view);
        let plain_clips = plain["timeline"]["clips"].as_array().expect("clips");
        assert_eq!(plain_clips[0]["keyframed"], json!(["scale", "opacity"]));
        assert!(
            plain_clips[0].get("keys").is_none(),
            "values only when asked"
        );
    }

    /// A ride keyed past the cap is cut there, with the cut said beside
    /// it - a bounded reply that says what it left out, not one that
    /// quietly truncates.
    #[test]
    fn a_ride_keyed_past_the_cap_is_cut_with_the_cut_said() {
        let mut keys: Vec<Value> = Vec::new();
        for index in 0..KEYS_SHOWN + 6 {
            keys.push(json!({
                "property": "scale", "at": index as f64 / 100.0,
                "value": 1.0 + index as f64 / 100.0
            }));
        }
        keys.push(json!({ "property": "opacity", "at": 0.5, "value": 0.9 }));
        let view = json!({
            "project": {
                "media": [],
                "activeTimelineId": "tl1",
                "timelines": [
                    { "id": "tl1", "name": "One",
                      "tracks": [{ "id": "t1", "visible": true, "muted": false }],
                      "clips": [
                        { "id": "c1", "kind": "video", "trackId": "t1", "start": 0.0, "duration": 5.0,
                          "mediaId": "m1", "volume": 1.0, "opacity": 1.0, "speed": 1.0,
                          "keys": keys }
                      ] }
                ]
            },
            "canUndo": false, "canRedo": false,
            "settings": { "name": "P", "width": 1920, "height": 1080, "rateNum": 30, "rateDen": 1 }
        });
        let summary = super::view_keys(&view);
        let clip = &summary["timeline"]["clips"][0];
        let ride = clip["keys"]["scale"].as_array().expect("the scale ride");
        assert_eq!(ride.len(), KEYS_SHOWN, "the ride is capped, not the reply");
        assert_eq!(clip["keysCut"], json!({ "scale": 6 }), "the cut is said");
        assert_eq!(
            clip["keys"]["opacity"].as_array().map(Vec::len),
            Some(1),
            "a ride inside the cap is whole"
        );
    }
}
