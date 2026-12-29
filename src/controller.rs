use std::sync::{Arc, Mutex};

use memdiff_core::diff::{diff, overlaps};
use memdiff_core::model::{Change, DiffError, Kind, Snapshot};
use memdiff_win::memory::snapshot;
use memdiff_win::process::{self, Error};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::state::State;
use crate::{Api, App, Item, Row};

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

fn hex(bytes: &[u8]) -> String {
    let mut text: Vec<String> = bytes.iter().take(24).map(|b| format!("{b:02X}")).collect();
    if bytes.len() > 24 {
        text.push("…".into());
    }
    text.join(" ")
}

fn row(module: &str, feature: &str, change: &Change, prep: bool) -> Row {
    Row {
        feature: feature.into(),
        place: format!("{module}+{:X}", change.rva).into(),
        before: hex(&change.before).into(),
        after: hex(&change.after).into(),
        kind: match change.kind {
            Kind::Nop => 0,
            Kind::JumpRel => 1,
            Kind::JumpIndirect => 2,
            Kind::Patch => 3,
        },
        prep,
    }
}

fn sync(app: &App, state: &State) {
    let api = app.global::<Api>();
    let prep = state.prep.iter().map(|c| row(&state.module, "", c, false)).collect();
    api.set_prep(model(prep));
    api.set_features(model(state.features.clone()));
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
                state.b = Some(shot);
                state.last = None;
            }
        }
        _ => {
            if let Some(b) = &state.b {
                let changes = diff(b, &shot).map_err(mismatch)?;
                for change in &changes {
                    let touched = overlaps(change, &state.prep);
                    state.features.push(row(&state.module, feature, change, touched));
                }
                state.last = Some(changes.len());
            }
        }
    }
    Ok(())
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
    api.on_clear(move || {
        let Some(app) = weak.upgrade() else { return };
        let mut state = state.lock().unwrap();
        state.features.clear();
        sync(&app, &state);
    });

    api.invoke_refresh();
}