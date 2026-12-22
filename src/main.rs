//! my-local-ip: show the computer name and its local IPv4 addresses in one window.
//! On Windows it opens a message box (Ctrl+C in the box copies the text).
//! On other systems it prints the same text to stdout.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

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

/// (adapter name, address) for every IPv4 address except loopback and link-local.
fn all_ipv4() -> Vec<(String, Ipv4Addr)> {
    let mut out: Vec<(String, Ipv4Addr)> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.ip() {
            IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_link_local() => Some((i.name, ip)),
            _ => None,
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

fn report() -> String {
    let mut s = format!("Компьютер / Computer:  {}\n", hostname());
    let all = all_ipv4();
    match primary_ipv4().or_else(|| all.first().map(|(_, ip)| *ip)) {
        Some(ip) => s += &format!("IP-адрес / IP address:  {ip}\n"),
        None => s += "IP-адрес / IP address:  нет сети / no network\n",
    }
    if all.len() > 1 {
        s += "\nВсе адреса / All addresses:\n";
        for (name, ip) in &all {
            s += &format!("  {ip}   ({name})\n");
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
