use super::{Kind, LOOK, Shared};
use std::{
    io::{Error, ErrorKind},
    net::{Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket},
    sync::Arc,
};

pub const OUT: &str = "udp:";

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
    for need in shared.requests(Kind::UdpOut, LOOK) {
        let missing = need.missing(&mut shared.state().sockets, |_, _| true, |_, _| {});
        for goal in missing {
            let socket = connect(&goal).map_err(|_| {
                let host = goal.rsplit_once(':').map_or(&*goal, |(host, _)| host);
                format!("{host} can't be reached.")
            });
            if let Some(socket) = shared.opened(Kind::UdpOut, &goal, socket) {
                let mut state = shared.state();
                let address = format!("{OUT}{goal}");
                state.sockets.insert(goal, socket);
                state.flush(address);
            }
        }
    }
}
