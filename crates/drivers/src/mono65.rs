use kmcore::{
    hid::{self, Hid, HidApi, Match},
    Error, Result, Transport,
};
use std::time::Duration;

#[cfg(test)]
mod tests;

pub const EFFECTS: [&str; 19] = [
    "Steady", "Breathing", "Fade on key press", "Neon stream", "Streamer", "Flowing light",
    "Dripping ripples", "Sparkle", "Flash away", "Fading shadow", "Ripples", "Bloom", "Marquee",
    "Rotating storm", "Serpentine", "Twinkling stars", "Retro snake", "Diagonal", "Sine wave",
];
pub const MAX_LEVEL: u8 = 4;
pub const MAX_REPLACEMENTS: usize = 12;
pub const MAX_SHORTCUTS: usize = 12;

pub const KEYS: [u8; 66] = [
    0x29, 0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2d, 0x2e, 0x2a, 0x4a,
    0x2b, 0x14, 0x1a, 0x08, 0x15, 0x17, 0x1c, 0x18, 0x0c, 0x12, 0x13, 0x2f, 0x30, 0x31, 0x4c,
    0x39, 0x04, 0x16, 0x07, 0x09, 0x0a, 0x0b, 0x0d, 0x0e, 0x0f, 0x33, 0x34, 0x28, 0x4b,
    0xe1, 0x1d, 0x1b, 0x06, 0x19, 0x05, 0x11, 0x10, 0x36, 0x37, 0x38, 0xe5, 0x52, 0x4e,
    0xe0, 0xe3, 0xe2, 0x2c, 0xe6, 0x50, 0x51, 0x4f,
];

const SETTINGS: Match = Match { vid: 0x1a2c, pid: 0x6180, usage_page: 0xff01, usage: 1 };
const PACKET: usize = 64;
const MACRO_SLOT: usize = 64;
const RELEASE: u8 = 0x80;
const SHORTEST_DELAY: u8 = 1;
const PACKET_GAP: Duration = Duration::from_millis(35);
const TABLE_GAP: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lighting {
    pub effect: u8,
    pub brightness: u8,
    pub speed: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Assignment {
    pub key: u8,
    pub modifiers: u8,
    pub sends: u8,
}

pub struct Keyboard<T> {
    io: T,
}

pub fn is_connected(api: &mut HidApi) -> bool {
    hid::is_connected(api, SETTINGS)
}

pub fn check_keys(assignments: &[Assignment]) -> Result<()> {
    key_table(assignments).map(|_| ())
}

pub fn open() -> Result<Keyboard<Hid>> {
    let api = hid::api()?;
    Ok(Keyboard::new(Hid::open(&api, SETTINGS, SETTINGS)?))
}

impl<T: Transport> Keyboard<T> {
    pub fn new(io: T) -> Self {
        Keyboard { io }
    }

    pub fn write_lighting(&mut self, lighting: Lighting) -> Result<()> {
        self.io.set_feature(&lighting_packet(lighting)?)
    }

    pub fn write_keys(&mut self, assignments: &[Assignment]) -> Result<()> {
        let (macros, replacements) = key_table(assignments)?;
        for packet in macros {
            self.io.set_feature(&packet)?;
            self.io.sleep(PACKET_GAP);
        }
        self.io.sleep(TABLE_GAP);
        for packet in replacements {
            self.io.set_feature(&packet)?;
            self.io.sleep(PACKET_GAP);
        }
        Ok(())
    }
}

fn lighting_packet(l: Lighting) -> Result<[u8; PACKET]> {
    let known = usize::from(l.effect) < EFFECTS.len();
    if !known || l.brightness > MAX_LEVEL || l.speed > MAX_LEVEL {
        return Err(Error::Invalid("lighting value out of range".into()));
    }
    Ok(padded(&[7, 0xff, 0xff, l.effect, l.brightness, l.speed]))
}

fn padded(start: &[u8]) -> [u8; PACKET] {
    let mut packet = [0; PACKET];
    packet[..start.len()].copy_from_slice(start);
    packet
}

type Packets = Vec<[u8; PACKET]>;

fn key_table(assignments: &[Assignment]) -> Result<(Packets, Packets)> {
    for (i, a) in assignments.iter().enumerate() {
        if !KEYS.contains(&a.key) || a.sends < 4 || a.modifiers > 15 {
            return Err(Error::Invalid("unknown key".into()));
        }
        if assignments[..i].iter().any(|b| b.key == a.key) {
            return Err(Error::Invalid("the same key is changed twice".into()));
        }
    }
    let (single, shortcuts): (Vec<Assignment>, Vec<Assignment>) =
        assignments.iter().partition(|a| a.modifiers == 0);
    if single.len() > MAX_REPLACEMENTS || shortcuts.len() > MAX_SHORTCUTS {
        return Err(Error::Invalid(format!(
            "the keyboard holds {MAX_REPLACEMENTS} replaced keys and {MAX_SHORTCUTS} shortcuts"
        )));
    }

    let mut actions = [0; MAX_SHORTCUTS * MACRO_SLOT];
    for (slot, shortcut) in actions.chunks_exact_mut(MACRO_SLOT).zip(&shortcuts) {
        let bytes = shortcut_slot(shortcut);
        slot[..bytes.len()].copy_from_slice(&bytes);
    }
    let mut replaced = [0; 48];
    for (i, a) in single.iter().enumerate() {
        replaced[i] = a.key;
        replaced[MAX_REPLACEMENTS + i] = a.sends;
    }

    let mut macros = vec![padded(&[7, 0x01, 0x23, 0x45, 0x67])];
    macros.extend(framed(0x88, &actions));
    macros.push(padded(&[7, 0xab, 0xcd, 0xef]));
    let mut replacements = vec![padded(&[7, 0x76, 0x54, 0x32, 0x10])];
    replacements.extend(framed(0x99, &replaced));
    replacements.push(padded(&[7, 0xfe, 0xdc, 0xba]));
    Ok((macros, replacements))
}

fn shortcut_slot(shortcut: &Assignment) -> Vec<u8> {
    let held = || (0..4u8).filter(|bit| shortcut.modifiers & (1 << bit) != 0).map(|bit| 0xe0 + bit);
    let mut slot = vec![0, 0, shortcut.key, 1];
    for key in held().chain([shortcut.sends]) {
        slot.extend([key, SHORTEST_DELAY]);
    }
    for key in [shortcut.sends].into_iter().chain(held().rev()) {
        slot.extend([key, RELEASE | SHORTEST_DELAY]);
    }
    slot
}

fn framed(marker: u8, data: &[u8]) -> Packets {
    data.chunks(48)
        .map(|part| {
            let mut packet = [0; PACKET];
            for (group, bytes) in packet.chunks_exact_mut(8).zip(part.chunks(6)) {
                group[..2].copy_from_slice(&[7, marker]);
                group[2..2 + bytes.len()].copy_from_slice(bytes);
            }
            packet
        })
        .collect()
}
