mod macros;
mod music;
mod recorder;
mod store;

use crate::{names, profiles::{self, Device}, Keyboard, KeyRow, MainWindow};
use drivers::mono65::{self, Assignment, Detected, Lighting, Macro, Model as KeyboardModel, MusicMode};
use kmcore::{hid, Error};
use music::Music;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{
    cell::{Cell, RefCell},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread::JoinHandle,
    time::{Duration, Instant},
};

const SENSITIVITIES: [f32; 5] = [0.5, 0.75, 1.0, 1.5, 2.5];
const PRESENCE_CHECK: Duration = Duration::from_secs(3);
const FACTORY_LIGHTING: Lighting = Lighting { effect: 0, brightness: 4, speed: 2 };
const CAPS_LOCK: u8 = 0x39;
const MODIFIER_KEYS: [(&str, u8); 7] = [
    ("Left Ctrl", 0xe0), ("Left Shift", 0xe1), ("Left Alt", 0xe2), ("Win", 0xe3),
    ("Right Ctrl", 0xe4), ("Right Shift", 0xe5), ("Right Alt", 0xe6),
];
const LARGE_KEYBOARD_KEYS: [(&str, u8); 18] = [
    ("Menu", 0x65), ("Num Lock", 0x53), ("Num /", 0x54), ("Num *", 0x55), ("Num -", 0x56),
    ("Num +", 0x57), ("Num Enter", 0x58), ("Num 1", 0x59), ("Num 2", 0x5a), ("Num 3", 0x5b),
    ("Num 4", 0x5c), ("Num 5", 0x5d), ("Num 6", 0x5e), ("Num 7", 0x5f), ("Num 8", 0x60),
    ("Num 9", 0x61), ("Num 0", 0x62), ("Num .", 0x63),
];

#[derive(Debug, Clone, Default, PartialEq)]
struct Applied {
    lighting: Option<Lighting>,
    keys: Vec<Assignment>,
    macros: Vec<Macro>,
}

enum Request {
    Apply(Applied),
    Music(Option<music::Options>),
    Quit,
}

enum Update {
    MusicStopped(String),
    Detected(Option<Detected>),
    Finished(Applied, Result<(), String>),
}

struct Names {
    sends: Vec<(String, u8)>,
    keys: Vec<(String, u8)>,
}

impl Names {
    fn new() -> Self {
        let mut sends = crate::keys();
        sends.extend(MODIFIER_KEYS.map(|(name, usage)| (name.into(), usage)));
        let mut named = sends.clone();
        named.extend(LARGE_KEYBOARD_KEYS.map(|(name, usage)| (name.into(), usage)));
        let name = |usage| named.iter().find(|s| s.1 == usage).cloned();
        let keys = model().keys().into_iter().filter_map(name).collect();
        Names { sends, keys }
    }
}

thread_local! {
    static APPLIED: RefCell<Applied> = RefCell::new(Applied::default());
    static MODEL: Cell<KeyboardModel> = const { Cell::new(mono65::MONO65) };
}

pub fn model() -> KeyboardModel {
    MODEL.get()
}

fn worker(requests: Receiver<Request>, mut model: KeyboardModel, send: impl Fn(Update)) {
    let mut applied = store::load(model);
    let mut api = hid::api().ok();
    let mut shown = None;
    let mut next_check = Instant::now();
    let mut music: Option<Music> = None;
    loop {
        if Instant::now() >= next_check {
            next_check = Instant::now() + PRESENCE_CHECK;
            let now = api.as_mut().and_then(mono65::detect);
            if let Some(found) = now.as_ref().and_then(|k| k.model).filter(|m| *m != model) {
                music = None;
                model = found;
                applied = store::load(model);
            }
            if shown.as_ref() != Some(&now) {
                shown = Some(now.clone());
                send(Update::Detected(now));
            }
        }
        if let Some(Err(e)) = music.as_mut().map(Music::tick) {
            music = None;
            send(Update::MusicStopped(e.to_string()));
        }
        let wait = if music.is_some() { music::TICK } else { next_check - Instant::now() };
        match requests.recv_timeout(wait) {
            Ok(Request::Apply(wanted)) => {
                let result = apply(model, &wanted, &mut applied).map_err(|e| e.to_string());
                send(Update::Finished(applied.clone(), result));
            }
            Ok(Request::Music(Some(options))) => match &mut music {
                Some(playing) => playing.options = options,
                None => match Music::start(model, options) {
                    Ok(started) => music = Some(started),
                    Err(e) => send(Update::MusicStopped(e.to_string())),
                },
            },
            Ok(Request::Music(None)) => stop_music(model, &mut music, &applied),
            Ok(Request::Quit) | Err(RecvTimeoutError::Disconnected) => {
                stop_music(model, &mut music, &applied);
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

fn stop_music(model: KeyboardModel, music: &mut Option<Music>, applied: &Applied) {
    if music.take().is_some() {
        let lighting = applied.lighting.unwrap_or(FACTORY_LIGHTING);
        let _ = mono65::open(model).and_then(|mut keyboard| keyboard.write_lighting(lighting));
    }
}

fn apply(model: KeyboardModel, wanted: &Applied, applied: &mut Applied) -> kmcore::Result<()> {
    let mut keyboard = mono65::open(model)?;
    if let Some(lighting) = wanted.lighting.filter(|l| applied.lighting != Some(*l)) {
        keyboard.write_lighting(lighting)?;
        applied.lighting = Some(lighting);
        store::save(model, applied)?;
    }
    if (&wanted.keys, &wanted.macros) != (&applied.keys, &applied.macros) {
        keyboard.write_keys(&wanted.keys, &wanted.macros)?;
        applied.keys.clone_from(&wanted.keys);
        applied.macros.clone_from(&wanted.macros);
        store::save(model, applied)?;
    }
    Ok(())
}

fn position(list: &[(String, u8)], usage: u8) -> i32 {
    list.iter().position(|k| k.1 == usage).unwrap_or(0) as i32
}

fn usage_at(list: &[(String, u8)], i: i32) -> u8 {
    list.get(i as usize).map_or(0, |k| k.1)
}

fn show(page: &Keyboard, applied: &Applied, names: &Names) {
    if let Some(l) = applied.lighting {
        page.set_brightness(l.brightness.into());
        page.set_speed(l.speed.into());
    }
    page.set_effect(applied.lighting.map_or(-1, |l| l.effect.into()));
    let rows = applied.keys.iter().map(|a| KeyRow {
        from: position(&names.keys, a.key),
        ctrl: a.modifiers & 1 != 0,
        shift: a.modifiers & 2 != 0,
        alt: a.modifiers & 4 != 0,
        win: a.modifiers & 8 != 0,
        key: position(&names.sends, a.sends),
    });
    page.set_rows(ModelRc::new(VecModel::from_iter(rows)));
    macros::show(page, &applied.macros, names);
    page.set_dirty(false);
}

fn collect(page: &Keyboard, names: &Names) -> Applied {
    let bit = |on, value| if on { value } else { 0u8 };
    let assignment = |row: KeyRow| Assignment {
        key: usage_at(&names.keys, row.from),
        modifiers: bit(row.ctrl, 1) | bit(row.shift, 2) | bit(row.alt, 4) | bit(row.win, 8),
        sends: usage_at(&names.sends, row.key),
    };
    let lighting = u8::try_from(page.get_effect()).ok().map(|effect| Lighting {
        effect,
        brightness: page.get_brightness().round() as u8,
        speed: page.get_speed().round() as u8,
    });
    macros::sync(page, names);
    let keys = page.get_rows().iter().map(assignment).collect();
    Applied { lighting, keys, macros: macros::drafts() }
}

fn status(page: &Keyboard, text: &str, failed: bool) {
    page.set_status(text.into());
    page.set_failed(failed);
}

fn check(page: &Keyboard, names: &Names) {
    let wanted = collect(page, names);
    let changed = APPLIED.with_borrow(|applied| *applied != wanted);
    let problem = mono65::check_keys(model(), &wanted.keys, &wanted.macros).err();
    page.set_dirty(changed);
    page.set_valid(problem.is_none());
    match problem {
        Some(_) if wanted.macros.iter().any(|m| m.steps.is_empty()) => {
            status(page, "Record the new macro, or add its keys by hand.", false);
        }
        Some(Error::Invalid(why)) => status(page, &format!("Not ready to apply: {why}."), true),
        Some(e) => status(page, &e.to_string(), true),
        None => status(page, if changed { "Unsaved changes." } else { "" }, false),
    }
}

fn load_model(ui: &MainWindow) {
    let (page, names) = (ui.global::<Keyboard>(), Names::new());
    let applied = store::load(model());
    page.set_from_names(crate::names(&names.keys, |k| k.0.clone()));
    show(&page, &applied, &names);
    page.set_valid(true);
    APPLIED.set(applied);
    profiles::load(ui, Device::Keyboard);
    profiles::select_matching(ui, Device::Keyboard);
}

fn handle(ui: &MainWindow, update: Update) {
    let page = &ui.global::<Keyboard>();
    match update {
        Update::Detected(found) => {
            let found_model = found.as_ref().and_then(|k| k.model);
            if let Some(new) = found_model.filter(|m| *m != model()) {
                MODEL.set(new);
                page.set_music(false);
                load_model(ui);
            }
            let (state, text) = match &found {
                None => ("Not connected", "Connect the keyboard with its USB cable.".into()),
                Some(k) if k.model.is_some() => ("USB cable", format!("{} connected.", k.name)),
                Some(k) => (
                    "Not supported yet",
                    format!("{} ({}) is not supported yet. Nothing was sent to it.", k.name, k.usb_id),
                ),
            };
            page.set_connected(found_model.is_some());
            page.set_link(state.into());
            page.set_name(found.map_or("Keyboard".into(), |k| k.name).into());
            status(page, &text, false);
        }
        Update::MusicStopped(why) => {
            page.set_music(false);
            status(page, &format!("Music sync stopped: {why}."), true);
        }
        Update::Finished(applied, result) => {
            page.set_busy(false);
            match result {
                Ok(()) => {
                    show(page, &applied, &Names::new());
                    status(page, "Sent to the keyboard.", false);
                }
                Err(why) => status(page, &format!("Not everything was saved: {why}. Try Apply again."), true),
            }
            APPLIED.set(applied);
        }
    }
}

pub fn show_status(ui: &MainWindow, text: &str, failed: bool) {
    status(&ui.global::<Keyboard>(), text, failed);
}

pub fn profile_from_page(ui: &MainWindow) -> Result<String, String> {
    let wanted = collect(&ui.global::<Keyboard>(), &Names::new());
    mono65::check_keys(model(), &wanted.keys, &wanted.macros).map_err(|e| e.to_string())?;
    Ok(store::format(&wanted))
}

pub fn show_profile(ui: &MainWindow, settings: &str) -> bool {
    let (page, names) = (ui.global::<Keyboard>(), Names::new());
    let wanted = store::parse(settings);
    let usable = store::format(&wanted) == settings && mono65::check_keys(model(), &wanted.keys, &wanted.macros).is_ok();
    if usable {
        show(&page, &wanted, &names);
        check(&page, &names);
    }
    usable
}

pub fn is_on_keyboard(settings: &str) -> bool {
    APPLIED.with_borrow(|applied| store::format(applied) == settings)
}

fn unused_key(used: &[u8]) -> u8 {
    let mut candidates = std::iter::once(CAPS_LOCK).chain(model().keys());
    candidates.find(|key| !used.contains(key)).unwrap_or(CAPS_LOCK)
}

pub struct Session {
    requests: Sender<Request>,
    worker: JoinHandle<()>,
}

impl Session {
    pub fn finish(self) {
        let _ = self.requests.send(Request::Quit);
        let _ = self.worker.join();
    }
}

fn music_options(page: &Keyboard) -> Option<music::Options> {
    let mode = if page.get_music_mode() == 1 { MusicMode::Two } else { MusicMode::One };
    let sensitivity = SENSITIVITIES[page.get_music_sensitivity().round().clamp(0.0, 4.0) as usize];
    page.get_music().then_some(music::Options { mode, sensitivity })
}

pub fn setup(ui: &MainWindow) -> Session {
    let page = ui.global::<Keyboard>();
    let key_names = Names::new();
    let applied = store::load(model());
    page.set_effect_names(names(&mono65::EFFECTS, |e| e.to_string()));
    page.set_from_names(names(&key_names.keys, |k| k.0.clone()));
    page.set_send_names(names(&key_names.sends, |k| k.0.clone()));
    macros::setup(ui);
    show(&page, &applied, &key_names);
    APPLIED.set(applied);
    status(&page, "Looking for the keyboard...", false);

    let (requests, inbox) = mpsc::channel();
    let weak = ui.as_weak();
    let worker = std::thread::spawn(move || {
        worker(inbox, mono65::MONO65, |update| {
            let _ = weak.upgrade_in_event_loop(move |ui| handle(&ui, update));
        })
    });

    let with_page = |action: fn(&Keyboard, &Names)| {
        let weak = ui.as_weak();
        move || {
            if let Some(ui) = weak.upgrade() {
                action(&ui.global::<Keyboard>(), &Names::new());
            }
        }
    };
    page.on_edited(with_page(check));
    page.on_add_row(with_page(|page, names| {
        let mut rows: Vec<KeyRow> = page.get_rows().iter().collect();
        let changed = rows.iter().map(|r| usage_at(&names.keys, r.from));
        let used: Vec<u8> = changed.chain(macros::drafts().iter().map(|m| m.key)).collect();
        let from = position(&names.keys, unused_key(&used));
        rows.push(KeyRow { from, ..Default::default() });
        page.set_rows(ModelRc::new(VecModel::from(rows)));
        check(page, names);
    }));
    let revert = with_page(|page, names| {
        APPLIED.with_borrow(|applied| show(page, applied, names));
        page.set_valid(true);
        status(page, "Changes discarded.", false);
    });
    let weak = ui.as_weak();
    page.on_revert(move || {
        revert();
        if let Some(ui) = weak.upgrade() {
            profiles::select_matching(&ui, Device::Keyboard);
        }
    });
    let weak = ui.as_weak();
    page.on_remove_row(move |i| {
        let Some(ui) = weak.upgrade() else { return };
        let page = ui.global::<Keyboard>();
        let mut rows: Vec<KeyRow> = page.get_rows().iter().collect();
        if (i as usize) < rows.len() {
            rows.remove(i as usize);
        }
        page.set_rows(ModelRc::new(VecModel::from(rows)));
        check(&page, &Names::new());
    });
    let (weak, music_requests) = (ui.as_weak(), requests.clone());
    page.on_music_changed(move || {
        let Some(ui) = weak.upgrade() else { return };
        let page = ui.global::<Keyboard>();
        let options = music_options(&page);
        let text = if options.is_some() { "Music sync is on while this app is open." } else { "Music sync is off." };
        status(&page, text, false);
        let _ = music_requests.send(Request::Music(options));
    });
    let (weak, apply_requests) = (ui.as_weak(), requests.clone());
    page.on_apply(move || {
        let Some(ui) = weak.upgrade() else { return };
        let page = ui.global::<Keyboard>();
        page.set_busy(true);
        status(&page, "Sending to the keyboard...", false);
        let _ = apply_requests.send(Request::Apply(collect(&page, &Names::new())));
    });
    Session { requests, worker }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_on_the_keyboard_has_a_name() {
        for each in mono65::MODELS {
            MODEL.set(each);
            assert_eq!(Names::new().keys.len(), each.keys().len(), "{}", each.name);
        }
    }

    #[test]
    fn new_rows_start_with_an_unused_key() {
        assert_eq!(unused_key(&[]), CAPS_LOCK);
        assert_eq!(unused_key(&[CAPS_LOCK]), model().keys()[0]);
    }
}
