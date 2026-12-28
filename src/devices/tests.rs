use super::*;
use std::{net::UdpSocket, sync::mpsc};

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
fn a_new_reader_hears_held_keys_and_the_last_device_error() {
    let devices = Devices::new(false);
    let lines = ["key:", "midi:Box"];
    devices.watch(watched(&lines, &lines));
    devices.press("KeyA", true);
    assert!(devices.news().is_empty());
    devices.play(true);
    assert_eq!(values(&devices), [json!(["KeyA"])]);
    let shared = &devices.0.shared;
    shared.trouble(Kind::Midi, "Box", absent("Box"));
    let trouble = News("midi:Box".into(), Value::Null, absent("Box"));
    assert_eq!(devices.news(), std::slice::from_ref(&trouble));
    devices.watch(watched(&lines, &[]));
    assert!(devices.news().is_empty());
    devices.watch(watched(&lines, &lines));
    assert_eq!(
        devices.news(),
        [News("key:".into(), json!(["KeyA"]), None), trouble]
    );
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
fn an_address_gives_the_keys_that_are_held_and_mouse_buttons() {
    let devices = Devices::new(false);
    devices.play(true);
    devices.watch(watched(&["key:", "mouse:"], &["key:", "mouse:"]));
    for (key, down) in [("KeyA", true), ("KeyB", true), ("KeyA", false)] {
        devices.press(key, down);
    }
    devices.let_go();
    let held: [&[&str]; 5] = [&[], &["KeyA"], &["KeyA", "KeyB"], &["KeyB"], &[]];
    assert_eq!(values(&devices), held.map(|held| json!(held)));
    devices.wheel(1.);
    devices.point([1.5, -2.], 5, [30., 20.]);
    devices.wheel(1.);
    let at = |wheel: Value| json!({"x":1.5,"y":-2.,"buttons":["Left","Middle"],"wheel":wheel,"width":30.,"height":20.});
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

fn uuid(id: u128) -> String {
    let digits = format!("{id:032x}");
    [
        &digits[..8],
        &digits[8..12],
        &digits[12..16],
        &digits[16..20],
        &digits[20..],
    ]
    .join("-")
}

#[test]
fn lights_count_repeat_and_say_when_they_end() {
    let far = UdpSocket::bind("127.0.0.1:0").unwrap();
    far.set_read_timeout(Some(crate::patience::LONG)).unwrap();
    let place = json!({
        "protocol":"sACN","host":"127.0.0.1","port":far.local_addr().unwrap().port(),"universe":7
    });
    let ids = [0x1111_u128, 0x2222].map(uuid);
    let names = ids.map(|id| format!("lights:{id}"));
    let lines = [&*towards(&names[0]), &*towards(&names[1])];
    let devices = Devices::new(true);
    devices.watch(watched(&lines, &lines));
    let look = |name: &str, levels: &[&[u8]]| {
        let place = place.to_string();
        let messages = [place.as_bytes()].into_iter().chain(levels.iter().copied());
        let messages = messages.map(<[u8]>::to_vec).collect();
        (name.to_owned(), messages, false)
    };
    let hear = |count: usize| {
        let mut heard = std::collections::BTreeMap::<_, Vec<_>>::new();
        for _ in 0..count {
            let mut bytes = [0; 638];
            let size = far.recv(&mut bytes).unwrap();
            let id = u128::from_be_bytes(*bytes[22..].first_chunk().unwrap());
            let universe = u16::from_be_bytes([bytes[113], bytes[114]]);
            let told = (bytes[111], bytes[112], bytes[126..size].to_vec());
            heard.entry((id, universe)).or_default().push(told);
        }
        heard
    };
    let runs = |from: u8, options: u8, levels: &[u8]| -> Vec<_> {
        (from..from + 3)
            .map(|number| (number, options, levels.to_vec()))
            .collect()
    };
    devices.say(vec![
        look(&names[0], &[&[1], &[2]]),
        look(&names[1], &[&[3]]),
    ]);
    let heard = hear(9);
    assert_eq!(heard[&(0x1111, 7)], runs(0, 0, &[1]));
    assert_eq!(heard[&(0x1111, 8)], runs(0, 0, &[2]));
    assert_eq!(heard[&(0x2222, 7)], runs(0, 0, &[3]));
    devices.say(vec![look(&names[0], &[&[1]])]);
    assert_eq!(hear(3)[&(0x1111, 8)], runs(3, 0x40, &[2]));
    let again = hear(2);
    assert_eq!(again[&(0x1111, 7)], [(3, 0, vec![1])]);
    devices.watch(watched(&lines[..1], &[]));
    assert_eq!(hear(3)[&(0x2222, 7)], runs(4, 0x40, &[3]));
    drop(devices);
    assert_eq!(hear(3)[&(0x1111, 7)], runs(4, 0x40, &[1]));
}

#[test]
fn one_project_at_a_time_lights_a_universe() {
    let far = UdpSocket::bind("127.0.0.1:0").unwrap();
    far.set_read_timeout(Some(crate::patience::LONG)).unwrap();
    let port = far.local_addr().unwrap().port();
    let name = format!("lights:{}", uuid(0x3333));
    let line = towards(&name);
    let project = || {
        let devices = Devices::new(true);
        devices.watch(watched(&[&line], &[&line]));
        devices.play(true);
        devices
    };
    let light = |devices: &Devices, levels: [u8; 2]| {
        let place = json!({"protocol":"sACN","host":"127.0.0.1","port":port,"universe":1});
        let universes = levels.map(|level| vec![level]);
        let messages = [place.to_string().into_bytes()];
        let messages = messages.into_iter().chain(universes).collect();
        devices.say(vec![(name.clone(), messages, false)]);
    };
    let hears = |universe: u8, options: u8, level: u8| {
        let mut bytes = [0; 638];
        crate::patience::until(|| {
            far.recv(&mut bytes).unwrap();
            (bytes[114], bytes[112], bytes[126]) == (universe, options, level)
        });
    };
    let (first, second) = (project(), project());
    light(&first, [10, 11]);
    hears(2, 0, 11);
    first.play(false);
    second.watch(watched(&[&line], &[]));
    light(&second, [20, 21]);
    hears(2, 0x40, 11);
    hears(1, 0, 20);
    light(&first, [30, 31]);
    second.watch(Watched::default());
    hears(2, 0x40, 21);
    first.play(true);
    first.visit(2);
    hears(1, 0, 30);
}

#[cfg(unix)]
#[test]
fn a_serial_line_carries_bytes_both_ways() {
    use serialport::{SerialPort, TTYPort};
    use std::io::{Read, Write};
    let (mut far, near) = TTYPort::pair().unwrap();
    far.set_timeout(crate::patience::LONG).unwrap();
    let speed = if cfg!(target_os = "macos") { 0 } else { 9600 };
    let address = format!("serial:{}?{speed}", near.name().unwrap());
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
