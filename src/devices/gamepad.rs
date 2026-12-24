use super::{Kind, Shared, absent, unlike};
use gilrs::{Axis, Button, Event, EventType, GamepadId, Gilrs, GilrsBuilder};
use serde_json::json;
use std::{collections::HashMap, sync::Arc, time::Duration};

const LOOK: Duration = Duration::from_millis(50);

const BUTTONS: [(Button, &str); 17] = [
    (Button::South, "Lower button"),
    (Button::East, "Right button"),
    (Button::West, "Left button"),
    (Button::North, "Upper button"),
    (Button::LeftTrigger, "Left shoulder"),
    (Button::RightTrigger, "Right shoulder"),
    (Button::LeftTrigger2, "Left trigger"),
    (Button::RightTrigger2, "Right trigger"),
    (Button::Select, "Select"),
    (Button::Start, "Start"),
    (Button::Mode, "Home button"),
    (Button::LeftThumb, "Left stick press"),
    (Button::RightThumb, "Right stick press"),
    (Button::DPadUp, "Cross up"),
    (Button::DPadDown, "Cross down"),
    (Button::DPadLeft, "Cross left"),
    (Button::DPadRight, "Cross right"),
];
const AXES: [(Axis, &str); 4] = [
    (Axis::LeftStickX, "Left stick sideways"),
    (Axis::LeftStickY, "Left stick up and down"),
    (Axis::RightStickX, "Right stick sideways"),
    (Axis::RightStickY, "Right stick up and down"),
];

pub fn knows(part: &str) -> bool {
    BUTTONS.iter().any(|(_, name)| *name == part) || AXES.iter().any(|(_, name)| *name == part)
}

fn read(event: EventType) -> Option<(&'static str, f64)> {
    match event {
        EventType::ButtonChanged(button, value, _) => {
            let (_, name) = BUTTONS.iter().find(|(b, _)| *b == button)?;
            Some((name, value.into()))
        }
        EventType::AxisChanged(axis, value, _) => {
            let (_, name) = AXES.iter().find(|(a, _)| *a == axis)?;
            Some((name, value.into()))
        }
        _ => None,
    }
}

type Names = HashMap<GamepadId, String>;

fn meet(gilrs: &Gilrs, names: &mut Names) {
    for (id, pad) in gilrs.gamepads() {
        if !names.contains_key(&id) {
            let taken = |name: &str| names.values().any(|other| other == name);
            let name = unlike(pad.name().trim().to_owned(), taken);
            names.insert(id, name);
        }
    }
}

pub fn serve(shared: Arc<Shared>) {
    let mut open: Option<Gilrs> = None;
    let mut names = Names::new();
    while let Some(need) = shared.needed(Kind::Gamepad, open.is_some(), Duration::ZERO) {
        if need.nothing() {
            open = None;
            for name in std::mem::take(&mut names).values() {
                shared.release(Some(name));
            }
            continue;
        }
        if open.is_none() {
            open = GilrsBuilder::new().with_force_feedback(false).build().ok();
        }
        if let Some(gilrs) = &mut open {
            meet(gilrs, &mut names);
            let mut wait = Some(LOOK);
            while let Some(Event { id, event, .. }) = match wait.take() {
                Some(wait) => gilrs.next_event_blocking(Some(wait)),
                None => gilrs.next_event(),
            } {
                meet(gilrs, &mut names);
                let Some(name) = names.get(&id) else { continue };
                if event == EventType::Disconnected {
                    shared.release(Some(name));
                } else if let Some((part, value)) = read(event)
                    && need.is(name)
                {
                    shared.touch(name, part, json!(value));
                }
            }
        } else {
            std::thread::sleep(Duration::from_secs(1));
        }
        for name in &need.devices {
            let there = names.iter().any(|(id, known)| {
                known == name
                    && open
                        .as_ref()
                        .is_some_and(|gilrs| gilrs.gamepad(*id).is_connected())
            });
            shared.trouble(name, if there { None } else { absent(name) });
        }
    }
}
