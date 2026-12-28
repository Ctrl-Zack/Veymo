#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    pub id: u8,
    pub name: &'static str,
    pub usb_pid: u16,
    forward_before_back: bool,
}

const fn model(id: u8, name: &'static str, usb_pid: u16) -> Model {
    Model { id, name, usb_pid, forward_before_back: false }
}

pub const F5V2: Model = model(174, "F5V2", 0x22ae);
pub const F1V2: Model = model(173, "F1V2", 0x22ad);
pub const F3V2: Model = model(175, "F3V2", 0x22af);
pub const F7V2: Model = model(211, "F7V2", 0x22d3);
pub const R1V2: Model = Model { forward_before_back: true, ..model(208, "R1V2", 0x22d0) };

pub const MODELS: [Model; 5] = [F5V2, F1V2, F3V2, F7V2, R1V2];

pub const F7PRO_V2_ID: u8 = 168;
pub const F7PRO_V2_USB_PID: u16 = 0x22a8;

pub fn unsupported_name(id: u8) -> String {
    if id == F7PRO_V2_ID { "IGNIX F7PRO V2".into() } else { format!("Mouse model {id}") }
}

impl Model {
    pub fn from_id(id: u8) -> Option<Model> {
        MODELS.into_iter().find(|m| m.id == id)
    }

    pub fn button_names(&self) -> [&'static str; 5] {
        if self.forward_before_back {
            ["Left", "Right", "Middle", "Forward", "Back"]
        } else {
            ["Left", "Right", "Middle", "Back", "Forward"]
        }
    }
}
