use super::{Kind, Shared, absent, unlike};
use gilrs::{
    Axis, Button, Event, EventType, Gamepad, GamepadId, Gilrs, GilrsBuilder, ev::state::ButtonData,
};
use serde_json::{Value, json};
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
    (Button::LeftThumb, "Left stick press"),
    (Button::RightThumb, "Right stick press"),
    (Button::DPadUp, "Cross up"),
    (Button::DPadDown, "Cross down"),
    (Button::DPadLeft, "Cross left"),
    (Button::DPadRight, "Cross right"),
    (Button::Mode, "Home button"),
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

fn whole(pad: &Gamepad) -> Value {
    let axes = AXES.map(|(axis, _)| {
        let value = pad.value(axis);
        if matches!(axis, Axis::LeftStickY | Axis::RightStickY) {
            0. - value
        } else {
            value
        }
    });
    let buttons = BUTTONS.map(|(button, _)| {
        let value = pad.button_data(button).map_or(0., ButtonData::value);
        json!({ "pressed": pad.is_pressed(button), "touched": value > 0., "value": value })
    });
    json!({ "axes": axes, "buttons": buttons })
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
    let set = |name: &str, pad| shared.state().set(&format!("pad:{name}"), pad);
    while let Some(need) = shared.needed(Kind::Gamepad, open.is_some(), Duration::ZERO) {
        if need.nothing() {
            open = None;
            for name in std::mem::take(&mut names).values() {
                shared.release(Some((Kind::Gamepad, name)));
                set(name, None);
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
                    shared.release(Some((Kind::Gamepad, name)));
                } else if let Some((part, value)) = read(event)
                    && need.is(name)
                {
                    shared.touch(name, part, json!(value));
                    set(name, Some(whole(&gilrs.gamepad(id))));
                }
            }
        } else {
            std::thread::sleep(Duration::from_secs(1));
        }
        for name in &need.devices {
            let known = names.iter().find(|(_, known)| *known == name);
            let pads = open.as_ref().zip(known);
            let pad = pads.map(|(gilrs, (id, _))| gilrs.gamepad(*id));
            let pad = pad.filter(Gamepad::is_connected);
            set(name, pad.as_ref().map(whole));
            let trouble = absent(name).filter(|_| pad.is_none());
            shared.trouble(Kind::Gamepad, name, trouble);
        }
    }
}
