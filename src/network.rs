use std::net::{IpAddr, Ipv4Addr, UdpSocket};

const INNER: [&str; 5] = ["docker", "veth", "virbr", "br-", "vmnet"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Network {
    pub name: String,
    pub address: Ipv4Addr,
    pub mask: u32,
    wide: bool,
}

#[cfg(unix)]
pub fn all() -> Vec<Network> {
    let mut found = vec![];
    let mut first = std::ptr::null_mut();
    let wide = (libc::IFF_BROADCAST | libc::IFF_RUNNING) as libc::c_uint;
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
                let name = std::ffi::CStr::from_ptr(network.ifa_name);
                found.push(Network {
                    name: name.to_string_lossy().into_owned(),
                    mask: u32::from_be(mask),
                    address: u32::from_be(address).into(),
                    wide: network.ifa_flags & wide == wide,
                });
            }
            next = network.ifa_next;
        }
        libc::freeifaddrs(first);
    }
    found
}

#[cfg(windows)]
fn alias(index: u32) -> Option<String> {
    use windows_sys::Win32::NetworkManagement::{
        IpHelper::{ConvertInterfaceIndexToLuid, ConvertInterfaceLuidToAlias},
        Ndis::{IF_MAX_STRING_SIZE, NET_LUID_LH},
    };
    let mut id = NET_LUID_LH::default();
    let mut name = [0; IF_MAX_STRING_SIZE as usize + 1];
    if unsafe { ConvertInterfaceIndexToLuid(index, &mut id) } != 0
        || unsafe { ConvertInterfaceLuidToAlias(&id, name.as_mut_ptr(), name.len()) } != 0
    {
        return None;
    }
    let end = name.iter().position(|&c| c == 0)?;
    String::from_utf16(&name[..end]).ok()
}

#[cfg(windows)]
pub fn all() -> Vec<Network> {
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
            let address = Ipv4Addr::from(row.dwAddr.to_ne_bytes());
            Network {
                name: alias(row.dwIndex).unwrap_or_else(|| address.to_string()),
                address,
                mask: u32::from_be(row.dwMask),
                wide: !address.is_loopback(),
            }
        })
        .collect()
}

fn main() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(address) => Some(address),
        IpAddr::V6(_) => None,
    }
}

pub fn near() -> Vec<Network> {
    let mut found = all();
    found.retain(|network| {
        network.wide && !INNER.iter().any(|inner| network.name.starts_with(inner))
    });
    let main = main();
    found.sort_by_key(|network| {
        (
            Some(network.address) != main,
            network.address.is_link_local(),
        )
    });
    found.dedup_by(|a, b| a.address == b.address);
    found
}

#[cfg(target_os = "linux")]
pub fn shut(network: &Network, protocol: &str, port: u16) -> bool {
    let read = |file| std::fs::read_to_string(file).ok();
    let set = |text: &str, line: &str| text.lines().any(|found| found.trim() == line);
    let on = read("/etc/ufw/ufw.conf").is_some_and(|text| set(&text, "ENABLED=yes"));
    on && read("/etc/ufw/user.rules").is_some_and(|rules| {
        ruled(&rules, network, protocol, port).unwrap_or_else(|| {
            read("/etc/default/ufw")
                .is_some_and(|text| !set(&text, "DEFAULT_INPUT_POLICY=\"ACCEPT\""))
        })
    })
}

#[cfg(not(target_os = "linux"))]
pub const fn shut(_: &Network, _: &str, _: u16) -> bool {
    false
}

#[cfg(any(target_os = "linux", test))]
fn ruled(rules: &str, network: &Network, protocol: &str, port: u16) -> Option<bool> {
    let ports = |given: &str| {
        given.split(',').any(|part| {
            let (from, to) = part.split_once(':').unwrap_or((part, part));
            let within = |from, to| (from..=to).contains(&port);
            part == "any"
                || matches!((from.parse(), to.parse()), (Ok(from), Ok(to)) if within(from, to))
        })
    };
    let reaches = |given: &str| {
        let (base, bits) = given.split_once('/').unwrap_or((given, "32"));
        let (Ok(base), Ok(bits)) = (base.parse::<Ipv4Addr>(), bits.parse::<u32>()) else {
            return false;
        };
        let apart = u32::from(base) ^ u32::from(network.address);
        apart.checked_shr(32 - bits.min(32)).unwrap_or(0) == 0
    };
    rules.lines().find_map(|line| {
        let words: Vec<_> = line.strip_prefix("### tuple ### ")?.split(' ').collect();
        let [action, proto, to, here, from, there, ..] = words[..] else {
            return None;
        };
        let way = words[6..]
            .iter()
            .rev()
            .find_map(|word| word.strip_prefix("in"))?;
        let this = way.is_empty() || way.strip_prefix('_') == Some(&network.name);
        let fits = [protocol, "any"].contains(&proto) && ports(to) && from == "any";
        let action = action.split('_').next()?;
        (this && fits && !action.starts_with("route:") && reaches(here) && reaches(there))
            .then(|| !["allow", "limit"].contains(&action))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_rule_that_fits_decides() {
        let network = Network {
            name: "wlan0".into(),
            address: Ipv4Addr::new(192, 168, 1, 20),
            mask: u32::MAX,
            wide: true,
        };
        let any = "0.0.0.0/0";
        let ruled = |lines: &[String]| {
            let rules: Vec<_> = lines.iter().map(|l| format!("### tuple ### {l}")).collect();
            ruled(&rules.join("\n"), &network, "tcp", 4366)
        };
        let to = |action: &str, port: &str| format!("{action} {port} {any} any {any} in");
        assert_eq!(ruled(&[]), None);
        assert_eq!(ruled(&[to("allow udp", "4366")]), None);
        assert_eq!(ruled(&[to("allow tcp", "22")]), None);
        assert_eq!(ruled(&[to("allow any", "4000:5000")]), Some(false));
        assert_eq!(ruled(&[to("limit_log tcp", "80,4366")]), Some(false));
        assert_eq!(
            ruled(&[to("deny tcp", "4366"), to("allow any", "any")]),
            Some(true)
        );
        let home = format!("allow tcp any {any} any 192.168.1.0/24 in_wlan0");
        assert_eq!(ruled(&[home.replace("wlan0", "eth0")]), None);
        assert_eq!(ruled(&[home.replace("168.1", "168.2")]), None);
        assert_eq!(ruled(&[home]), Some(false));
        assert_eq!(
            ruled(&[format!("allow any any {any} any {any} My%20App - in")]),
            Some(false)
        );
    }
}
