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
    shared.touch("Box", "Note C4", json!(1.));
    shared.touch("Box", "Knob 1", json!(0.25));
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
        devices.learn(Wish::default(), move |control| send.send(control).unwrap());
        for (control, value) in touches {
            devices.touch(control, json!(value));
        }
        heard.try_recv().ok()
    };
    let stick = "Left stick sideways on Pad";
    assert_eq!(learned(&[(stick, 0.1), ("Knob 7 on Box", 0.51)]), None);
    assert_eq!(learned(&[(stick, -0.6)]).as_deref(), Some(stick));
    let knob = Some("Knob 7 on Box");
    assert_eq!(learned(&[("Knob 7 on Box", 0.7)]).as_deref(), knob);
    assert_eq!(learned(&[("Knob 8 on Box", 0.6)]), None);
    assert_eq!(
        learned(&[("Knob 8 on Box", 1.), ("Knob 8 on Box", 0.)]).as_deref(),
        Some("Knob 8 on Box")
    );
    assert_eq!(
        learned(&[("Key A", 1.), ("Key B", 1.)]).as_deref(),
        Some("Key A")
    );
}

#[test]
fn midi_messages_become_named_controls() {
    let read = |message: &[u8]| midi::Keys::default().read(message);
    let named = |name: &str, value: f64| vec![(name.to_owned(), json!(value))];
    let knob = |message: &[u8]| read(message)[..1].to_vec();
    let mut keys = midi::Keys::default();
    let mut play = |message: &[u8]| keys.read(message);
    let turned = |name: &str, on: u8, held: Value| {
        vec![(name.to_owned(), json!(on)), ("Notes".to_owned(), held)]
    };
    assert_eq!(
        play(&[0x90, 60, 127]),
        turned("Note C4", 1, json!([[60, 1.]]))
    );
    let both = json!([[60, 1.], [67, 1.]]);
    assert_eq!(play(&[0x90, 67, 127]), turned("Note G4", 1, both));
    assert_eq!(
        play(&[0x90, 60, 0]),
        turned("Note C4", 0, json!([[67, 1.]]))
    );
    assert_eq!(play(&[0xb0, 123, 0]), turned("Note G4", 0, json!([])));
    assert_eq!(knob(&[0xb0, 21, 127]), named("Knob 21", 1.));
    assert_eq!(read(&[0xb9, 21, 0]), named("Knob 21 (channel 10)", 0.));
    assert_eq!(read(&[0xe0, 0, 64]), named("Pitch bend", 0.));
    assert_eq!(read(&[0xe0, 127, 127]), named("Pitch bend", 1.));
    assert_eq!(read(&[0xe0, 0, 0]), named("Pitch bend", -1.));
    assert_eq!((read(&[0xf8]), read(&[0xb0, 123, 0])), (vec![], vec![]));
    #[cfg(target_os = "linux")]
    assert_eq!(
        midi::plain("nanoKONTROL2:nanoKONTROL2 MIDI 1 20:0"),
        "nanoKONTROL2"
    );
}

#[test]
fn an_endless_knob_is_told_by_its_even_steps() {
    let learned = |codes: &[u8]| {
        let (devices, mut keys) = (Devices::new(false), midi::Keys::default());
        let (send, heard) = mpsc::channel();
        devices.learn(Wish::default(), move |control| send.send(control).unwrap());
        for code in codes {
            for (part, value) in keys.read(&[0xb0, 21, *code]) {
                devices.0.shared.touch("Box", &part, value);
            }
        }
        heard.try_recv().ok()
    };
    let endless = Some("Endless knob 21 on Box".to_owned());
    for codes in [&[1, 1][..], &[127, 127], &[65, 65], &[1, 3, 127, 2, 2]] {
        assert_eq!(learned(codes), endless, "{codes:?}");
    }
    let knob = Some("Knob 21 on Box".to_owned());
    for codes in [&[1, 2, 5, 11, 18][..], &[90, 80], &[127, 0], &[64, 81]] {
        assert_eq!(learned(codes), knob, "{codes:?}");
    }
    let mut keys = midi::Keys::default();
    let mut step = |code| keys.read(&[0xb0, 21, code])[1].1["by"].as_f64().unwrap() * 127.;
    let steps = [65, 63, 127, 2, 65].map(|code| step(code).round());
    assert_eq!(steps, [1., -1., -1., 2., -1.]);
}

#[test]
fn osc_messages_become_named_controls() {
    let read = |packet: &[u8]| {
        let mut told = Vec::new();
        let _ = osc::read(packet, 0, &mut |address, value| {
            told.push((address.to_owned(), value))
        });
        told
    };
    let named = |name: &str, value| (name.to_owned(), value);
    let half = b"/a\0\0,f\0\0\x3f\0\0\0";
    assert_eq!(read(half), [named("/a", json!(0.5))]);
    assert_eq!(
        read(b"/x/y\0\0\0\0,isT\0\0\0\0\0\0\0\x07one\0"),
        [named("/x/y", json!([7, "one", true]))]
    );
    let press = [named("/go", json!(true)), named("/go", json!(false))];
    assert_eq!(read(b"/go\0,\0\0\0"), press);
    let mut bundle = b"#bundle\0\0\0\0\0\0\0\0\x01".to_vec();
    for part in [&half[..], b"/go\0"] {
        bundle.extend(u32::try_from(part.len()).unwrap().to_be_bytes());
        bundle.extend(part);
    }
    assert_eq!(read(&bundle)[0], named("/a", json!(0.5)));
    assert_eq!(read(&bundle)[1..], press);
    assert_eq!(
        (read(b"/a\0\0,f\0\0\x3f"), read(b"hello")),
        (vec![], vec![])
    );
}
