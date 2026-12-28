mod list;

use crate::{files, keyboard, MainWindow, Profiles};
use list::List;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;

#[derive(Clone, Copy, PartialEq)]
pub enum Device {
    Mouse,
    Keyboard,
}

impl Device {
    fn from_index(i: i32) -> Self {
        if i == 0 { Device::Mouse } else { Device::Keyboard }
    }

    fn file(self) -> String {
        match self {
            Device::Mouse => format!("ignix-{}-profiles.txt", crate::mouse().name.to_lowercase()),
            Device::Keyboard => format!("{}-profiles.txt", keyboard::model().file_name()),
        }
    }

    fn page_settings(self, ui: &MainWindow) -> Result<String, String> {
        match self {
            Device::Mouse => crate::profile_from_page(ui),
            Device::Keyboard => keyboard::profile_from_page(ui),
        }
    }

    fn show_settings(self, ui: &MainWindow, settings: &str) -> bool {
        match self {
            Device::Mouse => crate::show_profile(ui, settings),
            Device::Keyboard => keyboard::show_profile(ui, settings),
        }
    }

    fn matches_device(self, settings: &str) -> bool {
        match self {
            Device::Mouse => crate::is_on_mouse(settings),
            Device::Keyboard => keyboard::is_on_keyboard(settings),
        }
    }

    fn status(self, ui: &MainWindow, text: &str, failed: bool) {
        match self {
            Device::Mouse => crate::status(ui, text, failed),
            Device::Keyboard => keyboard::show_status(ui, text, failed),
        }
    }
}

thread_local! {
    static LISTS: RefCell<[List; 2]> = RefCell::default();
}

fn with_list<T>(device: Device, action: impl FnOnce(&List) -> T) -> T {
    LISTS.with_borrow(|lists| action(&lists[device as usize]))
}

fn selected(ui: &MainWindow, device: Device) -> Option<usize> {
    let page = ui.global::<Profiles>();
    let row = if device == Device::Mouse { page.get_mouse_open() } else { page.get_keyboard_open() };
    usize::try_from(row - 1).ok()
}

fn select(ui: &MainWindow, device: Device, profile: Option<usize>) {
    let page = ui.global::<Profiles>();
    let row = profile.map_or(0, |i| i as i32 + 1);
    match device {
        Device::Mouse => page.set_mouse_open(row),
        Device::Keyboard => page.set_keyboard_open(row),
    }
}

fn show_names(ui: &MainWindow, device: Device) {
    let names = with_list(device, |list| {
        let names = std::iter::once("No profile").chain(list.names()).map(SharedString::from);
        ModelRc::new(VecModel::from_iter(names))
    });
    let page = ui.global::<Profiles>();
    match device {
        Device::Mouse => page.set_mouse_names(names),
        Device::Keyboard => page.set_keyboard_names(names),
    }
}

pub fn select_matching(ui: &MainWindow, device: Device) {
    let matching = with_list(device, |list| {
        let is_current = |i: &usize| list.settings(*i).is_some_and(|s| device.matches_device(s));
        selected(ui, device).filter(is_current).or_else(|| list.find(|s| device.matches_device(s)))
    });
    select(ui, device, matching);
}

fn change<T>(device: Device, edit: impl FnOnce(&mut List) -> Result<T, String>) -> Result<T, String> {
    let on_disk = files::read(&device.file()).map_err(|e| e.to_string())?;
    let mut list = List::parse(&on_disk);
    if with_list(device, |shown| *shown != list) {
        return Err("Another window changed the profiles. Reopen this app and try again.".into());
    }
    let result = edit(&mut list)?;
    files::write(&device.file(), &list.format()).map_err(|e| e.to_string())?;
    LISTS.with_borrow_mut(|lists| lists[device as usize] = list);
    Ok(result)
}

fn open(ui: &MainWindow, device: Device) {
    let profile = selected(ui, device).and_then(|i| {
        with_list(device, |list| Some((list.name(i)?.to_string(), list.settings(i)?.to_string())))
    });
    let Some((name, settings)) = profile else { return };
    if !device.show_settings(ui, &settings) {
        select(ui, device, None);
        device.status(ui, &format!("The profile {name} is damaged and was not opened."), true);
    } else if device.matches_device(&settings) {
        device.status(ui, &format!("{name} is already in use."), false);
    } else {
        device.status(ui, &format!("{name} is ready. Select Apply to use it."), false);
    }
}

fn create(ui: &MainWindow, device: Device, name: &str) -> bool {
    let added = device
        .page_settings(ui)
        .and_then(|settings| change(device, |list| list.add(name, settings)));
    match added {
        Ok(i) => {
            show_names(ui, device);
            select(ui, device, Some(i));
            device.status(ui, &format!("Saved these settings as {}.", name.trim()), false);
            true
        }
        Err(why) => {
            device.status(ui, &why, true);
            false
        }
    }
}

fn save(ui: &MainWindow, device: Device) {
    let Some(i) = selected(ui, device) else { return };
    let saved = device.page_settings(ui).and_then(|settings| {
        change(device, |list| {
            list.replace(i, settings);
            Ok(list.name(i).unwrap_or_default().to_string())
        })
    });
    match saved {
        Ok(name) => device.status(ui, &format!("Updated the profile {name}."), false),
        Err(why) => device.status(ui, &why, true),
    }
}

fn delete(ui: &MainWindow, device: Device) {
    let Some(i) = selected(ui, device) else { return };
    let deleted = change(device, |list| {
        list.remove(i);
        Ok(())
    });
    match deleted {
        Ok(()) => {
            select(ui, device, None);
            show_names(ui, device);
            device.status(ui, "Profile deleted. The device keeps its current settings.", false);
        }
        Err(why) => device.status(ui, &why, true),
    }
}

pub fn load(ui: &MainWindow, device: Device) {
    let text = files::read(&device.file()).unwrap_or_else(|e| {
        device.status(ui, &e.to_string(), true);
        String::new()
    });
    LISTS.with_borrow_mut(|lists| lists[device as usize] = List::parse(&text));
    select(ui, device, None);
    show_names(ui, device);
}

pub fn setup(ui: &MainWindow) {
    for device in [Device::Mouse, Device::Keyboard] {
        load(ui, device);
    }
    select_matching(ui, Device::Keyboard);

    let page = ui.global::<Profiles>();
    let with = |action: fn(&MainWindow, Device)| {
        let weak = ui.as_weak();
        move |device| {
            if let Some(ui) = weak.upgrade() {
                action(&ui, Device::from_index(device));
            }
        }
    };
    page.on_open(with(open));
    page.on_save(with(save));
    page.on_delete(with(delete));
    let weak = ui.as_weak();
    page.on_create(move |device, name| {
        weak.upgrade().is_some_and(|ui| create(&ui, Device::from_index(device), &name))
    });
}
