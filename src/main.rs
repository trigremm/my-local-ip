//! my-local-ip: show the computer name and its local IPv4 settings in one window:
//! address, subnet mask, gateway and whether the address comes from DHCP.
//! On Windows it opens a message box (Ctrl+C in the box copies the text).
//! On other systems it prints the same text to stdout.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

/// One IPv4 address of one network adapter.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Iface {
    ip: Ipv4Addr,
    prefix: Option<u8>,
    gateway: Option<Ipv4Addr>,
    /// `Some(true)` = DHCP, `Some(false)` = static, `None` = unknown.
    dhcp: Option<bool>,
    name: String,
}

/// Address the system would use for outgoing traffic. No packet is sent:
/// `connect` on a UDP socket only selects a route.
fn primary_ipv4() -> Option<Ipv4Addr> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("8.8.8.8:53").ok()?;
    match sock.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

fn hostname() -> String {
    std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| std::fs::read_to_string("/etc/hostname").ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "?".into())
}

fn usable(ip: &Ipv4Addr) -> bool {
    !ip.is_loopback() && !ip.is_link_local() && !ip.is_unspecified()
}

fn mask(prefix: u8) -> Ipv4Addr {
    let p = prefix.min(32) as u32;
    Ipv4Addr::from(if p == 0 { 0 } else { u32::MAX << (32 - p) })
}

/// All adapters that are up, with their IPv4 settings (Windows: IP Helper API).
#[cfg(windows)]
fn ifaces() -> Vec<Iface> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, GAA_FLAG_SKIP_ANYCAST,
        GAA_FLAG_SKIP_DNS_SERVER, GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
        IP_ADAPTER_DHCP_ENABLED,
    };
    use windows_sys::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR, SOCKADDR_IN};

    const ERROR_BUFFER_OVERFLOW: u32 = 111;

    unsafe fn v4(sa: *const SOCKADDR) -> Option<Ipv4Addr> {
        if sa.is_null() || (*sa).sa_family != AF_INET {
            return None;
        }
        let sin = sa as *const SOCKADDR_IN;
        Some(Ipv4Addr::from((*sin).sin_addr.S_un.S_addr.to_ne_bytes()))
    }

    unsafe fn wide(p: *const u16) -> String {
        if p.is_null() {
            return String::new();
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1;
        }
        String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
    }

    let flags = GAA_FLAG_INCLUDE_GATEWAYS
        | GAA_FLAG_SKIP_ANYCAST
        | GAA_FLAG_SKIP_MULTICAST
        | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size: u32 = 16 * 1024;
    let mut buf: Vec<u64>;
    loop {
        // u64 elements keep the buffer aligned for the structs inside it.
        buf = vec![0u64; size as usize / 8 + 1];
        let rc = unsafe {
            GetAdaptersAddresses(
                AF_INET as u32,
                flags,
                std::ptr::null(),
                buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH,
                &mut size,
            )
        };
        match rc {
            0 => break,
            ERROR_BUFFER_OVERFLOW => continue,
            _ => return Vec::new(),
        }
    }

    let mut out = Vec::new();
    let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    unsafe {
        while !p.is_null() {
            let a = &*p;
            if a.OperStatus == IfOperStatusUp {
                let name = wide(a.FriendlyName);
                let dhcp = Some(a.Anonymous2.Flags & IP_ADAPTER_DHCP_ENABLED != 0);
                let mut gateway = None;
                let mut g = a.FirstGatewayAddress;
                while !g.is_null() && gateway.is_none() {
                    gateway = v4((*g).Address.lpSockaddr);
                    g = (*g).Next;
                }
                let mut u = a.FirstUnicastAddress;
                while !u.is_null() {
                    if let Some(ip) = v4((*u).Address.lpSockaddr) {
                        if usable(&ip) {
                            out.push(Iface {
                                ip,
                                prefix: Some((*u).OnLinkPrefixLength),
                                gateway,
                                dhcp,
                                name: name.clone(),
                            });
                        }
                    }
                    u = (*u).Next;
                }
            }
            p = a.Next;
        }
    }
    out
}

/// Other systems: addresses and masks from `if-addrs`, the default gateway from
/// /proc/net/route (Linux). DHCP state is unknown there.
#[cfg(not(windows))]
fn ifaces() -> Vec<Iface> {
    let routes = std::fs::read_to_string("/proc/net/route").unwrap_or_default();
    let gw_of = |dev: &str| {
        routes.lines().skip(1).find_map(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            if f.len() > 2 && f[0] == dev && f[1] == "00000000" {
                u32::from_str_radix(f[2], 16)
                    .ok()
                    .map(|g| Ipv4Addr::from(g.to_le_bytes()))
            } else {
                None
            }
        })
    };
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(a) if usable(&a.ip) => Some(Iface {
                ip: a.ip,
                prefix: Some(u32::from(a.netmask).count_ones() as u8),
                gateway: gw_of(&i.name),
                dhcp: None,
                name: i.name,
            }),
            _ => None,
        })
        .collect()
}

fn dhcp_text(d: Option<bool>) -> &'static str {
    match d {
        Some(true) => "DHCP (автоматически / automatic)",
        Some(false) => "вручную / static",
        None => "?",
    }
}

fn report() -> String {
    let mut all = ifaces();
    all.sort();
    all.dedup();
    let primary = primary_ipv4();
    let main_idx = primary
        .and_then(|ip| all.iter().position(|i| i.ip == ip))
        .or(if all.is_empty() { None } else { Some(0) });

    let mut s = format!("Компьютер / Computer:  {}\n", hostname());
    match main_idx.map(|i| all.remove(i)) {
        Some(m) => {
            s += &format!("IP-адрес / IP address:  {}\n", m.ip);
            if let Some(p) = m.prefix {
                s += &format!("Маска / Subnet mask:  {} (/{p})\n", mask(p));
            }
            s += &format!(
                "Шлюз / Gateway:  {}\n",
                m.gateway.map_or("нет / none".to_string(), |g| g.to_string())
            );
            s += &format!("Адрес / Address:  {}\n", dhcp_text(m.dhcp));
        }
        None => match primary {
            Some(ip) => s += &format!("IP-адрес / IP address:  {ip}\n"),
            None => s += "IP-адрес / IP address:  нет сети / no network\n",
        },
    }
    if !all.is_empty() {
        s += "\nДругие адаптеры / Other adapters:\n";
        for i in &all {
            let p = i.prefix.map_or(String::new(), |p| format!("/{p}"));
            let gw = i.gateway.map_or(String::new(), |g| format!(", шлюз / gw {g}"));
            let d = match i.dhcp {
                Some(true) => ", DHCP",
                Some(false) => ", static",
                None => "",
            };
            s += &format!("  {}{p}{gw}{d}   ({})\n", i.ip, i.name);
        }
    }
    s += "\nCtrl+C — скопировать / copy";
    s
}

#[cfg(windows)]
fn show(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (t, c) = (wide(text), wide("My local IP"));
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONINFORMATION) };
}

#[cfg(not(windows))]
fn show(text: &str) {
    println!("{text}");
}

fn main() {
    show(&report());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mask_from_prefix() {
        assert_eq!(mask(23), Ipv4Addr::new(255, 255, 254, 0));
        assert_eq!(mask(18), Ipv4Addr::new(255, 255, 192, 0));
        assert_eq!(mask(32), Ipv4Addr::new(255, 255, 255, 255));
        assert_eq!(mask(0), Ipv4Addr::new(0, 0, 0, 0));
    }
}
