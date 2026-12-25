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
pub const MAX_MACROS: usize = 12;
pub const MAX_STEPS: usize = 30;
pub const MIN_DELAY_MS: u16 = 10;
pub const MAX_DELAY_MS: u16 = 1550;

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
const FIFTY_MS_UNIT: u8 = 0x20;
const LONGEST_IN_TENS_MS: u16 = 310;
const PACKET_GAP: Duration = Duration::from_millis(35);
const TABLE_GAP: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lighting {
    pub effect: u8,
    pub brightness: u8,
    pub speed: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicMode {
    One = 1,
    Two = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Assignment {
    pub key: u8,
    pub modifiers: u8,
    pub sends: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Step {
    pub key: u8,
    pub release: bool,
    pub delay_ms: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Macro {
    pub key: u8,
    pub repeat: u8,
    pub steps: Vec<Step>,
}

pub struct Keyboard<T> {
    io: T,
}

pub fn is_connected(api: &mut HidApi) -> bool {
    hid::is_connected(api, SETTINGS)
}

pub fn check_keys(assignments: &[Assignment], macros: &[Macro]) -> Result<()> {
    key_table(assignments, macros).map(|_| ())
}

pub fn supported_delay(ms: u16) -> u16 {
    let ms = ms.clamp(MIN_DELAY_MS, MAX_DELAY_MS);
    let unit = if ms <= LONGEST_IN_TENS_MS { 10 } else { 50 };
    (ms + unit / 2) / unit * unit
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

    pub fn write_music(&mut self, mode: MusicMode, level: u8) -> Result<()> {
        self.io.set_feature(&padded(&[7, 0x23, 0x45, 0x67, 0x89, mode as u8, level]))
    }

    pub fn write_keys(&mut self, assignments: &[Assignment], macros: &[Macro]) -> Result<()> {
        let (actions, replacements) = key_table(assignments, macros)?;
        for packet in actions {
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

fn invalid<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}

fn check_trigger_keys(assignments: &[Assignment], macros: &[Macro]) -> Result<()> {
    let mut seen = Vec::new();
    for key in assignments.iter().map(|a| a.key).chain(macros.iter().map(|m| m.key)) {
        if !KEYS.contains(&key) {
            return invalid("unknown key");
        }
        if seen.contains(&key) {
            return invalid("the same key is used twice");
        }
        seen.push(key);
    }
    Ok(())
}

fn check_macro(m: &Macro) -> Result<()> {
    if m.steps.is_empty() {
        return invalid("a macro has no steps yet");
    }
    if m.steps.len() > MAX_STEPS {
        return invalid(format!("a macro can have at most {MAX_STEPS} steps"));
    }
    if m.repeat == 0 {
        return invalid("a macro must run at least once");
    }
    let mut held = Vec::new();
    for step in &m.steps {
        let position = held.iter().position(|&key| key == step.key);
        match (step.release, position) {
            (false, None) if step.key >= 4 => held.push(step.key),
            (true, Some(i)) => drop(held.remove(i)),
            (false, None) => return invalid("unknown key"),
            (false, Some(_)) => return invalid("a macro presses a key that is already down"),
            (true, None) => return invalid("a macro releases a key that is not down"),
        }
    }
    if held.is_empty() { Ok(()) } else { invalid("a macro never releases a key it presses") }
}

fn key_table(assignments: &[Assignment], macros: &[Macro]) -> Result<(Packets, Packets)> {
    check_trigger_keys(assignments, macros)?;
    macros.iter().try_for_each(check_macro)?;
    if assignments.iter().any(|a| a.sends < 4 || a.modifiers > 15) {
        return invalid("unknown key");
    }
    let (single, shortcuts): (Vec<Assignment>, Vec<Assignment>) =
        assignments.iter().partition(|a| a.modifiers == 0);
    if single.len() > MAX_REPLACEMENTS {
        return invalid(format!("the keyboard holds {MAX_REPLACEMENTS} replaced keys"));
    }
    if shortcuts.len() + macros.len() > MAX_MACROS {
        return invalid(format!("the keyboard holds {MAX_MACROS} shortcuts and macros together"));
    }

    let mut slots = [0; MAX_MACROS * MACRO_SLOT];
    let stored = shortcuts.iter().map(shortcut_macro).chain(macros.iter().cloned());
    for (slot, m) in slots.chunks_exact_mut(MACRO_SLOT).zip(stored) {
        slot[2..4].copy_from_slice(&[m.key, m.repeat]);
        for (action, step) in slot[4..].chunks_exact_mut(2).zip(&m.steps) {
            action.copy_from_slice(&[step.key, timing(step)]);
        }
    }
    let mut replaced = [0; 48];
    for (i, a) in single.iter().enumerate() {
        replaced[i] = a.key;
        replaced[MAX_REPLACEMENTS + i] = a.sends;
    }

    let mut actions = vec![padded(&[7, 0x01, 0x23, 0x45, 0x67])];
    actions.extend(framed(0x88, &slots));
    actions.push(padded(&[7, 0xab, 0xcd, 0xef]));
    let mut replacements = vec![padded(&[7, 0x76, 0x54, 0x32, 0x10])];
    replacements.extend(framed(0x99, &replaced));
    replacements.push(padded(&[7, 0xfe, 0xdc, 0xba]));
    Ok((actions, replacements))
}

fn timing(step: &Step) -> u8 {
    let ms = supported_delay(step.delay_ms);
    let delay = if ms <= LONGEST_IN_TENS_MS { ms / 10 } else { ms / 50 | u16::from(FIFTY_MS_UNIT) };
    delay as u8 | if step.release { RELEASE } else { 0 }
}

fn shortcut_macro(shortcut: &Assignment) -> Macro {
    let modifiers = (0..4u8).filter(|bit| shortcut.modifiers & (1 << bit) != 0).map(|bit| 0xe0 + bit);
    let keys: Vec<u8> = modifiers.chain([shortcut.sends]).collect();
    let step = |release| move |&key: &u8| Step { key, release, delay_ms: MIN_DELAY_MS };
    let steps = keys.iter().map(step(false)).chain(keys.iter().rev().map(step(true))).collect();
    Macro { key: shortcut.key, repeat: 1, steps }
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
