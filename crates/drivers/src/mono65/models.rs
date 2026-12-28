const MONO65_KEYS: [u8; 66] = [
    0x29, 0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2d, 0x2e, 0x2a, 0x4a,
    0x2b, 0x14, 0x1a, 0x08, 0x15, 0x17, 0x1c, 0x18, 0x0c, 0x12, 0x13, 0x2f, 0x30, 0x31, 0x4c,
    0x39, 0x04, 0x16, 0x07, 0x09, 0x0a, 0x0b, 0x0d, 0x0e, 0x0f, 0x33, 0x34, 0x28, 0x4b,
    0xe1, 0x1d, 0x1b, 0x06, 0x19, 0x05, 0x11, 0x10, 0x36, 0x37, 0x38, 0xe5, 0x52, 0x4e,
    0xe0, 0xe3, 0xe2, 0x2c, 0xe6, 0x50, 0x51, 0x4f,
];
const FUNCTION_KEYS: [u8; 12] = [0x3a, 0x3b, 0x3c, 0x3d, 0x3e, 0x3f, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    pub usb_pid: u16,
    has_function_keys: bool,
    more_keys: &'static [u8],
    missing_keys: &'static [u8],
    effect_code_one_is_unused: bool,
}

pub const MONO65: Model = Model {
    name: "MONO 65",
    usb_pid: 0x6180,
    has_function_keys: false,
    more_keys: &[],
    missing_keys: &[],
    effect_code_one_is_unused: false,
};
pub const MONO75: Model = Model {
    name: "MONO 75",
    usb_pid: 0x6380,
    has_function_keys: true,
    more_keys: &[0x49, 0x35, 0x4d, 0xe4],
    effect_code_one_is_unused: true,
    ..MONO65
};
pub const MONO80: Model = Model {
    name: "MONO 80",
    usb_pid: 0x4568,
    has_function_keys: true,
    more_keys: &[0x46, 0x48, 0x35, 0x49, 0x4d],
    missing_keys: &[0x4b, 0x4e],
    ..MONO65
};
pub const MONO87: Model = Model {
    name: "MONO 87",
    usb_pid: 0x6280,
    has_function_keys: true,
    more_keys: &[0x46, 0x47, 0x48, 0x35, 0x49, 0x4d, 0x65, 0xe4],
    effect_code_one_is_unused: true,
    ..MONO65
};
pub const MONO100: Model = Model {
    name: "MONO 100",
    usb_pid: 0x6480,
    has_function_keys: true,
    more_keys: &[
        0x49, 0x46, 0x47, 0x48, 0x35, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x5b, 0x5c,
        0x5d, 0x5e, 0x5f, 0x60, 0x61, 0x62, 0x63,
    ],
    ..MONO65
};

pub const MODELS: [Model; 5] = [MONO65, MONO75, MONO80, MONO87, MONO100];

impl Model {
    pub fn keys(&self) -> Vec<u8> {
        let function_keys = if self.has_function_keys { &FUNCTION_KEYS[..] } else { &[] };
        let all = MONO65_KEYS.iter().chain(function_keys).chain(self.more_keys);
        all.copied().filter(|key| !self.missing_keys.contains(key)).collect()
    }

    pub fn file_name(&self) -> String {
        self.name.replace(' ', "").to_lowercase()
    }

    pub(super) fn effect_code(&self, effect: u8) -> u8 {
        if self.effect_code_one_is_unused && effect > 0 { effect + 1 } else { effect }
    }

    pub(super) fn accepts_name(&self, product: &str) -> bool {
        *self == MONO65 || product.to_ascii_uppercase().contains("MONO")
    }
}
