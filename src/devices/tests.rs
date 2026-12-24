use super::*;
use std::sync::mpsc;

fn watched(all: &[&str], fresh: &[&str]) -> Watched {
    let set = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect();
    Watched {
        controls: set(all),
        fresh: set(fresh),
    }
}

fn values(devices: &Devices) -> Vec<Value> {
    devices.news().into_iter().map(|news| news.1).collect()
}

#[test]
fn a_control_counts_while_it_plays_and_keeps_its_place() {
    let devices = Devices::new(false);
    let (send, woken) = mpsc::channel();
    devices.on_news(move || send.send(()).unwrap());
    devices.watch(watched(
        &["Key A", "Knob 1 on Box"],
        &["Key A", "Knob 1 on Box"],
    ));
    devices.touch("Knob 1 on Box", json!(0.5));
    assert!(devices.news().is_empty() && !devices.takes("Key A"));
    devices.play(true);
    assert_eq!(values(&devices), [json!(0.5)]);
    assert!(devices.takes("Key A") && !devices.takes("Key B"));
    for value in [1, 1, 0, 1] {
        devices.touch("Key A", json!(value));
        devices.touch("Key B", json!(value));
    }
    assert_eq!(values(&devices), [json!(1), json!(0), json!(1)]);
    assert_eq!(woken.try_iter().count(), 2, "once for each lot");
    devices.play(false);
    devices.touch("Key A", json!(0));
    assert!(devices.news().is_empty());
    devices.play(true);
    assert_eq!(values(&devices), [json!(0)]);
    devices.watch(watched(&["Knob 1 on Box"], &["Knob 1 on Box"]));
    assert_eq!(
        values(&devices),
        [json!(0.5)],
        "a new listener hears the last place"
    );
    devices.watch(watched(&["Knob 1 on Box"], &[]));
    assert!(devices.news().is_empty());
}

#[test]
fn a_missing_device_is_told_and_held_buttons_are_let_go() {
    let devices = Devices::new(false);
    devices.play(true);
    devices.watch(watched(&["Note C4 on Box", "Knob 1 on Box"], &[]));
    let shared = &devices.0.shared;
    shared.touch("Box", "Note C4", 1.);
    shared.touch("Box", "Knob 1", 0.25);
    devices.news();
    shared.release(Some("Box"));
    shared.trouble("Box", absent("Box"));
    let news = devices.news();
    assert_eq!(news[0], News("Note C4 on Box".into(), json!(0), None));
    let trouble = Some("Box is not connected.".to_owned());
    assert!(news[1..].contains(&News("Knob 1 on Box".into(), json!(0.25), trouble)));
    shared.trouble("Box", None);
    assert!(devices.news().iter().all(|news| news.2.is_none()));
}

#[test]
fn learning_takes_what_really_moves() {
    let learned = |touches: &[(&str, f64)]| {
        let devices = Devices::new(false);
        devices.touch("Knob 7 on Box", json!(0.5));
        let (send, heard) = mpsc::channel();
        devices.learn(move |control| send.send(control).unwrap());
        for (control, value) in touches {
            devices.touch(control, json!(value));
        }
        heard.try_recv().ok()
    };
    let stick = "Left stick sideways on Pad";
    assert_eq!(learned(&[(stick, 0.1), ("Knob 7 on Box", 0.51)]), None);
    assert_eq!(learned(&[(stick, -0.6)]).as_deref(), Some(stick));
    let knob = Some("Knob 7 on Box");
    assert_eq!(learned(&[("Knob 7 on Box", 0.6)]).as_deref(), knob);
    assert_eq!(learned(&[("Knob 8 on Box", 0.6)]), None);
    assert_eq!(
        learned(&[("Knob 8 on Box", 1.)]).as_deref(),
        Some("Knob 8 on Box")
    );
    assert_eq!(
        learned(&[("Key A", 1.), ("Key B", 1.)]).as_deref(),
        Some("Key A")
    );
}

#[test]
fn midi_messages_become_named_controls() {
    let read = |message: &[u8]| midi::read(message);
    let named = |name: &str, value| Some((name.to_owned(), value));
    assert_eq!(read(&[0x90, 60, 3]), named("Note C4", 1.));
    assert_eq!(read(&[0x90, 60, 0]), named("Note C4", 0.));
    assert_eq!(read(&[0xb0, 21, 127]), named("Knob 21", 1.));
    assert_eq!(read(&[0xb9, 21, 0]), named("Knob 21 (channel 10)", 0.));
    assert_eq!(read(&[0xe0, 0, 64]), named("Pitch bend", 0.));
    assert_eq!(read(&[0xe0, 127, 127]), named("Pitch bend", 1.));
    assert_eq!(read(&[0xe0, 0, 0]), named("Pitch bend", -1.));
    assert_eq!((read(&[0xf8]), read(&[0xb0, 123, 0])), (None, None));
    #[cfg(target_os = "linux")]
    assert_eq!(
        midi::plain("nanoKONTROL2:nanoKONTROL2 MIDI 1 20:0"),
        "nanoKONTROL2"
    );
}
