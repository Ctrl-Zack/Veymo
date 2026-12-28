use super::*;
use kmcore::hid::{self, Hid, Match};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    Usb,
    Receiver,
}

const VENDOR: u16 = 0x1d57;
const RECEIVER: u16 = 0xfa60;

pub const USB_IDS: [(u16, u16); MODELS.len() + 1] = {
    let mut ids = [(VENDOR, RECEIVER); MODELS.len() + 1];
    let mut i = 0;
    while i < MODELS.len() {
        ids[i].1 = MODELS[i].usb_pid;
        i += 1;
    }
    ids
};

fn interface(pid: u16, usage_page: u16) -> Match {
    Match { vid: VENDOR, pid, usage_page, usage: 0 }
}

pub fn open() -> Result<(Model, Link, Mouse<Hid>)> {
    let api = hid::api()?;
    let present = |pid| hid::is_present(&api, interface(pid, 0x0b));
    let open = |pid| Hid::open(&api, interface(pid, 0x0b), interface(pid, 0x0a));
    if let Some(model) = MODELS.into_iter().find(|m| present(m.usb_pid)) {
        return Ok((model, Link::Usb, Mouse::new(open(model.usb_pid)?)));
    }
    if present(F7PRO_V2_USB_PID) {
        return Err(Error::Unsupported(unsupported_name(F7PRO_V2_ID)));
    }
    if !present(RECEIVER) {
        return Err(Error::Io("No supported IGNIX mouse connected".into()));
    }
    let mut io = open(RECEIVER)?;
    let model = identify(&mut io)?;
    Ok((model, Link::Receiver, Mouse::new(io)))
}

pub(super) fn identify(io: &mut impl Transport) -> Result<Model> {
    for _ in 0..60 {
        if let Some(raw) = io.read_event(Duration::from_millis(100))? {
            if let Some((id, _)) = decode_event(&raw) {
                return Model::from_id(id)
                    .ok_or_else(|| Error::Unsupported(unsupported_name(id)));
            }
        }
    }
    Err(Error::Timeout("the wireless mouse to identify itself (move it to wake it)"))
}
