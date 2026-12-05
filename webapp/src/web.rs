// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The browser's own storage: where a browser keeps a web project, the
//! same way a desk keeps one in a folder. The desktop's projects live in
//! folders under a manifest; a browser has no folders, and `localStorage`
//! is the desk-side of that difference and the whole of it - a project's
//! document is the same `concat-project` JSON either side.

/// One of the browser's kept values, if it is there.
pub fn storage_get(key: &str) -> Option<String> {
    let window = web_sys::window()?;
    let storage = window.local_storage().ok()??;
    storage.get_item(key).ok().flatten()
}

/// Puts `value` under `key`, for this origin, past this visit.
pub fn storage_set(key: &str, value: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(Some(storage)) = window.local_storage() else {
        return;
    };
    let _ = storage.set_item(key, value);
}

/// Drops the value under `key`, if it is there.
pub fn storage_remove(key: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(Some(storage)) = window.local_storage() else {
        return;
    };
    let _ = storage.remove_item(key);
}

/// The moment now, in the milliseconds since the epoch: what a project's
/// "2 hours ago" is measured from - the same clock the desktop's
/// `when_phrase` reads.
pub fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// Opens one of the launch screen's links in a new tab, the way the
/// desktop opens it in the platform's browser.
pub fn open_link(url: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.open_with_url_and_target(url, "_blank");
    }
}
