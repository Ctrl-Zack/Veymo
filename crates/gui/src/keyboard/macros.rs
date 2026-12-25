use super::{check, position, recorder, recorder::Recorder, status, unused_key, usage_at, Names};
use crate::{names, Keyboard, MacroRow, MainWindow, StepRow};
use drivers::mono65::{supported_delay, Macro, Step, MAX_STEPS, MIN_DELAY_MS};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::{cell::RefCell, rc::Rc, time::Instant};

thread_local! {
    static DRAFTS: RefCell<Vec<Macro>> = const { RefCell::new(Vec::new()) };
    static RECORDER: RefCell<Option<Recorder>> = const { RefCell::new(None) };
}

pub fn drafts() -> Vec<Macro> {
    DRAFTS.with_borrow(Clone::clone)
}

pub fn show(page: &Keyboard, macros: &[Macro], names: &Names) {
    stop(page);
    DRAFTS.set(macros.to_vec());
    let last = macros.len() as i32 - 1;
    open(page, page.get_open_macro().clamp(last.min(0), last), names);
}

pub fn sync(page: &Keyboard, names: &Names) {
    DRAFTS.with_borrow_mut(|drafts| {
        let open = drafts.get_mut(page.get_open_macro() as usize);
        if let (Some(draft), Some(row)) = (open, page.get_macro_editor().row_data(0)) {
            draft.key = usage_at(&names.keys, row.from);
            draft.repeat = row.repeat.clamp(1, 255) as u8;
            draft.steps = page.get_steps().iter().map(|s| step(s, names)).collect();
        }
    });
    show_labels(page, names);
}

fn step(row: StepRow, names: &Names) -> Step {
    Step {
        key: usage_at(&names.sends, row.key),
        release: row.action == 1,
        delay_ms: supported_delay(row.delay.clamp(0, i32::from(u16::MAX)) as u16),
    }
}

fn show_labels(page: &Keyboard, names: &Names) {
    let label = |m: &Macro| names.keys[position(&names.keys, m.key) as usize].0.clone();
    page.set_macro_labels(DRAFTS.with_borrow(|drafts| crate::names(drafts, label)));
}

fn open(page: &Keyboard, index: i32, names: &Names) {
    page.set_open_macro(index);
    let draft = DRAFTS.with_borrow(|drafts| drafts.get(index as usize).cloned());
    let row = draft.iter().map(|m| MacroRow {
        from: position(&names.keys, m.key),
        repeat: m.repeat.into(),
    });
    page.set_macro_editor(ModelRc::new(VecModel::from_iter(row)));
    show_steps(page, draft.as_ref().map_or(&[], |m| &m.steps), names);
    show_labels(page, names);
}

fn show_steps(page: &Keyboard, steps: &[Step], names: &Names) {
    let rows = steps.iter().map(|s| StepRow {
        key: position(&names.sends, s.key),
        action: s.release.into(),
        delay: s.delay_ms.into(),
    });
    page.set_steps(ModelRc::new(VecModel::from_iter(rows)));
}

fn stop(page: &Keyboard) -> Option<Vec<Step>> {
    page.set_recording(false);
    RECORDER.take().map(Recorder::finish)
}

fn finish_recording(page: &Keyboard, names: &Names) {
    if let Some(steps) = stop(page).filter(|steps| !steps.is_empty()) {
        show_steps(page, &steps, names);
    }
    check(page, names);
}

fn change_steps(page: &Keyboard, names: &Names, change: impl FnOnce(&mut Vec<StepRow>)) {
    let mut rows: Vec<StepRow> = page.get_steps().iter().collect();
    change(&mut rows);
    page.set_steps(ModelRc::new(VecModel::from(rows)));
    check(page, names);
}

pub fn setup(ui: &MainWindow, key_names: &Rc<Names>) {
    let page = ui.global::<Keyboard>();
    page.set_action_names(names(&["Press", "Release"], |a| a.to_string()));
    page.set_max_steps(MAX_STEPS as i32);

    let with = |action: fn(&Keyboard, &Names, i32)| {
        let (weak, names) = (ui.as_weak(), key_names.clone());
        move |i| {
            if let Some(ui) = weak.upgrade() {
                action(&ui.global::<Keyboard>(), &names, i);
            }
        }
    };
    page.on_select_macro(with(|page, names, i| {
        finish_recording(page, names);
        open(page, i, names);
    }));
    let add = with(|page, names, _| {
        finish_recording(page, names);
        let rows: Vec<_> = page.get_rows().iter().collect();
        let taken: Vec<u8> = rows.iter().map(|r| usage_at(&names.keys, r.from)).collect();
        let last = DRAFTS.with_borrow_mut(|drafts| {
            let used: Vec<u8> = taken.into_iter().chain(drafts.iter().map(|m| m.key)).collect();
            drafts.push(Macro { key: unused_key(&used), repeat: 1, steps: Vec::new() });
            drafts.len() as i32 - 1
        });
        open(page, last, names);
        check(page, names);
    });
    page.on_add_macro(move || add(0));
    let remove = with(|page, names, _| {
        stop(page);
        let index = page.get_open_macro();
        let last = DRAFTS.with_borrow_mut(|drafts| {
            if (index as usize) < drafts.len() {
                drafts.remove(index as usize);
            }
            drafts.len() as i32 - 1
        });
        open(page, index.min(last), names);
        check(page, names);
    });
    page.on_remove_macro(move || remove(0));

    let record = with(|page, names, _| {
        if page.get_recording() {
            finish_recording(page, names);
        } else {
            RECORDER.set(Some(Recorder::new(page.get_keep_timing())));
            page.set_recording(true);
            show_steps(page, &[], names);
            status(page, "Recording. Press the keys for this macro, then select Stop.", false);
        }
    });
    page.on_toggle_recording(move || record(0));
    let (weak, names) = (ui.as_weak(), key_names.clone());
    page.on_recorded(move |text, release| {
        let (Some(ui), Some(key)) = (weak.upgrade(), recorder::usage(&text)) else { return };
        let page = ui.global::<Keyboard>();
        let full = RECORDER.with_borrow_mut(|recorder| {
            let Some(recorder) = recorder else { return false };
            recorder.key(key, release, Instant::now());
            show_steps(&page, recorder.steps(), &names);
            !recorder.has_room()
        });
        if full {
            finish_recording(&page, &names);
        }
    });

    let add_tap = with(|page, names, _| {
        change_steps(page, names, |rows| {
            let tap = |action| StepRow { key: 0, action, delay: MIN_DELAY_MS.into() };
            rows.extend([tap(0), tap(1)]);
        });
    });
    page.on_add_tap(move || add_tap(0));
    page.on_remove_step(with(|page, names, i| {
        change_steps(page, names, |rows| {
            if (i as usize) < rows.len() {
                rows.remove(i as usize);
            }
        });
    }));
}
