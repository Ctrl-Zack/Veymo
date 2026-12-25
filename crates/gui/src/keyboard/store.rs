use super::Applied;
use drivers::mono65::{Assignment, Lighting};
use kmcore::{Error, Result};
use std::{env, fs, path::PathBuf};

fn path() -> Option<PathBuf> {
    let base = env::var_os("APPDATA")
        .or_else(|| env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("keymouse").join("mono65.txt"))
}

pub fn load() -> Applied {
    path().and_then(|p| fs::read_to_string(p).ok()).map_or_else(Applied::default, |text| parse(&text))
}

pub fn save(applied: &Applied) -> Result<()> {
    let failed = |e: std::io::Error| Error::Io(format!("could not remember the settings: {e}"));
    let path = path().ok_or_else(|| Error::Io("no folder to remember settings in".into()))?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(failed)?;
    }
    fs::write(path, format(applied)).map_err(failed)
}

fn format(applied: &Applied) -> String {
    let mut text = String::new();
    if let Some(l) = applied.lighting {
        text += &format!("lighting {} {} {}\n", l.effect, l.brightness, l.speed);
    }
    for a in &applied.keys {
        text += &format!("key {} {} {}\n", a.key, a.modifiers, a.sends);
    }
    text
}

fn parse(text: &str) -> Applied {
    let mut applied = Applied::default();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let kind = words.next();
        let values: Vec<u8> = words.filter_map(|w| w.parse().ok()).collect();
        match (kind, <[u8; 3]>::try_from(values)) {
            (Some("lighting"), Ok([effect, brightness, speed])) => {
                applied.lighting = Some(Lighting { effect, brightness, speed });
            }
            (Some("key"), Ok([key, modifiers, sends])) => {
                applied.keys.push(Assignment { key, modifiers, sends });
            }
            _ => {}
        }
    }
    applied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_saving_and_loading() {
        let applied = Applied {
            lighting: Some(Lighting { effect: 8, brightness: 4, speed: 2 }),
            keys: vec![Assignment { key: 0x39, modifiers: 1, sends: 4 }],
        };
        assert_eq!(parse(&format(&applied)), applied);
        assert_eq!(parse("lighting 1 2\nnonsense\nkey 999 0 4"), Applied::default());
    }
}
