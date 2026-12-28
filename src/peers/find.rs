use super::{key::Key, wire::plain};
use gemma::devices::ways;
use serde::{Deserialize, Serialize};
use smol::net::UdpSocket;
use socket2::{Domain, Protocol, SockRef, Socket, Type};
use std::{
    io,
    net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4},
    time::{Duration, Instant},
};

pub const PORT: u16 = 47_150;
const GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 71, 77);
const ASKS: [u64; 3] = [0, 150, 400];
const ANSWERS: Duration = Duration::from_millis(1200);
const LONGEST: usize = 512;

#[derive(Deserialize, Serialize)]
struct Question {
    gemma: Key,
}

#[derive(Deserialize, Serialize)]
struct Answer {
    lends: Key,
    name: String,
    port: u16,
}

#[derive(Clone, Debug)]
pub struct Found {
    pub key: Key,
    pub name: String,
    pub place: SocketAddr,
}

fn meets() -> SocketAddrV4 {
    SocketAddrV4::new(GROUP, PORT + 1)
}

pub async fn ask(own: Key, mut found: impl FnMut(Found) -> bool) {
    let question = &serde_json::to_vec(&Question { gemma: own }).unwrap_or_default();
    let (tell, heard) = smol::channel::bounded(64);
    let asks = ways().into_iter().filter_map(|way| {
        let socket = std::net::UdpSocket::bind((way, 0)).ok()?;
        SockRef::from(&socket).set_multicast_if_v4(&way).ok()?;
        socket.set_multicast_loop_v4(true).ok()?;
        socket.set_nonblocking(true).ok()?;
        let socket = UdpSocket::from(smol::Async::new(socket).ok()?);
        let tell = tell.clone();
        Some(async move {
            let asks = async {
                for wait in ASKS {
                    smol::Timer::after(Duration::from_millis(wait)).await;
                    let _ = socket.send_to(question, SocketAddr::from(meets())).await;
                }
                smol::Timer::after(ANSWERS).await;
            };
            let hears = async {
                let mut text = [0; LONGEST + 1];
                loop {
                    let Ok((length, from)) = socket.recv_from(&mut text).await else {
                        return;
                    };
                    if length > LONGEST {
                        continue;
                    }
                    let answer = serde_json::from_slice::<Answer>(&text[..length]);
                    if let Ok(Answer { lends, name, port }) = answer {
                        let place = SocketAddr::new(from.ip(), port);
                        let found = Found {
                            key: lends,
                            name: plain(&name),
                            place,
                        };
                        let _ = tell.try_send(found);
                    }
                }
            };
            smol::future::or(asks, hears).await;
        })
    });
    let asks = futures::future::join_all(asks);
    let hears = async {
        while let Ok(one) = heard.recv().await {
            if !found(one) {
                return;
            }
        }
    };
    smol::future::or(async { drop(asks.await) }, hears).await;
}

fn ear(on: Ipv4Addr) -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    let hears = match cfg!(windows) {
        true => Ipv4Addr::UNSPECIFIED,
        false => GROUP,
    };
    socket.bind(&SocketAddrV4::new(hears, PORT + 1).into())?;
    let ways = match on {
        way if !way.is_unspecified() => vec![way],
        _ => ways(),
    };
    let joined = ways
        .iter()
        .filter(|way| socket.join_multicast_v4(&GROUP, way).is_ok());
    if joined.count() == 0 {
        return Err(io::ErrorKind::NetworkUnreachable.into());
    }
    socket.set_nonblocking(true)?;
    Ok(UdpSocket::from(smol::Async::new(socket.into())?))
}

pub async fn answer(on: SocketAddr, own: Key, name: String, admits: impl Fn(Key) -> bool) {
    let IpAddr::V4(from) = on.ip() else { return };
    let Ok(ear) = ear(from) else { return };
    let Ok(mouth) = UdpSocket::bind((from, 0)).await else {
        return;
    };
    let answer = Answer {
        lends: own,
        name,
        port: on.port(),
    };
    let answer = serde_json::to_vec(&answer).unwrap_or_default();
    let (mut text, mut last) = ([0; LONGEST + 1], None::<Instant>);
    loop {
        let Ok((length, from)) = ear.recv_from(&mut text).await else {
            smol::Timer::after(Duration::from_secs(1)).await;
            continue;
        };
        if length > LONGEST {
            continue;
        }
        let asked = serde_json::from_slice::<Question>(&text[..length]);
        let often = last.is_some_and(|last| last.elapsed() < Duration::from_millis(5));
        if asked.is_ok_and(|asked| admits(asked.gemma)) && !often {
            last = Some(Instant::now());
            let _ = mouth.send_to(&answer, from).await;
        }
    }
}
