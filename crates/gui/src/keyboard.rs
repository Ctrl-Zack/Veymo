mod store;

use crate::{index, names, Keyboard, KeyRow, MainWindow};
use drivers::mono65::{self, Assignment, Lighting};
use kmcore::hid;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    time::Duration,
};

const PRESENCE_CHECK: Duration = Duration::from_secs(3);
const MODIFIER_KEYS: [(&str, u8); 7] = [
    ("Left Ctrl", 0xe0), ("Left Shift", 0xe1), ("Left Alt", 0xe2), ("Win", 0xe3),
    ("Right Ctrl", 0xe4), ("Right Shift", 0xe5), ("Right Alt", 0xe6),
];

#[derive(Debug, Clone, Default, PartialEq)]
struct Applied {
    lighting: Option<Lighting>,
    keys: Vec<Assignment>,
}

enum Update {
    Connected(bool),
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
        let name = |usage| sends.iter().find(|s| s.1 == usage).map(|s| (s.0.clone(), usage));
        let keys = mono65::KEYS.into_iter().filter_map(name).collect();
        Names { sends, keys }
    }
}

thread_local! {
    static APPLIED: RefCell<Applied> = RefCell::new(Applied::default());
}

fn worker(requests: Receiver<Applied>, mut applied: Applied, send: impl Fn(Update)) {
    let mut api = hid::api().ok();
    let mut connected = None;
    loop {
        let now = api.as_mut().is_some_and(mono65::is_connected);
        if connected != Some(now) {
            connected = Some(now);
            send(Update::Connected(now));
        }
        match requests.recv_timeout(PRESENCE_CHECK) {
            Ok(wanted) => {
                let result = apply(&wanted, &mut applied).map_err(|e| e.to_string());
                send(Update::Finished(applied.clone(), result));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn apply(wanted: &Applied, applied: &mut Applied) -> kmcore::Result<()> {
    let mut keyboard = mono65::open()?;
    if let Some(lighting) = wanted.lighting.filter(|l| applied.lighting != Some(*l)) {
        keyboard.write_lighting(lighting)?;
        applied.lighting = Some(lighting);
        store::save(applied)?;
    }
    if wanted.keys != applied.keys {
        keyboard.write_keys(&wanted.keys)?;
        applied.keys.clone_from(&wanted.keys);
        store::save(applied)?;
    }
    Ok(())
}

fn show(page: &Keyboard, applied: &Applied, names: &Names) {
    if let Some(l) = applied.lighting {
        page.set_brightness(l.brightness.into());
        page.set_speed(l.speed.into());
    }
    page.set_effect(applied.lighting.map_or(-1, |l| l.effect.into()));
    let position = |list: &[(String, u8)], usage| list.iter().position(|k| k.1 == usage).unwrap_or(0) as i32;
    let rows = applied.keys.iter().map(|a| KeyRow {
        from: position(&names.keys, a.key),
        ctrl: a.modifiers & 1 != 0,
        shift: a.modifiers & 2 != 0,
        alt: a.modifiers & 4 != 0,
        win: a.modifiers & 8 != 0,
        key: position(&names.sends, a.sends),
    });
    page.set_rows(ModelRc::new(VecModel::from_iter(rows)));
    page.set_dirty(false);
}

fn collect(page: &Keyboard, names: &Names) -> Applied {
    let bit = |on, value| if on { value } else { 0u8 };
    let usage = |list: &[(String, u8)], i: i32| list.get(i as usize).map_or(0, |k| k.1);
    let assignment = |row: KeyRow| Assignment {
        key: usage(&names.keys, row.from),
        modifiers: bit(row.ctrl, 1) | bit(row.shift, 2) | bit(row.alt, 4) | bit(row.win, 8),
        sends: usage(&names.sends, row.key),
    };
    let lighting = u8::try_from(page.get_effect()).ok().map(|effect| Lighting {
        effect,
        brightness: page.get_brightness().round() as u8,
        speed: page.get_speed().round() as u8,
    });
    Applied { lighting, keys: page.get_rows().iter().map(assignment).collect() }
}

fn status(page: &Keyboard, text: &str, failed: bool) {
    page.set_status(text.into());
    page.set_failed(failed);
}

fn check(page: &Keyboard, names: &Names) {
    let wanted = collect(page, names);
    let changed = APPLIED.with_borrow(|applied| *applied != wanted);
    let problem = mono65::check_keys(&wanted.keys).err();
    page.set_dirty(changed);
    page.set_valid(problem.is_none());
    match problem {
        Some(e) => status(page, &e.to_string(), true),
        None => status(page, if changed { "Unsaved changes." } else { "" }, false),
    }
}

fn handle(page: &Keyboard, update: Update, names: &Names) {
    match update {
        Update::Connected(connected) => {
            page.set_connected(connected);
            let text = if connected { "Keyboard connected." } else { "Connect the keyboard with its USB cable." };
            status(page, text, false);
        }
        Update::Finished(applied, result) => {
            page.set_busy(false);
            match result {
                Ok(()) => {
                    show(page, &applied, names);
                    status(page, "Sent to the keyboard.", false);
                }
                Err(why) => status(page, &format!("Not everything was saved: {why}. Try Apply again."), true),
            }
            APPLIED.set(applied);
        }
    }
}

fn unused_key(rows: &[KeyRow], count: usize) -> i32 {
    let caps_lock = index(&mono65::KEYS, &0x39);
    let free = |i: &i32| rows.iter().all(|r| r.from != *i);
    std::iter::once(caps_lock).chain(0..count as i32).find(free).unwrap_or(caps_lock)
}

pub fn setup(ui: &MainWindow) {
    let page = ui.global::<Keyboard>();
    let key_names = Rc::new(Names::new());
    let applied = store::load();
    page.set_effect_names(names(&mono65::EFFECTS, |e| e.to_string()));
    page.set_from_names(names(&key_names.keys, |k| k.0.clone()));
    page.set_send_names(names(&key_names.sends, |k| k.0.clone()));
    show(&page, &applied, &key_names);
    APPLIED.set(applied.clone());
    status(&page, "Looking for the keyboard...", false);

    let (requests, inbox) = mpsc::channel();
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        worker(inbox, applied, |update| {
            let _ = weak.upgrade_in_event_loop(move |ui| {
                handle(&ui.global::<Keyboard>(), update, &Names::new());
            });
        })
    });

    let with_page = |action: fn(&Keyboard, &Names)| {
        let (weak, names) = (ui.as_weak(), key_names.clone());
        move || {
            if let Some(ui) = weak.upgrade() {
                action(&ui.global::<Keyboard>(), &names);
            }
        }
    };
    page.on_edited(with_page(check));
    page.on_add_row(with_page(|page, names| {
        let mut rows: Vec<KeyRow> = page.get_rows().iter().collect();
        let from = unused_key(&rows, names.keys.len());
        rows.push(KeyRow { from, ..Default::default() });
        page.set_rows(ModelRc::new(VecModel::from(rows)));
        check(page, names);
    }));
    page.on_revert(with_page(|page, names| {
        APPLIED.with_borrow(|applied| show(page, applied, names));
        page.set_valid(true);
        status(page, "Changes discarded.", false);
    }));
    let (weak, names) = (ui.as_weak(), key_names.clone());
    page.on_remove_row(move |i| {
        let Some(ui) = weak.upgrade() else { return };
        let page = ui.global::<Keyboard>();
        let mut rows: Vec<KeyRow> = page.get_rows().iter().collect();
        if (i as usize) < rows.len() {
            rows.remove(i as usize);
        }
        page.set_rows(ModelRc::new(VecModel::from(rows)));
        check(&page, &names);
    });
    let weak = ui.as_weak();
    page.on_apply(move || {
        let Some(ui) = weak.upgrade() else { return };
        let page = ui.global::<Keyboard>();
        page.set_busy(true);
        status(&page, "Sending to the keyboard...", false);
        let _ = requests.send(collect(&page, &key_names));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_on_the_keyboard_has_a_name() {
        assert_eq!(Names::new().keys.len(), mono65::KEYS.len());
    }

    #[test]
    fn new_rows_start_with_an_unused_key() {
        let first = unused_key(&[], 66);
        assert_eq!(mono65::KEYS[first as usize], 0x39);
        let row = KeyRow { from: first, ..Default::default() };
        assert_ne!(unused_key(&[row], 66), first);
    }
}
