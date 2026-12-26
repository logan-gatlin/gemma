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
    devices.touch("Knob 1 on Box", json!(0.7));
    devices.play(false);
    devices.touch("Key A", json!(0));
    assert!(devices.news().is_empty());
    devices.play(true);
    assert_eq!(values(&devices), [json!(0), json!(0.7)]);
    devices.watch(watched(&["Knob 1 on Box"], &["Knob 1 on Box"]));
    assert_eq!(
        values(&devices),
        [json!(0.7)],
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
    shared.release(Some((Kind::Midi, "Box")));
    shared.trouble(Kind::Midi, "Box", absent("Box"));
    let news = devices.news();
    assert_eq!(news[0], News("Note C4 on Box".into(), json!(0), None));
    let trouble = Some("Box is not connected.".to_owned());
    assert!(news[1..].contains(&News("Knob 1 on Box".into(), json!(0.25), trouble)));
    shared.trouble(Kind::Midi, "Box", None);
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
    let learned = |codes: &[u8], rest: u64| {
        let (devices, mut keys) = (Devices::new(false), midi::Keys::default());
        let (send, heard) = mpsc::channel();
        devices.learn(Wish::default(), move |control| send.send(control).unwrap());
        for (n, code) in codes.iter().enumerate() {
            crate::patience::pause(if n == 0 { 0 } else { rest });
            for (part, value) in keys.read(&[0xb0, 21, *code]) {
                devices.0.shared.touch("Box", &part, value);
            }
        }
        heard.try_recv().ok()
    };
    let endless = Some("Endless knob 21 on Box".to_owned());
    for codes in [&[1, 1][..], &[127, 127], &[65, 65], &[1, 3, 127, 2, 2]] {
        assert_eq!(learned(codes, 0), endless, "{codes:?}");
    }
    let knob = Some("Knob 21 on Box".to_owned());
    for codes in [&[1, 2, 5, 11, 18][..], &[90, 80], &[127, 0], &[64, 81]] {
        assert_eq!(learned(codes, 0), knob, "{codes:?}");
    }
    assert_eq!(learned(&[127, 127], 110), None);
    assert_eq!(learned(&[127, 127, 127], 110), knob);
    assert_eq!(learned(&[65, 65], 110), endless);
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

#[test]
fn what_a_project_plays_becomes_midi_and_nothing_hangs() {
    let mut sent = midi::Sent::default();
    let mut show =
        |wanted: &[(&str, Value)]| sent.next(wanted.iter().map(|(part, value)| (*part, value)));
    let chord = json!([[60, 1], [64.2, 0.5], [130, 1], [50, 0]]);
    let first = show(&[("Notes", chord), ("Knob 21 (channel 2)", json!(1))]);
    assert_eq!(first, [[0x90, 60, 127], [0x90, 64, 64], [0xb1, 21, 127]]);
    let parts = first.iter().map(|message| midi::part_of(message));
    assert!(parts.eq(["Notes", "Notes", "Knob 21 (channel 2)"]));
    let next = show(&[("Notes", json!([[64, 1], [67, 0.001]]))]);
    assert_eq!(next, [[0x80, 60, 0], [0x90, 67, 1]]);
    assert!(show(&[("Notes", json!([[64, 1], [67, 0.001]]))]).is_empty());
    assert_eq!(show(&[]), [[0x80, 64, 0], [0x80, 67, 0]]);
    let bend = |value| show(&[("Pitch bend", json!(value))]);
    assert_eq!(
        [0., 1., -1.].map(bend),
        [[[0xe0, 0, 64]], [[0xe0, 127, 127]], [[0xe0, 0, 0]]]
    );
    assert_eq!(show(&[("Key pressure", json!(1))]), [[0xd0, 127]]);
    let last = [[0x80, 60], [0xe0, 0], [0xd0, 127]].map(|message| midi::part_of(&message));
    assert_eq!(last, ["Notes", "Pitch bend", "Key pressure"]);
}

#[test]
fn whole_messages_come_and_go_and_no_note_hangs() {
    let devices = Devices::new(false);
    let shared = &devices.0.shared;
    let (send, sent) = mpsc::channel();
    let out = midi::Out::new(Box::new(move |message| send.send(message.to_vec()).is_ok()));
    let say = |messages: &[[u8; 3]]| {
        let messages = messages.iter().map(|message| message.to_vec());
        devices.say(vec![("midi:Box".into(), messages.collect(), true)]);
    };
    let lines = ["midi:Box", "to midi:Box"];
    say(&[[0x90, 1, 1]]);
    devices.watch(watched(&lines, &lines));
    devices.play(true);
    shared.state().came("midi:Box", &[0xf0, 1]);
    shared.state().set("midi:Box", Some(json!(true)));
    assert_eq!(values(&devices), [json!([0xf0, 1]), json!(true)]);
    say(&[[0x90, 60, 9], [0x90, 61, 9]]);
    shared.state().join("Box", out);
    say(&[[0x91, 60, 9], [0x80, 60, 0], [0xb2, 64, 127]]);
    assert_eq!(sent.try_iter().count(), 5);
    devices.play(false);
    say(&[[0x90, 1, 1]]);
    let rest = [[0x80, 61, 0], [0x81, 60, 0], [0xb2, 64, 0]];
    assert!(sent.try_iter().eq(rest));
}

#[test]
fn an_address_gives_the_keys_that_are_held_and_the_pointer() {
    let devices = Devices::new(false);
    devices.play(true);
    devices.watch(watched(&["key:", "pointer:"], &["key:", "pointer:"]));
    for (key, down) in [("KeyA", true), ("KeyB", true), ("KeyA", false)] {
        devices.press(key, down);
    }
    devices.let_go();
    let held: [&[&str]; 5] = [&[], &["KeyA"], &["KeyA", "KeyB"], &["KeyB"], &[]];
    assert_eq!(values(&devices), held.map(|held| json!(held)));
    devices.wheel(1.);
    devices.point([1.5, -2.], true, [30., 20.]);
    devices.wheel(1.);
    let at =
        |wheel: Value| json!({"x":1.5,"y":-2.,"down":true,"wheel":wheel,"width":30.,"height":20.});
    assert_eq!(values(&devices), [at(json!(0)), at(json!(1.))]);
}

#[test]
fn packets_come_in_and_go_out() {
    let far = UdpSocket::bind("127.0.0.1:0").unwrap();
    far.set_read_timeout(Some(crate::patience::LONG)).unwrap();
    let free = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let near = format!("udp:{port}");
    let goal = format!("udp:{}", far.local_addr().unwrap());
    let lost = "to udp:nowhere.invalid:9".to_owned();
    let devices = Devices::new(true);
    let mut told = vec![];
    let mut hears = |line: &str, value: Value, trouble: Option<&str>| {
        let news = News(line.into(), value, trouble.map(str::to_owned));
        crate::patience::until(|| {
            told.extend(devices.news());
            told.contains(&news)
        });
    };
    devices.play(true);
    let lines = [&*near, &towards(&goal), &lost];
    devices.watch(watched(&lines, &lines));
    devices.say(vec![(goal, vec![b"one".to_vec(), vec![]], true)]);
    let mut said = [0; 9];
    assert_eq!(far.recv(&mut said).unwrap(), 3);
    assert_eq!(
        (said[..3].to_vec(), far.recv(&mut said).unwrap()),
        (b"one".to_vec(), 0)
    );
    hears(&near, json!(true), None);
    far.send_to(b"two", format!("127.0.0.1:{port}")).unwrap();
    hears(&near, json!(b"two"), None);
    let trouble = "nowhere.invalid can't be reached.";
    hears(&lost, Value::Null, Some(trouble));
}

#[cfg(unix)]
#[test]
fn a_serial_line_carries_bytes_both_ways() {
    use serialport::{SerialPort, TTYPort};
    use std::io::{Read, Write};
    let (mut far, near) = TTYPort::pair().unwrap();
    far.set_timeout(crate::patience::LONG).unwrap();
    let address = format!("serial:{}?9600", near.name().unwrap());
    drop(near);
    let devices = Devices::new(true);
    let hears = |news: &dyn Fn(&News) -> bool| {
        crate::patience::until(|| devices.news().iter().any(news));
    };
    devices.play(true);
    let lines = [&*address, &towards(&address)];
    devices.watch(watched(&lines, &lines));
    hears(&|news| *news == News(address.clone(), json!(true), None));
    far.write_all(b"!").unwrap();
    hears(&|news| *news == News(address.clone(), json!(b"!"), None));
    devices.say(vec![(
        address.clone(),
        vec![b"a".to_vec(), b"b".to_vec()],
        true,
    )]);
    let mut said = [0; 2];
    far.read_exact(&mut said).unwrap();
    assert_eq!(said, *b"ab");
    drop(far);
    hears(&|News(line, _, trouble)| *line == lines[1] && trouble.is_some());
}

#[test]
fn a_project_hears_when_what_it_plays_on_is_missing() {
    let devices = Devices::new(false);
    devices.play(true);
    let driven = |value| vec![Driven::from([("Notes to Box".to_owned(), json!(value))])];
    devices.drive(driven([0; 0]), 1, true);
    assert!(devices.news().is_empty());
    let shared = &devices.0.shared;
    shared.trouble(Kind::MidiOut, "Box", absent("Box"));
    let gone = |words| News("Notes to Box".into(), Value::Null, words);
    assert_eq!(devices.news(), [gone(absent("Box"))]);
    devices.drive(driven([1; 0]), 1, true);
    assert!(devices.news().is_empty());
    shared.trouble(Kind::MidiOut, "Box", None);
    assert_eq!(devices.news(), [gone(None)]);
}

#[test]
fn a_key_let_go_during_a_pause_is_not_played_again() {
    let devices = Devices::new(false);
    let sounds = || devices.0.shared.state().goals().count();
    let key = "Note C4 on Keys";
    devices.watch(watched(&[key], &[key]));
    devices.play(true);
    devices.touch(key, json!(1));
    devices.news();
    let driven = |held| vec![Driven::from([("Notes to Box".into(), held)])];
    devices.drive(driven(json!([[60, 1]])), 1, true);
    assert_eq!(sounds(), 1);
    devices.play(false);
    devices.touch(key, json!(0));
    devices.play(true);
    devices.drive(vec![], 0, true);
    assert_eq!(sounds(), 0);
    assert_eq!(values(&devices), [json!(0)]);
    devices.drive(vec![], 1, false);
    assert_eq!(sounds(), 0);
    devices.drive(driven(json!([])), 1, true);
    assert_eq!(sounds(), 1);
}

#[test]
fn a_line_is_a_number_a_list_or_a_text() {
    let read = |line: &str| serial::read(line.as_bytes()).unwrap_or_default();
    assert_eq!(read("12.5\r"), json!(12.5));
    assert_eq!(read("1, 2;3\t4"), json!([1., 2., 3., 4.]));
    assert_eq!(read("door 3 open"), json!("door 3 open"));
    assert_eq!(read(" \r"), Value::Null);
}
