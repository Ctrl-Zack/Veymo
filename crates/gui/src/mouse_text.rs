use drivers::bk_mouse::{Action, Settings};

pub fn format(s: &Settings) -> String {
    let numbers = |values: &[u16]| values.iter().map(u16::to_string).collect::<Vec<_>>().join(" ");
    let mut text = format!("dpi {}\nstage {}\n", numbers(&s.dpi.stages), s.dpi.active + 1);
    let single = [
        ("angle", s.dpi.angle_snapping.into()),
        ("ripple", s.dpi.ripple_control.into()),
        ("rate", s.rate_hz),
        ("debounce", s.light.debounce_ms.into()),
        ("light-sleep", s.light.light_sleep_half_min.into()),
        ("deep-sleep", s.light.deep_sleep_min.into()),
        ("invert-scroll", s.invert_scroll.into()),
    ];
    for (name, value) in single {
        text += &format!("{name} {value}\n");
    }
    for a in &s.buttons {
        text += &format!("button {}\n", numbers(&a.0.map(u16::from)));
    }
    text
}

pub fn parse(text: &str, current: &Settings) -> Option<Settings> {
    let mut s = current.clone();
    let mut buttons = Vec::new();
    for line in text.lines() {
        let mut words = line.split_whitespace();
        let name = words.next()?;
        let values = words.map(|w| w.parse().ok()).collect::<Option<Vec<u16>>>()?;
        let first = *values.first()?;
        match name {
            "dpi" => s.dpi.stages = values,
            "stage" => s.dpi.active = usize::from(first.checked_sub(1)?),
            "angle" => s.dpi.angle_snapping = first != 0,
            "ripple" => s.dpi.ripple_control = first != 0,
            "rate" => s.rate_hz = first,
            "debounce" => s.light.debounce_ms = first.try_into().ok()?,
            "light-sleep" => s.light.light_sleep_half_min = first.try_into().ok()?,
            "deep-sleep" => s.light.deep_sleep_min = first.try_into().ok()?,
            "invert-scroll" => s.invert_scroll = first != 0,
            "button" => {
                let bytes = values.into_iter().map(|v| v.try_into().ok()).collect::<Option<Vec<u8>>>()?;
                buttons.push(Action(bytes.try_into().ok()?));
            }
            _ => return None,
        }
    }
    s.buttons = buttons.try_into().ok()?;
    (s.dpi.active < s.dpi.stages.len()).then_some(s)
}

pub fn matches(text: &str, current: &Settings) -> bool {
    parse(text, current).is_some_and(|mut s| {
        s.dpi.active = current.dpi.active;
        s == *current
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use drivers::bk_mouse::{Dpi, Light, LightMode};

    fn settings() -> Settings {
        Settings {
            dpi: Dpi { stages: vec![800, 1600], active: 1, angle_snapping: true, ripple_control: false },
            light: Light {
                mode: LightMode::Flow,
                speed: 3,
                brightness: 4,
                color: [1, 2, 3],
                light_sleep_half_min: 10,
                deep_sleep_min: 15,
                debounce_ms: 8,
            },
            rate_hz: 1000,
            buttons: [2, 3, 4, 5, 6].map(|kind| Action([kind, 0, 0])),
            invert_scroll: true,
        }
    }

    #[test]
    fn a_profile_restores_what_the_page_can_change() {
        let saved = settings();
        let mut other = saved.clone();
        other.dpi.stages = vec![400];
        other.dpi.active = 0;
        other.rate_hz = 125;
        other.light.debounce_ms = 20;
        other.buttons[4] = Action::key(1, 6);
        other.invert_scroll = false;
        assert_eq!(parse(&format(&saved), &other), Some(saved));
    }

    #[test]
    fn settings_the_page_does_not_show_come_from_the_mouse() {
        let mut current = settings();
        current.light.color = [9, 9, 9];
        assert_eq!(parse(&format(&settings()), &current).unwrap().light.color, [9, 9, 9]);
    }

    #[test]
    fn profiles_from_before_scroll_inversion_still_open_and_match() {
        let old = format(&settings()).replace("invert-scroll 1\n", "");
        assert_eq!(parse(&old, &settings()), Some(settings()));
        assert!(matches(&old.replace("stage 2", "stage 1"), &settings()));
        assert!(!matches(&old.replace("rate 1000", "rate 500"), &settings()));
    }

    #[test]
    fn damaged_profiles_are_refused() {
        let good = format(&settings());
        for bad in ["", &good.replace("stage 2", "stage 3"), &good.replace("rate", "speed"), &good.replace("button 2 0 0", "button 2 0")] {
            assert_eq!(parse(bad, &settings()), None);
        }
    }
}
