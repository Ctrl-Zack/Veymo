use kmcore::{
    hid::{self, Hid, HidApi, Interface, Match},
    Error, Result, Transport,
};
use std::time::Duration;

mod models;
#[cfg(test)]
mod tests;
pub use models::*;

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

const VENDOR: u16 = 0x1a2c;
const KEYBOARD_USAGE: (u16, u16) = (1, 6);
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
    model: Model,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detected {
    pub name: String,
    pub usb_id: String,
    pub model: Option<Model>,
}

pub fn detect(api: &mut HidApi) -> Option<Detected> {
    choose(&hid::interfaces_from(api, VENDOR))
}

fn supported_model(i: &Interface) -> Option<Model> {
    MODELS.into_iter().find(|m| i.id == settings(*m) && m.accepts_name(&i.product))
}

fn choose(interfaces: &[Interface]) -> Option<Detected> {
    let is_keyboard = |i: &&Interface| (i.id.usage_page, i.id.usage) == KEYBOARD_USAGE;
    let other = || interfaces.iter().find(is_keyboard).map(|i| (i, None));
    let supported = interfaces.iter().find_map(|i| Some((i, Some(supported_model(i)?))));
    let (found, model) = supported.or_else(other)?;
    let usb_id = format!("{:04X}:{:04X}", found.id.vid, found.id.pid);
    let name = match model {
        Some(model) => model.name.into(),
        None if found.product.is_empty() => format!("Keyboard {usb_id}"),
        None => spaced(&found.product),
    };
    Some(Detected { name, usb_id, model })
}

fn spaced(product: &str) -> String {
    let digits = product.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let letters = &product[..product.len() - digits.len()];
    if letters.is_empty() || digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return product.into();
    }
    format!("{letters} {digits}")
}

pub fn check_keys(model: Model, assignments: &[Assignment], macros: &[Macro]) -> Result<()> {
    key_table(model, assignments, macros).map(|_| ())
}

pub fn supported_delay(ms: u16) -> u16 {
    let ms = ms.clamp(MIN_DELAY_MS, MAX_DELAY_MS);
    let unit = if ms <= LONGEST_IN_TENS_MS { 10 } else { 50 };
    (ms + unit / 2) / unit * unit
}

fn settings(model: Model) -> Match {
    Match { vid: VENDOR, pid: model.usb_pid, usage_page: 0xff01, usage: 1 }
}

pub fn open(model: Model) -> Result<Keyboard<Hid>> {
    let api = hid::api()?;
    Ok(Keyboard::new(Hid::open(&api, settings(model), settings(model))?, model))
}

impl<T: Transport> Keyboard<T> {
    pub fn new(io: T, model: Model) -> Self {
        Keyboard { io, model }
    }

    pub fn write_lighting(&mut self, lighting: Lighting) -> Result<()> {
        self.io.set_feature(&lighting_packet(self.model, lighting)?)
    }

    pub fn write_music(&mut self, mode: MusicMode, level: u8) -> Result<()> {
        self.io.set_feature(&padded(&[7, 0x23, 0x45, 0x67, 0x89, mode as u8, level]))
    }

    pub fn write_keys(&mut self, assignments: &[Assignment], macros: &[Macro]) -> Result<()> {
        let (actions, replacements) = key_table(self.model, assignments, macros)?;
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

fn lighting_packet(model: Model, l: Lighting) -> Result<[u8; PACKET]> {
    let known = usize::from(l.effect) < EFFECTS.len();
    if !known || l.brightness > MAX_LEVEL || l.speed > MAX_LEVEL {
        return Err(Error::Invalid("lighting value out of range".into()));
    }
    Ok(padded(&[7, 0xff, 0xff, model.effect_code(l.effect), l.brightness, l.speed]))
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

fn check_trigger_keys(model: Model, assignments: &[Assignment], macros: &[Macro]) -> Result<()> {
    let mut seen = Vec::new();
    for key in assignments.iter().map(|a| a.key).chain(macros.iter().map(|m| m.key)) {
        if !model.keys().contains(&key) {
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

fn key_table(model: Model, assignments: &[Assignment], macros: &[Macro]) -> Result<(Packets, Packets)> {
    check_trigger_keys(model, assignments, macros)?;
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
