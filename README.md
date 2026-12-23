# my-local-ip

Double-click `my-local-ip.exe` and see this computer's name and local IPv4 settings in a window:
address, subnet mask, gateway, and whether the address comes from DHCP or is set by hand.
No settings, no `ipconfig`, no console.

```
Компьютер / Computer:  LAB-PC-07
IP-адрес / IP address:  10.1.2.34
Маска / Subnet mask:  255.255.254.0 (/23)
Шлюз / Gateway:  10.1.2.1
Адрес / Address:  DHCP (автоматически / automatic)

Ctrl+C — скопировать / copy
```

- The main address is the one the system uses for outgoing traffic. No packet is sent to find it.
- If the computer has more than one address (VPN, second adapter), the window lists the others
  under "Other adapters", each with its prefix, gateway and DHCP state.
- On Linux/macOS the DHCP state is shown as `?`: the program does not read it there.
- Ctrl+C in the window copies the whole text. Paste it into a chat or a mail.

## Download

Take `my-local-ip.exe` from [Releases](../../releases). Windows may show a SmartScreen warning
because the file is not signed: click "More info" → "Run anyway".

## Build

- Windows: `cargo build --release`, the file is `target/release/my-local-ip.exe`.
- Linux with Docker, cross-build: `make exe`, the file is `dist/my-local-ip.exe`.
- On Linux/macOS `cargo run` prints the same text to the terminal.

A release is built by GitHub Actions when a tag `v*` is pushed.

## License

MIT
