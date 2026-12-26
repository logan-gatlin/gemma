use super::{Kind, Shared};
use std::{
    io::{Error, ErrorKind},
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket},
    sync::Arc,
    time::Duration,
};

pub const OUT: &str = "udp:";
const LOOK: Duration = Duration::from_secs(1);

fn connect(goal: &str) -> Result<UdpSocket, Error> {
    let goal = goal.to_socket_addrs()?.min_by_key(SocketAddr::is_ipv6);
    let goal = goal.ok_or(ErrorKind::NotFound)?;
    let socket = if goal.is_ipv6() {
        UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0))?
    } else {
        UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?
    };
    socket.set_broadcast(true)?;
    socket.set_nonblocking(true)?;
    socket.connect(goal)?;
    Ok(socket)
}

pub fn send(socket: &UdpSocket, packets: &[Vec<u8>]) -> bool {
    let refused = |error: &Error| error.kind() == ErrorKind::ConnectionRefused;
    packets.iter().all(|packet| {
        let sent = socket.send(packet);
        let sent = if sent.as_ref().is_err_and(refused) {
            socket.send(packet)
        } else {
            sent
        };
        sent.map_or_else(
            |error| refused(&error) || error.kind() == ErrorKind::WouldBlock,
            |_| true,
        )
    })
}

pub fn serve(shared: Arc<Shared>) {
    let mut busy = false;
    while let Some(need) = shared.needed(Kind::UdpOut, busy, LOOK) {
        busy = !need.nothing();
        let missing: Vec<_> = {
            let mut state = shared.state();
            state.sockets.retain(|goal, _| need.is(goal));
            let missing = need.devices.iter();
            missing
                .filter(|goal| !state.sockets.contains_key(*goal))
                .collect()
        };
        for goal in missing {
            let socket = connect(goal).ok();
            let host = goal.rsplit_once(':').map_or(&**goal, |(host, _)| host);
            let trouble = socket
                .is_none()
                .then(|| format!("{host} can't be reached."));
            shared.trouble(Kind::UdpOut, goal, trouble);
            if let Some(socket) = socket {
                let mut state = shared.state();
                state.sockets.insert(goal.clone(), socket);
                state.flush(format!("{OUT}{goal}"));
            }
        }
    }
}
