<div align="center">

<img src="build/icon.png" alt="" width="96">

# RustPorts

**What's plugged into your PC, into which port, and how much power it draws. In real time.**

[Français](README.md) · **English**

Based on [PrimaPorts](https://github.com/SkyFrostYT/PrimaPorts) by [SkyFrostYT](https://github.com/SkyFrostYT)

[![Version](https://img.shields.io/github/package-json/v/WordcraftV/PrimaPortsRust/RustMain?label=version&color=16a35a)](https://github.com/WordcraftV/PrimaPortsRust/releases?q=RustPorts&expanded=true)
![Windows 10 / 11](https://img.shields.io/badge/Windows-10%20%2F%2011-0078D4)

### [⬇ Download RustPorts for Windows](https://github.com/WordcraftV/PrimaPortsRust/releases?q=RustPorts&expanded=true)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshot-en-dark.png">
  <img src="docs/screenshot-en-light.png" alt="RustPorts window: ports in use, connected devices, power and activity">
</picture>

## Why RustPorts?

Windows knows exactly what is plugged into your computer, but that information is scattered across
Device Manager, Bluetooth settings and power settings. RustPorts brings it all together in one clean
window: one glance tells you **which port is in use, by what, at what speed and at what power**.

RustPorts is PrimaPorts rewritten in Rust: the same features, with far less memory and processing. The original version,
built with Electron, keeps the name PrimaPorts.

## Features

- **PC ports**: every occupied port (USB‑A, USB‑C, HDMI, DisplayPort, audio jack, Ethernet, Bluetooth, power) with the device plugged into it.
- **Live network**: every connection (Ethernet, Wi‑Fi, 4G/5G, phone tethering over USB or Bluetooth) with its received and sent throughput, updated every second, and a one-minute graph in its details. For Wi‑Fi: network name, signal, standard (Wi‑Fi 5, 6, 6E, 7), band and channel.
- **Docks**: a USB‑C dock (Lenovo, Dell, HP, generic…), USB dock (DisplayLink) or Thunderbolt dock shows up as a single device, with its displays, its Ethernet and whatever is plugged into it listed underneath. One notification when it is plugged in or unplugged.
- **Connected devices**: mice, keyboards, USB drives and disks, displays, headsets, phones… with the exact port, the negotiated speed (12 Mbit/s, 480 Mbit/s, 5 Gbit/s…) and the power each USB device requests.
- **Tips**: RustPorts flags a device running slower than it could (SSD on a USB 2 port, slow hub or cable) and suggests a faster free port, a port asked for more power than it guarantees (unpowered hub full of drives), a display set below its resolution or refresh rate, a charger that is too weak (the battery drains although the PC is plugged in) and a device that keeps disconnecting (loose connection, damaged cable, low battery): a single tip instead of a shower of notifications.
- **New keyboard**: a rigged USB stick can pass itself off as a keyboard and type on your behalf. RustPorts warns you when a device never seen on this PC shows up as a keyboard, without blocking anything.
- **PC map**: place each port once on the side of the PC where it is (drag and drop or keyboard); free and used ports are easy to spot, and tips say "on the right", "at the back"…
- **Your devices**: rename them ("Photo drive"), silence a chatty device, safely eject a USB drive from its details or by right-clicking the tray icon (RustPorts tells you which program is blocking, if any).
- **Bluetooth**: only devices that are actually connected are shown, with their battery level when they report it.
- **Power**: power drawn from the charger, battery charging rate, PC consumption measured on battery, battery capacity, voltage, health (what is left of the original capacity) and charge cycles.
- **Real time**: a device appears as soon as it is plugged in and disappears as soon as it is removed. The activity log keeps track of every connection, with search, filter and export.
- **Unobtrusive**: closing the window sends it to the system tray. RustPorts keeps watching and shows a Windows notification for every connection.
- **Your style**: six ready-made styles (Prima, Office, Neon, Retro, Candy, Night) or fine-tuning: light, dark or automatic mode, 8 accent colors or any color, 4 ambiances, 4 icon packs (Outline, Duo, Colors, Emoji), 4 logos (also used for the tray icon), corners, density and font.
- **Bilingual**: English and French interface, following your Windows language or your own choice.
- **Ultra light**: written in Rust. A scan takes a few tens of milliseconds, nothing runs between two connections (Windows notifies RustPorts) and, with the window closed, only a tiny program of a few megabytes stays in the notification area.
- **Handy**: global shortcut to open RustPorts from anywhere (off by default), start with Windows, export to CSV, JSON or text, quick search (`Ctrl K`), light or dark theme, layout that adapts to your screen size.

<div align="center">
  <img src="docs/screenshot-en-details.png" alt="Device details: port in use, negotiated speed and requested power" width="88%">
  <br><sub>Device details: port, speed, power, identifiers.</sub>
</div>

<div align="center">
  <img src="docs/screenshot-en-customize.png" alt="Customize panel: ready-made styles, mode, accent color, ambiance" width="60%">
  <br><sub>The Customize panel: ready-made styles, colors, icon and logo packs.</sub>
</div>

## Installation

1. Download the [latest release](https://github.com/WordcraftV/PrimaPortsRust/releases?q=RustPorts&expanded=true) (not published yet: meanwhile, the same files are at the bottom of the [latest successful build](https://github.com/WordcraftV/PrimaPortsRust/actions/workflows/ci.yml?query=branch%3ARustMain+is%3Asuccess), with a GitHub account):
   - **`RustPorts-Setup-x.y.z.exe`**: installer, with Desktop and Start menu shortcuts (recommended);
   - **`RustPorts-x.y.z-portable.exe`**: no installation, just run it.
2. Run the file. Since the executable is not code-signed, Windows SmartScreen may show
   "Windows protected your PC": click **More info**, then **Run anyway**.

**Requirements:** Windows 10 or 11, 64-bit. No administrator rights needed.
RustPorts renders its interface with WebView2, already present on up-to-date Windows 10 and 11 (the installer adds it if needed).

**Coming from PrimaPorts?** Launch RustPorts once, then uninstall the old version if you like (*Settings* → *Apps*).
- **PrimaPorts 2.x** is RustPorts under its former name. Quit it first (right-click its icon → *Quit*). Everything is carried over: settings, device names, activity, appearance, PC map and starting with Windows.
- **PrimaPorts 1.x** (Electron): the activity log, settings, device names and charger wattage are carried over; the appearance and the PC map need to be set up once again. Both apps can stay installed.

## Usage

| Action | How |
| --- | --- |
| See a device's details | Click its row, or its port under *PC ports* |
| Set your charger's wattage | Power panel → *Set its wattage* |
| Measure your PC's consumption | Unplug the charger for about ten seconds |
| Switch between English and French | **FR / EN** button, top right |
| Change style, colors, icons or logo | Palette button, top right, or **…** menu → *Customize appearance* |
| Rename, silence notifications, eject | Device details (click its row) |
| Eject a drive without opening the window | Right-click the tray icon → *Eject…* |
| Place ports on the PC map | "PC ports" → map button → *Arrange* |
| Notifications, tips, security, shortcut, startup | **…** menu → *Settings* (or `Ctrl ,`) |
| Export | **…** menu, top right |
| Rescan · Search · Zoom | `F5` · `Ctrl K` · `Ctrl +` / `Ctrl -` / `Ctrl 0` |
| Actually quit | Right-click the tray icon → *Quit* |

## Privacy

RustPorts runs **entirely offline**: no internet connection, no telemetry, no account. WebView2, the Windows component that displays its window, would contact Microsoft by itself: RustPorts sets it up so that it cannot find any server, and an automatic check verifies it for every version.

**Wi‑Fi**: Windows 11 (24H2 and later) only shares the network name and signal with apps allowed to use location. RustPorts only asks for them when you click "Show name and signal" in the Wi‑Fi details, and never reads your position.

The activity log and settings stay on your PC, in `%APPDATA%\RustPorts`. On first launch they are carried over from PrimaPorts if it was used on this PC; **Clear** in the activity card also erases, in its folder, what was carried over.

**Reporting a problem?** The **…** menu → **Diagnostic file** saves RustPorts' technical log (crashes, errors, durations) and the state of the PC. It is always anonymous (your user name and the PC name are hidden) and nothing is sent: you attach it yourself.

Before sharing an export on a forum, tick **Anonymous exports** in the **…** menu: the PC name, serial numbers, MAC and Bluetooth addresses, Bluetooth device names (often "Firstname's iPhone"), phone, wireless display, audio output, volume, Wi‑Fi network and connection names, and the names you gave your devices are removed.

## How it works

- **All Rust, no PowerShell, no WMI.** The device list is read from Windows (SetupAPI) in a single pass; USB ports, their type, the negotiated speed and the declared power are read from the USB controllers, the way Microsoft's USBView tool does; displays through the Windows display API and their EDID; battery, network and drives through their drivers.
- **Nothing runs for nothing.** Windows notifies RustPorts of every connection, AC / battery switch, network cable or audio jack; a scan only runs then (plus a safety check every 30 s with the window open, every 5 min otherwise).
- **Window closed, memory released.** The window (WebView2 web engine) is destroyed 30 s after being hidden and recreated when reopened: only a tiny program stays in the notification area.
- **Windows libraries only.** A fake system library dropped next to the portable version, in Downloads for instance, is never loaded.
- The app is built with [Tauri 2](https://tauri.app); the interface (HTML, CSS, JavaScript) is embedded in the program.

## Good to know

- The power shown for a USB device is **the maximum it declares**, not a live measurement.
- Windows does not report the charger's wattage: you enter it once in the Power panel.
- On AC power, Windows only measures the battery charging rate, so the PC's consumption is **estimated** from measurements taken on battery.
- Only USB ports are known in advance. An HDMI, audio jack or Ethernet port only appears while it is in use.
- With a USB‑C to HDMI adapter, Windows often reports "DisplayPort".
- A display connected over USB‑C is linked to its port when Windows gives a reliable hint (the display's USB hub, a device from its maker or bearing its model name, a "Billboard" device alone on the port). Windows never says which port carries the picture: without a hint, a laptop's display is shown "over USB‑C" (on the only free USB‑C port when there is just one), and you can set the port once in its details (**Plugged into**). RustPorts then remembers the PC's video output (graphics card and connector), which always leads to the same port, and recognizes any display plugged in there later; it also learns it on its own whenever a display gives a reliable hint.
- Windows does not report the power exchanged over USB Power Delivery. For a portable display powered by the PC, **Measure its consumption** in its details measures it on battery (PC consumption with the display, then without): an indicative value, remembered for that display model.
- A dock is recognized by what it contains beyond a plain hub (a "Billboard" device for video, a network adapter, a DisplayLink adapter). A Thunderbolt 3 dock has its own USB controller: RustPorts no longer counts its ports as the PC's, but cannot always tell which Thunderbolt port of the PC it is plugged into. Windows does not say whether the dock is charging the PC.
- Speed tips rely on what Windows knows about the device (read from its USB descriptors). Power tips compare the declared maximum with what a port guarantees (2.5 W on USB 2, 4.5 W on USB 3, 7.5 W on USB‑C): many ports supply more, hence the cautious wording.
- **Charger too weak**: the tip waits until the battery has been draining for at least five minutes and has lost 1% of its capacity; a short peak does not trigger it. If you limited charging in the manufacturer's settings, the PC may use the battery on purpose: hide the tip.
- **Keeps disconnecting**: three returns within thirty seconds on the same port, in ten minutes. The device's notifications are then paused and the activity only keeps its latest state, until ten quiet minutes have passed.
- **New keyboard**: many mice, wireless receivers and security keys also show up as a keyboard; each one is announced only once. Those already plugged in on first launch are assumed to be yours. RustPorts can neither stop a device from typing, nor recognize a rigged stick that copies the exact identity of a known keyboard that is currently unplugged.
- Health and cycles come from the battery itself: some laptops do not report them, and nothing is shown then.
- Live throughput is only measured while the window is open (one read of the Windows counters per second): with the window closed, nothing runs. Wi‑Fi and 4G/5G trigger neither notifications nor history entries, since they connect on their own (waking from sleep, changing networks). The Wi‑Fi network name is removed from anonymous exports.
- When in doubt, the JSON export (**…** menu) includes a `diagnostic` section with raw port and display data.

## Building from source

Requirements: [Rust](https://rustup.rs) (stable, with the Visual Studio build tools) and [Node.js](https://nodejs.org) 20 or later.

```bash
npm install
npm run dev
```

To produce the installer (`target/release/bundle/nsis/`) and the standalone program (`target/release/RustPorts.exe`, usable as the portable version):

```bash
npm run build
```

Tests:

```bash
npm test
cargo test --workspace
```

`npm test` checks strings, anonymous exports and appearance; `npm run test:ui` the interface in Edge; `cargo test` checks the core (ports, tips, settings, activity log) and, on Windows, the real scan, ejection and monitoring.

Tools:
- `cargo run --release -p rustports-core --bin rustports-collect` prints the PC snapshot as JSON (`--bench 30`: scan speed);
- `tools\compare.ps1` compares, on your PC, the Rust collector with the former PowerShell collector;
- `tools\measure.ps1 -Exe <program>` measures memory and CPU use, window hidden then open.

On every push to GitHub, continuous integration (`.github/workflows/ci.yml`) runs the tests and the collector on Windows, then builds the installer and the portable version (downloadable from the *Actions* tab). The `bench.yml` workflow measures side by side the consumption of version 1.3.0 (Electron) and of the Rust version.

**Publishing a version**: bump `version` in `package.json` (and `Cargo.toml`), then on GitHub *Releases* → *Draft a new release*, create a tag containing that number (e.g. `v2.0.0`) and publish. The `.github/workflows/release.yml` workflow builds the app from that tag and attaches the installer, the portable version and their SHA‑256 checksums to the release. For an already published release: *Actions* → *Release* → *Run workflow*.

| Folder / file | Purpose |
| --- | --- |
| `crates/core/` | Rust core: native collection (`collect/`), monitoring (`watch.rs`), ports and tips (`ports.rs`), settings and activity log (`engine.rs`), diagnostic log (`log.rs`), notification strings (`text.rs`). |
| `src-tauri/` | Tauri app: tray icon, window, notifications, global shortcut, start with Windows, commands called by the interface. |
| `ui/` | User interface (HTML, CSS, JavaScript); `ui/bridge.js` connects it to the Rust program, `ui/i18n.js` holds the English and French strings. |
| `ui/privacy.js` | Anonymous exports. |
| `ui/style.js` | Customization: ready-made styles, colors, ambiances, icon and logo packs. |
| `test/` | Interface tests (`npm test`, `npm run test:ui`). |
| `tools/` | Comparison with the former PowerShell collector (`legacy-collector/`), consumption measurements, portable version check (CI). |
| `build/` | Script that generates the icons (`python build/make-icons.py`). |
