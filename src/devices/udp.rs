use super::{Kind, LOOK, Shared};
use socket2::SockRef;
use std::{
    io::{Error, ErrorKind},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, ToSocketAddrs, UdpSocket},
    sync::Arc,
};

pub const OUT: &str = "udp:";

pub struct Line {
    sockets: Vec<UdpSocket>,
    networks: Vec<Ipv4Addr>,
}

impl Line {
    pub fn wide(&self) -> bool {
        !self.networks.is_empty()
    }

    pub fn fits(&self, ways: &[Ipv4Addr]) -> bool {
        !self.wide() || self.networks == ways
    }
}

#[cfg(unix)]
fn networks() -> Vec<(Ipv4Addr, Ipv4Addr)> {
    let mut found = vec![];
    let mut first = std::ptr::null_mut();
    unsafe {
        if libc::getifaddrs(&raw mut first) != 0 {
            return found;
        }
        let mut next = first;
        while let Some(network) = next.as_ref() {
            let up = network.ifa_flags & libc::IFF_UP as libc::c_uint != 0;
            if up
                && let Some(address) = network.ifa_addr.as_ref()
                && i32::from(address.sa_family) == libc::AF_INET
            {
                let address = network.ifa_addr.cast::<libc::sockaddr_in>();
                let address = address.read_unaligned().sin_addr.s_addr;
                let mask = network.ifa_netmask.cast::<libc::sockaddr_in>();
                let mask = if mask.is_null() {
                    u32::MAX
                } else {
                    mask.read_unaligned().sin_addr.s_addr
                };
                found.push((
                    Ipv4Addr::from(u32::from_be(address)),
                    Ipv4Addr::from(u32::from_be(mask)),
                ));
            }
            next = network.ifa_next;
        }
        libc::freeifaddrs(first);
    }
    found
}

#[cfg(windows)]
fn networks() -> Vec<(Ipv4Addr, Ipv4Addr)> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetIpAddrTable, MIB_IPADDR_DELETED, MIB_IPADDR_DISCONNECTED, MIB_IPADDRTABLE,
    };
    let mut size = 0;
    unsafe { GetIpAddrTable(std::ptr::null_mut(), &mut size, 0) };
    let mut data = vec![0u32; (size as usize).div_ceil(size_of::<u32>())];
    let table = data.as_mut_ptr().cast::<MIB_IPADDRTABLE>();
    if data.is_empty() || unsafe { GetIpAddrTable(table, &mut size, 0) } != 0 {
        return vec![];
    }
    let rows = unsafe {
        std::slice::from_raw_parts((*table).table.as_ptr(), (*table).dwNumEntries as usize)
    };
    rows.iter()
        .filter(|row| {
            row.dwAddr != 0
                && u32::from(row.wType) & (MIB_IPADDR_DELETED | MIB_IPADDR_DISCONNECTED) == 0
        })
        .map(|row| {
            (
                Ipv4Addr::from(row.dwAddr.to_ne_bytes()),
                Ipv4Addr::from(row.dwMask.to_ne_bytes()),
            )
        })
        .collect()
}

pub fn broadcasts() -> Vec<Ipv4Addr> {
    networks()
        .into_iter()
        .filter_map(|(address, mask)| {
            let mask = u32::from(mask);
            let broadcast = Ipv4Addr::from(u32::from(address) | !mask);
            (!address.is_loopback() && !broadcast.is_broadcast() && mask.count_ones() < 31)
                .then_some(broadcast)
        })
        .collect()
}

pub fn ways() -> Vec<Ipv4Addr> {
    let mut found: Vec<_> = networks().into_iter().map(|(address, _)| address).collect();
    if found.iter().any(|address| !address.is_loopback()) {
        found.retain(|address| !address.is_loopback());
    }
    found.sort_unstable();
    found.dedup();
    found
}

fn open(goal: SocketAddr, from: IpAddr) -> Result<UdpSocket, Error> {
    let socket = UdpSocket::bind((from, 0))?;
    socket.set_broadcast(true)?;
    socket.set_nonblocking(true)?;
    if let IpAddr::V4(from) = from
        && goal.ip().is_multicast()
    {
        SockRef::from(&socket).set_multicast_if_v4(&from)?;
    }
    socket.connect(goal)?;
    Ok(socket)
}

pub fn multicast(goal: SocketAddr, networks: Vec<Ipv4Addr>) -> Result<Line, Error> {
    let open = |from: &Ipv4Addr| open(goal, (*from).into()).ok();
    let sockets: Vec<_> = networks.iter().filter_map(open).collect();
    if sockets.is_empty() {
        return Err(ErrorKind::NetworkUnreachable.into());
    }
    Ok(Line { sockets, networks })
}

pub fn connect(goal: &str) -> Result<Line, Error> {
    let goal = goal.to_socket_addrs()?.min_by_key(SocketAddr::is_ipv6);
    let goal = goal.ok_or(ErrorKind::NotFound)?;
    if goal.is_ipv4() && goal.ip().is_multicast() {
        return multicast(goal, ways());
    }
    let from = if goal.is_ipv6() {
        Ipv6Addr::UNSPECIFIED.into()
    } else {
        Ipv4Addr::UNSPECIFIED.into()
    };
    Ok(Line {
        sockets: vec![open(goal, from)?],
        networks: vec![],
    })
}

fn pass(socket: &UdpSocket, packets: &[Vec<u8>]) -> bool {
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

pub fn send(line: &Line, packets: &[Vec<u8>]) -> bool {
    let passed = line.sockets.iter().filter(|socket| pass(socket, packets));
    passed.count() > 0
}

pub fn serve(shared: Arc<Shared>) {
    for need in shared.requests(Kind::UdpOut, LOOK) {
        let mut state = shared.state();
        let now = state.sockets.values().any(Line::wide).then(ways);
        let same = |_: &str, line: &Line| now.as_ref().is_none_or(|now| line.fits(now));
        let missing = need.missing(&mut state.sockets, same, |_, _| {});
        drop(state);
        for goal in missing {
            let line = connect(&goal).map_err(|_| {
                let host = goal.rsplit_once(':').map_or(&*goal, |(host, _)| host);
                format!("{host} can't be reached.")
            });
            if let Some(line) = shared.opened(Kind::UdpOut, &goal, line) {
                let mut state = shared.state();
                let address = format!("{OUT}{goal}");
                state.sockets.insert(goal, line);
                state.flush(address);
            }
        }
    }
}
