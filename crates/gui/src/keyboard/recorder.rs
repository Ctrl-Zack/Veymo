use drivers::mono65::{supported_delay, Step, MAX_STEPS, MIN_DELAY_MS};
use std::time::{Duration, Instant};

const DIGITS: [char; 10] = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'];
const SHIFTED_DIGITS: [char; 10] = ['!', '@', '#', '$', '%', '^', '&', '*', '(', ')'];
const OTHER_KEYS: [(char, u8); 50] = [
    ('\n', 40), ('\u{1b}', 41), ('\u{8}', 42), ('\t', 43), ('\u{19}', 43), (' ', 44),
    ('-', 45), ('_', 45), ('=', 46), ('+', 46), ('[', 47), ('{', 47), (']', 48), ('}', 48),
    ('\\', 49), ('|', 49), (';', 51), (':', 51), ('\'', 52), ('"', 52), ('`', 53), ('~', 53),
    (',', 54), ('<', 54), ('.', 55), ('>', 55), ('/', 56), ('?', 56),
    ('\u{14}', 57), ('\u{f731}', 70), ('\u{f72f}', 71), ('\u{f730}', 72), ('\u{f727}', 73),
    ('\u{f729}', 74), ('\u{f72c}', 75), ('\u{7f}', 76), ('\u{f72b}', 77), ('\u{f72d}', 78),
    ('\u{f703}', 79), ('\u{f702}', 80), ('\u{f701}', 81), ('\u{f700}', 82),
    ('\u{11}', 0xe0), ('\u{10}', 0xe1), ('\u{12}', 0xe2), ('\u{17}', 0xe3), ('\u{16}', 0xe4),
    ('\u{15}', 0xe5), ('\u{13}', 0xe6), ('\u{18}', 0xe3),
];

pub fn usage(text: &str) -> Option<u8> {
    let c = text.chars().next()?;
    let position = |list: &[char]| list.iter().position(|&x| x == c).map(|i| 30 + i as u8);
    match c {
        'a'..='z' => Some(c as u8 - b'a' + 4),
        'A'..='Z' => Some(c as u8 - b'A' + 4),
        '\u{f704}'..='\u{f70f}' => Some((c as u32 - 0xf704) as u8 + 58),
        _ => position(&DIGITS)
            .or_else(|| position(&SHIFTED_DIGITS))
            .or_else(|| OTHER_KEYS.iter().find(|k| k.0 == c).map(|k| k.1)),
    }
}

pub struct Recorder {
    steps: Vec<Step>,
    held: Vec<u8>,
    keep_timing: bool,
    last: Option<Instant>,
}

impl Recorder {
    pub fn new(keep_timing: bool) -> Self {
        Recorder { steps: Vec::new(), held: Vec::new(), keep_timing, last: None }
    }

    pub fn key(&mut self, key: u8, release: bool, now: Instant) {
        let position = self.held.iter().position(|&k| k == key);
        match (release, position) {
            (false, None) if self.has_room() => self.held.push(key),
            (true, Some(i)) => drop(self.held.remove(i)),
            _ => return,
        }
        let since = self.last.replace(now).map_or(Duration::ZERO, |last| now - last);
        if let Some(step) = self.steps.last_mut().filter(|_| self.keep_timing) {
            step.delay_ms = supported_delay(u16::try_from(since.as_millis()).unwrap_or(u16::MAX));
        }
        self.steps.push(Step { key, release, delay_ms: MIN_DELAY_MS });
    }

    pub fn has_room(&self) -> bool {
        self.steps.len() + self.held.len() + 2 <= MAX_STEPS
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn finish(mut self) -> Vec<Step> {
        while let Some(key) = self.held.pop() {
            self.steps.push(Step { key, release: true, delay_ms: MIN_DELAY_MS });
        }
        self.steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use drivers::mono65::{check_keys, Macro, MONO65};

    fn is_valid(steps: Vec<Step>) -> bool {
        check_keys(MONO65, &[], &[Macro { key: 0x39, repeat: 1, steps }]).is_ok()
    }

    #[test]
    fn shifted_characters_are_the_same_key() {
        assert_eq!(usage("a"), Some(4));
        assert_eq!(usage("A"), Some(4));
        assert_eq!(usage("1"), usage("!"));
        assert_eq!(usage("0"), Some(39));
        assert_eq!(usage("/"), usage("?"));
        assert_eq!(usage("\u{f70f}"), Some(69));
        assert_eq!(usage("é"), None);
        assert_eq!(usage(""), None);
    }

    #[test]
    fn keys_still_held_are_released_at_the_end() {
        let mut recorder = Recorder::new(false);
        let now = Instant::now();
        recorder.key(4, true, now);
        recorder.key(0xe0, false, now);
        recorder.key(4, false, now);
        recorder.key(4, false, now);
        let order: Vec<_> = recorder.finish().iter().map(|s| (s.key, s.release)).collect();
        assert_eq!(order, [(0xe0, false), (4, false), (4, true), (0xe0, true)]);
    }

    #[test]
    fn real_timing_is_kept_only_when_asked() {
        let now = Instant::now();
        let delay = |keep| {
            let mut recorder = Recorder::new(keep);
            recorder.key(4, false, now);
            recorder.key(4, true, now + Duration::from_millis(123));
            recorder.finish()[0].delay_ms
        };
        assert_eq!((delay(false), delay(true)), (10, 120));
    }

    #[test]
    fn recording_never_outgrows_the_keyboard() {
        let mut recorder = Recorder::new(false);
        let now = Instant::now();
        for key in 4..60 {
            recorder.key(key, false, now);
        }
        let steps = recorder.finish();
        assert_eq!(steps.len(), MAX_STEPS);
        assert!(is_valid(steps));
    }
}
