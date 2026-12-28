use drivers::mono65::{Keyboard, Model, MusicMode};
use kmcore::{hid::Hid, loudness::Loudness, Result};
use std::time::Duration;

pub const TICK: Duration = Duration::from_millis(40);
const QUIETEST_MAXIMUM: f32 = 0.02;
const FADE_PER_TICK: f32 = 0.995;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    pub mode: MusicMode,
    pub sensitivity: f32,
}

pub struct Music {
    pub options: Options,
    keyboard: Keyboard<Hid>,
    loudness: Loudness,
    levels: Levels,
}

impl Music {
    pub fn start(model: Model, options: Options) -> Result<Self> {
        let keyboard = drivers::mono65::open(model)?;
        Ok(Music { options, keyboard, loudness: Loudness::new()?, levels: Levels::default() })
    }

    pub fn tick(&mut self) -> Result<()> {
        let level = self.levels.next(self.loudness.peak(), self.options.sensitivity);
        self.keyboard.write_music(self.options.mode, level)
    }
}

struct Levels {
    recent_maximum: f32,
}

impl Default for Levels {
    fn default() -> Self {
        Levels { recent_maximum: QUIETEST_MAXIMUM }
    }
}

impl Levels {
    fn next(&mut self, peak: f32, sensitivity: f32) -> u8 {
        self.recent_maximum = (self.recent_maximum * FADE_PER_TICK).max(peak).max(QUIETEST_MAXIMUM);
        let share = peak / self.recent_maximum;
        (share * share * sensitivity * 255.0).clamp(0.0, 255.0) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_dark_and_beats_are_bright() {
        let mut levels = Levels::default();
        assert_eq!(levels.next(0.0, 1.0), 0);
        assert_eq!(levels.next(0.5, 1.0), 255);
        assert!(levels.next(0.25, 1.0) < 80);
        assert!(levels.next(0.25, 2.0) > 100);
    }

    #[test]
    fn quiet_music_becomes_bright_after_loud_music() {
        let mut levels = Levels::default();
        levels.next(1.0, 1.0);
        let first = levels.next(0.2, 1.0);
        let last = (0..400).map(|_| levels.next(0.2, 1.0)).last().unwrap();
        assert!(first < 20 && last > 200);
    }

    #[test]
    fn faint_noise_stays_dim() {
        assert!(Levels::default().next(0.002, 1.0) < 5);
    }
}
