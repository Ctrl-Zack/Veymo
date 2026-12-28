use super::Applied;
use crate::files;
use drivers::mono65::{Assignment, Lighting, Macro, Model, Step};
use kmcore::Result;

fn file(model: Model) -> String {
    format!("{}.txt", model.file_name())
}

pub fn load(model: Model) -> Applied {
    files::read(&file(model)).map_or_else(|_| Applied::default(), |text| parse(&text))
}

pub fn save(model: Model, applied: &Applied) -> Result<()> {
    files::write(&file(model), &format(applied))
}

pub fn format(applied: &Applied) -> String {
    let mut text = String::new();
    if let Some(l) = applied.lighting {
        text += &format!("lighting {} {} {}\n", l.effect, l.brightness, l.speed);
    }
    for a in &applied.keys {
        text += &format!("key {} {} {}\n", a.key, a.modifiers, a.sends);
    }
    for m in &applied.macros {
        text += &format!("macro {} {}", m.key, m.repeat);
        for s in &m.steps {
            text += &format!(" {}:{}:{}", if s.release { "up" } else { "down" }, s.key, s.delay_ms);
        }
        text.push('\n');
    }
    text
}

fn parse_macro(line: &str) -> Option<Macro> {
    let mut words = line.strip_prefix("macro ")?.split_whitespace();
    let key = words.next()?.parse().ok()?;
    let repeat = words.next()?.parse().ok()?;
    let step = |word: &str| {
        let (action, rest) = word.split_once(':')?;
        let (key, delay) = rest.split_once(':')?;
        Some(Step { key: key.parse().ok()?, release: action == "up", delay_ms: delay.parse().ok()? })
    };
    Some(Macro { key, repeat, steps: words.map(step).collect::<Option<_>>()? })
}

pub fn parse(text: &str) -> Applied {
    let mut applied = Applied::default();
    for line in text.lines() {
        applied.macros.extend(parse_macro(line));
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
            macros: vec![Macro {
                key: 0x29,
                repeat: 2,
                steps: vec![
                    Step { key: 4, release: false, delay_ms: 50 },
                    Step { key: 4, release: true, delay_ms: 10 },
                ],
            }],
        };
        assert_eq!(parse(&format(&applied)), applied);
        assert_eq!(parse("lighting 1 2\nnonsense\nkey 999 0 4\nmacro 4\nmacro 4 1 down:4"), Applied::default());
    }
}
