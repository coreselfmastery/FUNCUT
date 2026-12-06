// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The desktop editor window itself, running in a browser: the same
//! Slint GUI the `concat` binary shows on a desk - the same `.slint`
//! tree, the same fonts, the same locales, the same project model -
//! compiled to WebAssembly. What this crate replaces is only the native
//! shell (the winit window, the engine's processes, the disk), never
//! the GUI: a project made here is a project the desktop app opens,
//! kept in the browser's own storage where a desk keeps one in a
//! folder.

#![allow(missing_docs)]

mod dock;
mod fonts;
mod i18n;
mod studio;
mod web;

#[allow(missing_docs)]
mod ui {
    slint::include_modules!();
}

use std::cell::RefCell;
use std::rc::Rc;

use slint::{ModelRc, SharedString, VecModel};
use studio::{Models, Studio};
use ui::*;
use wasm_bindgen::prelude::*;

/// Where the browser keeps the interface's own choices: the language,
/// the theme, the accent.
const SETTINGS_KEY: &str = "funcut.settings";

/// The interface's own choices, kept between visits.
#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, Default)]
struct Kept {
    lang: Option<String>,
    dark: Option<bool>,
    accent: Option<i32>,
}

thread_local! {
    static STUDIO: RefCell<Studio> = RefCell::new(Studio::default());
    static MODELS: Models = Models::default();
    static KEPT: RefCell<Kept> = const { RefCell::new(Kept::default()) };
    /// The window this run's callbacks answer to, from the moment
    /// `start` first builds it until the page goes away.
    static APP: RefCell<slint::Weak<App>> = RefCell::new(slint::Weak::default());
}

/// Runs `f` over the studio, the window and the models, and republishes:
/// what a callback changes, the window shows.
fn with_app(f: impl FnOnce(&mut Studio, &App, &Models)) {
    let Some(app) = APP.with(|slot| slot.borrow().upgrade()) else {
        return;
    };
    STUDIO.with(|cell| {
        MODELS.with(|models| {
            let mut studio = cell.borrow_mut();
            f(&mut studio, &app, models);
            studio.publish(&app, models);
        });
    });
}

/// Publishes the studio's whole state once, without changing it.
fn publish(app: &App) {
    STUDIO.with(|cell| {
        MODELS.with(|models| {
            let studio = cell.borrow();
            studio.publish(app, models);
        });
    });
}

/// The browser entry point: called by the generated JS when the page
/// loads. Creates the same window the desktop creates and runs the same
/// event loop, on the page's canvas.
#[wasm_bindgen(start)]
pub fn start() -> Result<(), slint::PlatformError> {
    // The same fonts the desktop registers, before any window exists:
    // the base faces and the script fallbacks, exactly as the desk has
    // them.
    fonts::register();

    // The interface's own choices, kept from the last visit: the
    // language the words read in, and the theme they read by.
    let kept = web::storage_get(SETTINGS_KEY)
        .and_then(|text| serde_json::from_str::<Kept>(&text).ok())
        .unwrap_or_default();
    let lang = kept
        .lang
        .clone()
        .unwrap_or_else(|| i18n::ENGLISH.to_owned());
    i18n::select(&lang);
    KEPT.with(|slot| *slot.borrow_mut() = kept);

    let app = App::new()?;
    APP.with(|slot| *slot.borrow_mut() = app.as_weak());

    // The projects grid, read from the browser's storage before the
    // first frame.
    STUDIO.with(|cell| cell.borrow_mut().load_recents());

    // The models, handed over once: a fresh model is a reset, and a
    // reset rebuilds every row that hangs off it.
    MODELS.with(|models| {
        let editor = app.global::<Editor>();
        editor.set_timeline_tabs(ModelRc::from(models.timeline_tabs.clone()));
        editor.set_tracks(ModelRc::from(models.tracks.clone()));
        editor.set_seats(ModelRc::from(models.seats.clone()));
        editor.set_dividers(ModelRc::from(models.dividers.clone()));
        app.set_recents(ModelRc::from(models.recents.clone()));
        app.set_app_menu_items(ModelRc::from(models.bar.clone()));
    });

    // Settings > About's block, gathered once: what the About page of a
    // web build honestly says.
    {
        let facts = [
            ("FUNCUT", "0.2.8"),
            ("Edition", "The browser build of the desktop editor window"),
            (
                "GUI",
                "The desktop's own .slint tree, compiled to WebAssembly",
            ),
            ("Renderer", "FemtoVG (WebGL) - the desktop ships Skia"),
            (
                "Engine",
                "The web build carries the project document; media, AI and \
                 export run in the desktop app",
            ),
        ];
        app.set_system_report(
            facts
                .iter()
                .map(|(label, value)| format!("{label}: {value}"))
                .collect::<Vec<_>>()
                .join("\n")
                .into(),
        );
        app.set_system_facts(ModelRc::from(Rc::new(VecModel::from(
            facts
                .into_iter()
                .map(|(label, value)| SystemFactData {
                    label: label.into(),
                    value: value.into(),
                })
                .collect::<Vec<_>>(),
        ))));
    }

    // The ladders' labels, handed over once, exactly as the desk hands
    // them over: the shapes carry their ratio, and a size and a rate
    // are words and nothing else.
    app.set_start_aspects(ModelRc::from(Rc::new(VecModel::from(
        studio::ASPECTS
            .iter()
            .map(|(label, w, h)| ChipOption {
                label: SharedString::from(*label),
                ratio: *w as f32 / *h as f32,
            })
            .collect::<Vec<_>>(),
    ))));
    app.set_start_sizes(ModelRc::from(Rc::new(VecModel::from(
        studio::SIZES
            .iter()
            .map(|(label, _)| ChipOption {
                label: SharedString::from(*label),
                ratio: 0.0,
            })
            .collect::<Vec<_>>(),
    ))));
    app.set_start_rates(ModelRc::from(Rc::new(VecModel::from(
        studio::RATES
            .iter()
            .map(|(label, _, _)| ChipOption {
                label: SharedString::from(*label),
                ratio: 0.0,
            })
            .collect::<Vec<_>>(),
    ))));
    app.set_app_version("0.2.8".into());
    app.set_can_drop(false);
    app.set_own_window_buttons(true);
    app.set_phone(false);

    // The languages Settings offers, named as each names itself.
    app.set_languages(ModelRc::from(Rc::new(VecModel::from(
        i18n::languages()
            .iter()
            .map(|(_, name)| SharedString::from(name.as_str()))
            .collect::<Vec<_>>(),
    ))));

    // The interface's words. Every `I18n.t` in the tree asks here by
    // its key; the answer is the active locale's line, else the
    // English - the desktop's own wiring, unchanged.
    {
        let words = app.global::<I18n>();
        words.on_lookup(|_, key| i18n::t(&key).into());
        words.on_lookup1(|_, key, a| i18n::tf(&key, &[&a]).into());
        words.on_lookup2(|_, key, a, b| i18n::tf(&key, &[&a, &b]).into());
        words.on_lookup_upper(|_, key| i18n::t(&key).to_uppercase().into());
        words.set_lang(lang.into());
    }

    // The theme the last visit kept, and the accent it kept with it.
    {
        let theme = app.global::<Theme>();
        theme.set_dark(KEPT.with(|kept| kept.borrow().dark.unwrap_or(true)));
        theme.set_accent_choice(KEPT.with(|kept| kept.borrow().accent.unwrap_or(0)));
    }

    wire(&app);

    // Everything the window shows, once, before the first frame.
    publish(&app);

    app.run()
}

/// What one kept choice costs to change: write the whole `Kept` back.
fn keep(change: impl FnOnce(&mut Kept)) {
    KEPT.with(|held| {
        let mut kept = held.borrow_mut();
        change(&mut kept);
        if let Ok(text) = serde_json::to_string(&*kept) {
            web::storage_set(SETTINGS_KEY, &text);
        }
    });
}

/// Opens the settings sheet, on whichever pane's verb asked for it.
fn open_settings(app: &App) {
    let language = KEPT.with(|kept| {
        kept.borrow()
            .lang
            .clone()
            .unwrap_or_else(|| i18n::ENGLISH.to_owned())
    });
    let held = i18n::languages()
        .iter()
        .position(|(code, _)| *code == language)
        .map_or(0, |index| index as i32);
    app.set_settings(SettingsData {
        open: true,
        tab: 0,
        language: held,
        log_level: 2,
        playhead_stops: true,
        proxies: true,
        proxy_scrub: true,
        proxy_codec: 0,
        gpu: true,
        gpu_switchable: false,
        magnetic: false,
        ..SettingsData::default()
    });
}

/// Wires every callback the window exposes to the studio's browser
/// twin: the launch screen, the menus, the settings and the sheets,
/// each answered to the parts a browser can honor.
fn wire(app: &App) {
    // ── the launch screen ──
    app.on_start_compose(|| {
        with_app(|state, _, _| {
            state.start.composing = true;
        });
    });
    app.on_start_dismiss(|| {
        with_app(|state, _, _| {
            state.start.composing = false;
            state.start.error.clear();
        });
    });
    app.on_start_name_edited(|name| {
        with_app(|state, _, _| {
            state.start.name = name.to_string();
        });
    });
    app.on_start_location_edited(|path| {
        with_app(|state, _, _| {
            state.start.location = path.to_string();
        });
    });
    app.on_start_browse(|| {
        // A browser has no folders to pick: its own storage is where a
        // web project goes.
        with_app(|state, _, _| {
            state.notify(
                "The browser build keeps its projects in this browser's own storage.",
                false,
            );
        });
    });
    app.on_start_aspect_changed(|index| {
        with_app(|state, _, _| {
            state.start.aspect = (index.max(0) as usize).min(studio::ASPECTS.len() - 1);
        });
    });
    app.on_start_size_changed(|index| {
        with_app(|state, _, _| {
            let index = (index.max(0) as usize).min(studio::SIZES.len());
            if index == studio::SIZES.len() && !state.start.custom_frame_on() {
                state.start.custom_size = state.start.frame();
            }
            state.start.size = index;
        });
    });
    app.on_start_rate_changed(|index| {
        with_app(|state, _, _| {
            let index = (index.max(0) as usize).min(studio::RATES.len());
            if index == studio::RATES.len() && !state.start.custom_rate_on() {
                state.start.custom_rate = state.start.rate();
            }
            state.start.rate = index;
        });
    });
    app.on_start_custom_width_edited(|width| {
        with_app(|state, _, _| {
            state.start.custom_size = studio::custom_frame(width, state.start.custom_size.1 as f32);
        });
    });
    app.on_start_custom_height_edited(|height| {
        with_app(|state, _, _| {
            state.start.custom_size =
                studio::custom_frame(state.start.custom_size.0 as f32, height);
        });
    });
    app.on_start_custom_fps_edited(|fps| {
        with_app(|state, _, _| {
            state.start.custom_rate = studio::custom_rate(f64::from(fps));
        });
    });
    app.on_start_dismiss_error(|| {
        with_app(|state, _, _| {
            state.start.error.clear();
        });
    });
    app.on_start_create(|| {
        with_app(|state, _, _| {
            state.create();
        });
    });
    app.on_start_open(|| {
        with_app(|state, _, _| {
            state.notify(
                "Pick a project from the list - the browser build's projects are all here.",
                false,
            );
        });
    });
    app.on_start_open_recent(|path| {
        with_app(|state, _, _| {
            state.open_recent(&path);
        });
    });
    app.on_start_forget_recent(|path| {
        with_app(|state, _, _| {
            state.forget_recent(&path);
        });
    });
    app.on_start_reveal_recent(|_| {
        with_app(|state, _, _| {
            state.notify(
                "A browser has no folder to show - the project is in this browser's storage.",
                false,
            );
        });
    });
    app.on_start_search_edited(|query| {
        with_app(|state, _, _| {
            state.start.query = query.to_string();
        });
    });
    app.on_start_sort_changed(|sort| {
        with_app(|state, _, _| {
            state.start.sort = sort;
        });
    });
    app.on_start_link(|name| {
        // The same places the desktop's launch screen links to, by the
        // same names.
        let site = "https://concat.standalones.org";
        let repository = "https://github.com/jub0t/Concat";
        let url = match name.as_str() {
            "guides" => Some(format!("{site}/guides/")),
            "first-edit" => Some(format!("{site}/guides/first-edit/")),
            "report" => Some(format!("{site}/guides/report-a-problem/")),
            "github" => Some(repository.to_owned()),
            "discord" => Some("https://discord.gg/DVuPfpXfqP".to_owned()),
            "release-notes" => Some(format!(
                "{repository}/releases/tag/v{}",
                env!("CARGO_PKG_VERSION")
            )),
            _ => None,
        };
        if let Some(url) = url {
            web::open_link(&url);
        }
    });

    // ── the title bar ──
    // A browser cannot drag, minimise or maximise its own window from
    // inside the page; the buttons stay - the desktop's strip is the
    // web's - and the gestures answer honestly.
    app.on_titlebar_begin_drag(|| {});
    app.on_titlebar_toggle_maximize(|| {});
    app.on_titlebar_minimize(|| {});
    app.on_titlebar_close(|| {
        with_app(|state, _, _| {
            state.close();
        });
    });

    // ── the title bar's menus ──
    app.on_menu_opened(|index| {
        with_app(|state, _, _| {
            state.open_menu = index;
            state.menu_bar_token += 1;
        });
    });
    app.on_app_menu_selected(|action| {
        match action.as_str() {
            // The launch screen, where the projects grid is.
            "open" => with_app(|state, _, _| {
                state.close();
            }),
            "save" => with_app(|state, _, _| {
                if state.save_project() {
                    state.notify("Project saved - in this browser's storage.", false);
                }
            }),
            "import" => with_app(|state, _, _| {
                state.notify(
                    "The browser build cannot import media yet - the desktop app imports and edits it.",
                    true,
                );
            }),
            "export" => with_app(|state, _, _| {
                state.notify(
                    "Export runs the engine's FFmpeg - install the desktop app from Releases to render.",
                    true,
                );
            }),
            "template" => with_app(|state, _, _| {
                state.notify("Templates are saved by the desktop app.", true);
            }),
            "speech" => with_app(|state, _, _| {
                state.notify(
                    "Text-to-speech runs the engine's voices - the desktop app speaks.",
                    true,
                );
            }),
            "clear-cache" => with_app(|state, _, _| {
                state.notify("The browser build keeps nothing but projects.", false);
            }),
            "settings" => with_app(|_, app, _| {
                open_settings(app);
            }),
            "close-project" | "close-window" => with_app(|state, _, _| {
                state.close();
            }),
            _ => {}
        }
    });

    // ── the settings sheet ──
    app.on_open_settings(|| {
        with_app(|_, app, _| {
            open_settings(app);
        });
    });
    app.on_settings_closed(|| {
        with_app(|_, app, _| {
            let mut sheet = app.get_settings();
            sheet.open = false;
            app.set_settings(sheet);
        });
    });
    app.on_settings_page_changed(|index| {
        with_app(|_, app, _| {
            let mut sheet = app.get_settings();
            sheet.tab = index;
            app.set_settings(sheet);
        });
    });
    app.on_settings_language_changed(|index| {
        let Some((code, _)) = i18n::languages().get(index.max(0) as usize) else {
            return;
        };
        i18n::select(code);
        keep(|kept| kept.lang = Some(code.clone()));
        with_app(|_, app, _| {
            app.global::<I18n>().set_lang(code.as_str().into());
        });
    });
    app.on_settings_theme_changed(|dark| {
        keep(|kept| kept.dark = Some(dark));
        with_app(|_, app, _| {
            app.global::<Theme>().set_dark(dark);
        });
    });
    app.on_settings_accent_changed(|index| {
        keep(|kept| kept.accent = Some(index));
        with_app(|_, app, _| {
            app.global::<Theme>().set_accent_choice(index);
        });
    });

    // ── the export sheet: the engine's render, answered honestly ──
    app.on_export_clicked(|| {
        with_app(|state, _, _| {
            state.notify(
                "Export runs the engine's FFmpeg - install the desktop app from Releases to render.",
                true,
            );
        });
    });

    // ── the workspace's arrangement ──
    app.global::<Editor>()
        .on_workspace_resized(|width, height| {
            with_app(|state, _, models| {
                // A narrow window gets the compact dock, exactly as the
                // desktop's own rule: the monitor over the timeline, the
                // library and the inspector a switch away.
                state.set_compact(width);
                state.workspace_resized(width, height, models);
            });
        });
}
