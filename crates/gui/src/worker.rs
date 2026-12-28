use drivers::bk_mouse::{self as bk, Event, Link, Model, Settings};
use kmcore::{Error, Transport};
use std::{
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::Duration,
};

#[derive(Debug, Clone, PartialEq)]
pub struct Missing {
    pub name: Option<String>,
    pub state: &'static str,
    pub why: String,
}

pub enum Update {
    Missing(Missing),
    Loaded(Model, Link, Settings),
    Applied(Settings),
    ApplyFailed(String, Option<Settings>),
    Battery { percent: u8, charging: bool },
    DpiStage(usize),
}

enum Ended {
    Unplugged,
    WindowClosed,
}

pub fn name(model: Model) -> String {
    format!("IGNIX {}", model.name)
}

fn missing(error: Error, seen: &mut Option<Model>) -> Missing {
    if !matches!(error, Error::Timeout(_)) {
        *seen = None;
    }
    let (name, state, why) = match error {
        Error::Timeout(_) => (
            seen.map(name),
            "Not answering",
            "The mouse is not answering. Move or click it to wake it up.".into(),
        ),
        Error::Unsupported(name) => {
            let why = format!("{name} is not supported yet. Nothing was sent to change it.");
            (Some(name), "Not supported yet", why)
        }
        Error::Io(e) => {
            (None, "Not connected", format!("{e}. Connect the mouse, and close the IGNIX V2 app if it is open."))
        }
        e => (None, "Not connected", e.to_string()),
    };
    Missing { name, state, why }
}

pub fn run(requests: Receiver<Settings>, send: impl Fn(Update)) {
    let mut seen = None;
    let mut last = None;
    loop {
        let opened = bk::open().and_then(|(model, link, mut mouse)| {
            seen = Some(model);
            mouse.read_settings().map(|settings| (model, link, mouse, settings))
        });
        let now = match opened {
            Ok((model, link, mut mouse, settings)) => {
                send(Update::Loaded(model, link, settings));
                match serve(&requests, &send, model, &mut mouse) {
                    Ended::WindowClosed => return,
                    Ended::Unplugged => {}
                }
                seen = None;
                let why = "Mouse unplugged. Waiting for it to come back.".into();
                Missing { name: None, state: "Not connected", why }
            }
            Err(e) => missing(e, &mut seen),
        };
        if last.as_ref() != Some(&now) {
            send(Update::Missing(now.clone()));
            last = Some(now);
        }
        if let Err(RecvTimeoutError::Disconnected) = requests.recv_timeout(Duration::from_secs(2)) {
            return;
        }
    }
}

fn serve<T: Transport>(
    requests: &Receiver<Settings>,
    send: &impl Fn(Update),
    model: Model,
    mouse: &mut bk::Mouse<T>,
) -> Ended {
    loop {
        match requests.recv_timeout(Duration::from_millis(500)) {
            Ok(wanted) => match mouse.write_settings(&wanted) {
                Ok(stored) => send(Update::Applied(stored)),
                Err(e) => {
                    let now = mouse.read_settings().ok();
                    send(Update::ApplyFailed(e.to_string(), now));
                }
            },
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ended::WindowClosed,
        }
        loop {
            match mouse.poll_event() {
                Ok(Some((id, _))) if id != model.id => return Ended::Unplugged,
                Ok(Some((_, Event::Battery { percent, charging }))) => {
                    send(Update::Battery { percent, charging });
                }
                Ok(Some((_, Event::DpiStage(n @ 1..)))) => {
                    send(Update::DpiStage(usize::from(n) - 1));
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => return Ended::Unplugged,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sleeping_mouse_keeps_its_name_until_it_is_unplugged() {
        let mut seen = Some(bk::F5V2);
        let asleep = missing(Error::Timeout("mouse"), &mut seen);
        assert_eq!((asleep.name.as_deref(), asleep.state), (Some("IGNIX F5V2"), "Not answering"));
        assert_eq!(missing(Error::Io("gone".into()), &mut seen).name, None);
        assert_eq!(missing(Error::Timeout("mouse"), &mut seen).name, None);
    }

    #[test]
    fn unsupported_mice_are_named() {
        let found = missing(Error::Unsupported("IGNIX F7PRO V2".into()), &mut None);
        assert_eq!((found.name.as_deref(), found.state), (Some("IGNIX F7PRO V2"), "Not supported yet"));
    }
}
