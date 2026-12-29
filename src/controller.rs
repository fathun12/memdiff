use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use memdiff_core::aob;
use memdiff_core::diff::{Jump, diff, jump, overlaps};
use memdiff_core::export::{self, Entry, hex};
use memdiff_core::model::{Change, DiffError, Kind, Section, Snapshot};
use memdiff_core::settings::{Hotkey, Settings};
use memdiff_win::clipboard;
use memdiff_win::hotkey::{self, Listener};
use memdiff_win::memory::{peek, snapshot};
use memdiff_win::process::{self, Error};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::state::State;
use crate::{Api, App, Bind, Item, Row};

type Shared = Arc<Mutex<State>>;
type Failure = (i32, String);

fn model<T: Clone + 'static>(list: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(list))
}

fn failure(error: Error) -> Failure {
    match error {
        Error::AccessDenied => (1, String::new()),
        Error::ProcessGone => (2, String::new()),
        Error::ModuleNotFound => (3, String::new()),
        Error::InvalidImage => (4, String::new()),
        Error::ReadFailed(offset) => (5, format!("+{offset:X}")),
        Error::AntiCheat(name) => (6, name),
    }
}

fn mismatch(error: DiffError) -> Failure {
    match error {
        DiffError::DifferentSession => (7, String::new()),
        DiffError::DifferentLayout => (8, String::new()),
    }
}

fn resolve(pid: u32, jump: Jump) -> Option<u64> {
    match jump {
        Jump::Direct(address) => Some(address),
        Jump::Indirect(pointer) => peek(pid, pointer, 8)
            .and_then(|bytes| bytes.try_into().ok())
            .map(u64::from_le_bytes),
    }
}

fn follow(pid: u32, start: u64) -> (String, Option<String>) {
    let mut address = start;
    let mut path = format!("{address:X}");
    let mut code = peek(pid, address, 256);
    for _ in 0..4 {
        let Some(next) = code.as_ref().and_then(|bytes| {
            let here = Section {
                rva: 0,
                data: bytes.clone(),
            };
            jump(&[here], address, 0).and_then(|found| resolve(pid, found))
        }) else {
            break;
        };
        address = next;
        path.push_str(&format!(" → {address:X}"));
        code = peek(pid, address, 256);
    }
    (path, code.map(|bytes| hex(&bytes)))
}

fn entry(
    original: &Snapshot,
    shot: &Snapshot,
    feature: &str,
    change: &Change,
    touches_setup: bool,
) -> Entry {
    let pattern = aob::build(&original.sections, change.rva);
    let target = match change.kind {
        Kind::JumpRel | Kind::JumpIndirect => jump(&shot.sections, shot.base, change.rva)
            .and_then(|found| resolve(shot.pid, found)),
        Kind::Nop | Kind::Patch => None,
    };
    let (hook_target, hook_code): (Option<String>, Option<Option<String>>) =
        target.map(|t| follow(shot.pid, t)).unzip();
    Entry {
        feature: feature.into(),
        module: shot.module.clone(),
        rva: change.rva,
        kind: change.kind,
        before: hex(&change.before),
        after: hex(&change.after),
        aob_offset: pattern.as_ref().map_or(0, |p| p.offset),
        aob: pattern.map(|p| p.to_string()),
        hook_target,
        hook_code: hook_code.flatten(),
        touches_setup,
    }
}

fn short(text: &str) -> String {
    if text.len() > 71 {
        format!("{} …", &text[..71])
    } else {
        text.into()
    }
}

fn row(e: &Entry) -> Row {
    Row {
        feature: e.feature.as_str().into(),
        place: format!("{}+{:X}", e.module, e.rva).into(),
        before: short(&e.before).into(),
        after: short(&e.after).into(),
        kind: match e.kind {
            Kind::Nop => 0,
            Kind::JumpRel => 1,
            Kind::JumpIndirect => 2,
            Kind::Patch => 3,
        },
        prep: e.touches_setup,
        aob: e
            .aob
            .as_ref()
            .map_or(String::new(), |a| format!("AOB +{}: {a}", e.aob_offset))
            .into(),
        hook: e
            .hook_target
            .as_ref()
            .map_or(String::new(), |t| {
                let code = e.hook_code.as_deref().map(short).unwrap_or_default();
                format!("→ {t}: {code}")
            })
            .into(),
    }
}

fn sync(app: &App, state: &State) {
    let api = app.global::<Api>();
    api.set_prep(model(state.setup.iter().map(row).collect()));
    api.set_features(model(state.features.iter().map(row).collect()));
    api.set_target(state.module.as_str().into());
    api.set_has_a(state.a.is_some());
    api.set_has_b(state.b.is_some());
    api.set_last(state.last.map_or(-1, |n| n as i32));
}

fn report(app: &App, (code, detail): Failure) {
    let api = app.global::<Api>();
    api.set_error(code);
    api.set_detail(detail.into());
}

fn apply(state: &Shared, slot: i32, feature: &str, shot: Snapshot) -> Result<(), Failure> {
    let state = &mut *state.lock().unwrap();
    match slot {
        0 => {
            state.reset();
            state.a = Some(shot);
        }
        1 => {
            if let Some(a) = &state.a {
                state.prep = diff(a, &shot).map_err(mismatch)?;
                state.setup = state
                    .prep
                    .iter()
                    .map(|c| entry(a, &shot, "", c, false))
                    .collect();
                state.b = Some(shot);
                state.last = None;
            }
        }
        _ => {
            if let (Some(a), Some(b)) = (&state.a, &state.b) {
                let changes = diff(b, &shot).map_err(mismatch)?;
                for change in &changes {
                    let touched = overlaps(change, &state.prep);
                    state.features.push(entry(a, &shot, feature, change, touched));
                }
                state.last = Some(changes.len());
            }
        }
    }
    Ok(())
}

fn save(state: &State) -> std::io::Result<String> {
    let exe = std::env::current_exe()?;
    let folder = exe.with_file_name("exports");
    std::fs::create_dir_all(&folder)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let json = export::json(&state.setup, &state.features);
    let markdown = export::markdown(&state.setup, &state.features);
    std::fs::write(folder.join(format!("memdiff-{stamp}.json")), json)?;
    std::fs::write(folder.join(format!("memdiff-{stamp}.md")), markdown)?;
    Ok(folder.display().to_string())
}

fn settings_path() -> std::io::Result<std::path::PathBuf> {
    Ok(std::env::current_exe()?.with_file_name("settings.json"))
}

fn load() -> Settings {
    settings_path()
        .and_then(std::fs::read_to_string)
        .map(|text| Settings::parse(&text))
        .unwrap_or_default()
}

fn store(app: &App, settings: &Settings) {
    let saved = settings_path().and_then(|path| std::fs::write(path, settings.to_json()));
    app.global::<Api>().set_settings_failed(saved.is_err());
}

fn translate(app: &App, language: u8) {
    let code = if language == 1 { "en" } else { "" };
    let _ = slint::select_bundled_translation(code);
    app.global::<Api>().set_language(i32::from(language));
}

fn trigger(app: &App, slot: usize) {
    let api = app.global::<Api>();
    let ready = match slot {
        0 => !api.get_target().is_empty(),
        1 => api.get_has_a(),
        _ => api.get_has_b(),
    };
    if ready && !api.get_busy() {
        api.invoke_capture(slot as i32);
    }
}

fn listen(app: &App, settings: &Settings, listener: &mut Option<Listener>) {
    listener.take();
    let weak = app.as_weak();
    let started = hotkey::listen(settings.hotkeys, move |slot| {
        let _ = weak.upgrade_in_event_loop(move |app| trigger(&app, slot));
    });
    let failed = started.as_ref().is_none_or(|(_, failed)| *failed);
    *listener = started.map(|(active, _)| active);
    app.global::<Api>().set_hotkey_failed(failed);
}

fn preferences(app: &App) {
    let api = app.global::<Api>();
    let settings = Rc::new(RefCell::new(load()));
    let listener = Rc::new(RefCell::new(None));

    translate(app, settings.borrow().language);
    let binds = settings
        .borrow()
        .hotkeys
        .iter()
        .map(|h| Bind {
            mods: i32::from(h.modifiers),
            key: i32::from(h.key),
        })
        .collect();
    api.set_binds(model(binds));
    listen(app, &settings.borrow(), &mut listener.borrow_mut());

    let weak = app.as_weak();
    let shared = settings.clone();
    api.on_pick_language(move |language| {
        let Some(app) = weak.upgrade() else { return };
        let mut settings = shared.borrow_mut();
        settings.language = language as u8;
        translate(&app, settings.language);
        store(&app, &settings);
    });

    let weak = app.as_weak();
    api.on_pick_hotkey(move |slot, mods, key| {
        let Some(app) = weak.upgrade() else { return };
        let mut settings = settings.borrow_mut();
        let Some(hotkey) = settings.hotkeys.get_mut(slot as usize) else {
            return;
        };
        *hotkey = Hotkey {
            modifiers: mods as u8,
            key: key as u8,
        };
        app.global::<Api>()
            .get_binds()
            .set_row_data(slot as usize, Bind { mods, key });
        listen(&app, &settings, &mut listener.borrow_mut());
        store(&app, &settings);
    });
}

pub fn connect(app: &App) {
    let state = Shared::default();
    let api = app.global::<Api>();

    let weak = app.as_weak();
    api.on_refresh(move || {
        let Some(app) = weak.upgrade() else { return };
        let list = process::windowed()
            .into_iter()
            .filter(|p| p.pid != std::process::id())
            .map(|p| Item {
                id: p.pid as i32,
                label: format!("{}  ({})", p.title, p.pid).into(),
            })
            .collect();
        app.global::<Api>().set_processes(model(list));
    });

    let weak = app.as_weak();
    let shared = state.clone();
    api.on_pick_process(move |id| {
        let Some(app) = weak.upgrade() else { return };
        let api = app.global::<Api>();
        api.set_error(0);
        match process::modules(id as u32) {
            Ok(modules) => {
                let mut state = shared.lock().unwrap();
                state.reset();
                state.pid = Some(id as u32);
                state.module = modules.first().map(|m| m.name.clone()).unwrap_or_default();
                state.modules = modules;
                let list = state
                    .modules
                    .iter()
                    .enumerate()
                    .map(|(i, m)| Item { id: i as i32, label: m.name.as_str().into() })
                    .collect();
                api.set_modules(model(list));
                api.set_pid(id);
                api.set_module(0);
                sync(&app, &state);
            }
            Err(error) => report(&app, failure(error)),
        }
    });

    let weak = app.as_weak();
    let shared = state.clone();
    api.on_pick_module(move |index| {
        let Some(app) = weak.upgrade() else { return };
        let mut state = shared.lock().unwrap();
        let Some(name) = state.modules.get(index as usize).map(|m| m.name.clone()) else {
            return;
        };
        state.reset();
        state.module = name;
        app.global::<Api>().set_module(index);
        sync(&app, &state);
    });

    let weak = app.as_weak();
    let shared = state.clone();
    api.on_capture(move |slot| {
        let Some(app) = weak.upgrade() else { return };
        let api = app.global::<Api>();
        let (pid, module) = {
            let state = shared.lock().unwrap();
            let Some(pid) = state.pid else { return };
            (pid, state.module.clone())
        };
        let feature = api.get_feature().to_string();
        api.set_busy(true);
        api.set_error(0);
        let weak = weak.clone();
        let shared = shared.clone();
        std::thread::spawn(move || {
            let outcome = snapshot(pid, &module)
                .map_err(failure)
                .and_then(|shot| apply(&shared, slot, &feature, shot));
            let _ = weak.upgrade_in_event_loop(move |app| {
                app.global::<Api>().set_busy(false);
                if let Err(error) = outcome {
                    report(&app, error);
                }
                sync(&app, &shared.lock().unwrap());
            });
        });
    });

    let weak = app.as_weak();
    let shared = state.clone();
    api.on_copy_report(move || {
        let Some(app) = weak.upgrade() else { return };
        let state = shared.lock().unwrap();
        let done = clipboard::set(&export::markdown(&state.setup, &state.features));
        app.global::<Api>().set_status(if done { 1 } else { 3 });
    });

    let weak = app.as_weak();
    let shared = state.clone();
    api.on_save_report(move || {
        let Some(app) = weak.upgrade() else { return };
        let api = app.global::<Api>();
        let state = shared.lock().unwrap();
        match save(&state) {
            Ok(folder) => {
                api.set_saved(folder.into());
                api.set_status(2);
            }
            Err(_) => api.set_status(3),
        }
    });

    let weak = app.as_weak();
    api.on_clear(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut state = state.lock().unwrap();
        state.features.clear();
        sync(&app, &state);
    });

    api.invoke_refresh();
    preferences(app);
}