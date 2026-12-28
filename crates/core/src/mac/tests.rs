//! De faux Mac, décrits comme le fait la commande `ioreg` d'Apple, et ce que RustPorts doit en dire.
use super::collect::{model_name, Collector, Reading};
use super::display::Shown;
use super::net::{Link, NetKind};
use super::registry::{Node, Prop, Props, Registry, Step};
use super::sound::Sound;
use super::storage::Mount;
use super::WANTS;
use crate::decode::Mode;
use crate::live::Wifi;
use crate::model::{Computer, Device, Snapshot};
use crate::ports::enrich;
use std::collections::HashMap;

// ------------------------------------------------------------------ lecture d'un relevé d'ioreg
/// Classes dont héritent celles des relevés
const PARENTS: [(&str, &str); 22] = [
    ("AppleHPMInterfaceType10", "IOPort"),
    ("AppleHPMInterfaceType11", "IOPort"),
    ("AppleTCControllerType10", "IOPort"),
    ("AppleTCControllerType11", "IOPort"),
    ("IOPortTransportStateDisplayPort", "IOPortTransportState"),
    ("IOPortTransportStateUSB3", "IOPortTransportState"),
    ("IOPortTransportStateCC", "IOPortTransportState"),
    ("AppleUSB20XHCITypeCPort", "AppleUSBHostPort"),
    ("AppleUSB30XHCITypeCPort", "AppleUSBHostPort"),
    ("AppleUSB20XHCIPort", "AppleUSBHostPort"),
    ("AppleUSB30XHCIPort", "AppleUSBHostPort"),
    ("AppleUSB20HubPort", "AppleUSBHostPort"),
    ("AppleUSB30HubPort", "AppleUSBHostPort"),
    ("AppleUserHIDDevice", "IOHIDDevice"),
    ("IOBluetoothHIDDriver", "IOHIDDevice"),
    ("AppleAPFSMedia", "IOMedia"),
    ("AppleAPFSVolume", "IOMedia"),
    ("IOEthernetInterface", "IONetworkInterface"),
    ("IOSkywalkNetworkInterface", "IONetworkInterface"),
    ("AppleCLCD2", "IOMobileFramebuffer"),
    ("AppleDisplay", "IODisplay"),
    ("IOThunderboltSwitchType5", "IOThunderboltSwitch"),
];

struct Raw {
    id: u64,
    class: String,
    name: String,
    parent: Option<usize>,
    props: Props,
}

/// Valeur telle qu'ioreg l'écrit : "texte", 12, Yes, <00ff>, (1,2), {"a"=1}
fn value(s: &mut &str) -> Prop {
    *s = s.trim_start();
    let c = s.chars().next().unwrap_or(' ');
    let mut until = |stop: &[char]| {
        let end = s.find(stop).unwrap_or(s.len());
        let (a, b) = s.split_at(end);
        *s = b;
        a.trim().to_string()
    };
    match c {
        '"' => {
            let end = s[1..].find('"').unwrap() + 1;
            let t = s[1..end].to_string();
            *s = &s[end + 1..];
            Prop::Text(t)
        }
        '<' => {
            let inside = until(&['>']);
            *s = &s[1..];
            let inside = &inside[1..];
            Prop::Data(match inside.strip_prefix('"') {
                Some(t) => [t.trim_end_matches('"').as_bytes(), &[0]].concat(),
                None => (0..inside.len() / 2).map(|i| u8::from_str_radix(&inside[2 * i..2 * i + 2], 16).unwrap()).collect(),
            })
        }
        '(' | '{' => {
            let close = if c == '(' { ')' } else { '}' };
            *s = &s[1..];
            let (mut list, mut dict) = (vec![], vec![]);
            while !s.trim_start().starts_with(close) {
                if c == '{' {
                    let Prop::Text(k) = value(s) else { panic!("clé attendue : {s}") };
                    *s = s.trim_start().strip_prefix('=').unwrap();
                    dict.push((k, value(s)));
                } else {
                    list.push(value(s));
                }
                *s = s.trim_start().strip_prefix(',').unwrap_or(s);
            }
            *s = &s.trim_start()[1..];
            if c == '(' { Prop::List(list) } else { Prop::Dict(Props(dict)) }
        }
        _ => match until(&[',', ')', '}']).as_str() {
            "Yes" => Prop::Bool(true),
            "No" => Prop::Bool(false),
            n => Prop::Int(n.parse::<i64>().or_else(|_| n.parse::<u64>().map(|n| n as i64)).unwrap_or_else(|_| panic!("valeur inconnue : {n}"))),
        },
    }
}

fn parse(text: &str) -> Vec<Raw> {
    let mut out: Vec<Raw> = Vec::new();
    let mut open: Vec<(usize, usize)> = Vec::new(); // (retrait, élément)
    for line in text.lines() {
        if let Some(at) = line.find("+-o ") {
            while open.last().is_some_and(|(d, _)| *d >= at) {
                open.pop();
            }
            let (name, rest) = line[at + 4..].split_once("<class ").unwrap();
            let (class, id) = rest.trim_end_matches('>').split_once(", id 0x").unwrap();
            let id = u64::from_str_radix(id.split([',', ' ']).next().unwrap(), 16).unwrap();
            out.push(Raw { id, class: class.into(), name: name.trim().split('@').next().unwrap().into(), parent: open.last().map(|o| o.1), props: Props::default() });
            open.push((at, out.len() - 1));
        } else if let Some((key, mut v)) = line.trim_matches([' ', '|']).strip_prefix('"').and_then(|l| l.split_once("\" = ")) {
            let v = value(&mut v);
            out.last_mut().unwrap().props.0.push((key.into(), v));
        }
    }
    out
}

/// Même photo que celle que prend `sys::photograph` sur un vrai Mac
fn photograph(text: &str) -> Registry {
    let raw = parse(text);
    let is = |class: &str, wanted: &str| class == wanted || PARENTS.iter().any(|(c, p)| *c == class && *p == wanted);
    let mut r = Registry { steps: raw.iter().map(|x| (x.id, Step { class: x.class.clone(), name: x.name.clone(), parent: x.parent.map(|p| raw[p].id) })).collect::<HashMap<_, _>>(), ..Default::default() };
    for w in WANTS {
        for x in raw.iter().filter(|x| is(&x.class, w.class)) {
            let mut props = Props(x.props.0.iter().filter(|(k, _)| w.own.is_empty() || w.own.contains(&k.as_str())).cloned().collect());
            for key in w.up.iter().filter(|k| x.props.get(k).is_none()) {
                let mut up = x.parent;
                while let Some(p) = up {
                    if let Some(v) = raw[p].props.get(key) {
                        props.0.push((key.to_string(), v.clone()));
                        break;
                    }
                    up = raw[p].parent;
                }
            }
            r.nodes.push(Node { id: x.id, of: w.class, class: x.class.clone(), name: x.name.clone(), props, parent: x.parent.map(|p| raw[p].id) });
        }
    }
    r
}

fn collect(r: &Reading) -> Snapshot {
    let mut s = Collector::new().assemble(r);
    enrich(&mut s);
    s
}
fn find<'a>(s: &'a Snapshot, name: &str) -> &'a Device {
    s.devices.iter().find(|d| d.name == name || d.name_key.as_deref() == Some(name)).unwrap_or_else(|| panic!("« {name} » absent : {:?}", s.devices.iter().map(|d| (&d.name, &d.name_key)).collect::<Vec<_>>()))
}
fn port_kind<'a>(s: &'a Snapshot, d: &Device) -> &'a str {
    s.port(d.port_ref.as_deref().unwrap_or("")).map_or("", |p| p.id.as_str())
}
fn screen(vendor: u32, product: u32, serial: u32, w: u32, h: u32) -> Shown {
    Shown { vendor, product, serial, built_in: false, width_mm: 597.0, height_mm: 336.0, mode: Some(Mode { w, h, hz: 60, max_hz: 60, native_w: w, native_h: h }) }
}
fn own_screen() -> Shown {
    Shown { vendor: 0x610, product: 0xA04E, built_in: true, ..Default::default() }
}

// ------------------------------------------------------------------ MacBook Air à puce Apple
/// Deux prises USB‑C et MagSafe. À gauche : une station avec clavier, réseau et écran, et un SSD. Le chargeur est sur MagSafe.
const AIR: &str = r#"
+-o Root  <class IORegistryEntry, id 0x100000100>
  +-o arm-io  <class AppleT811xIO, id 0x100000101>
    +-o hpm0  <class AppleARMIICDevice, id 0x100000110>
    | "port-number" = <01000000>
    | "port-location" = <"left-back">
    | +-o AppleHPMDevice  <class AppleHPMDeviceHALType3, id 0x100000111>
    |   +-o Port-USB-C@1  <class AppleHPMInterfaceType10, id 0x100000112>
    |     "PortType" = 2
    |     "PortDescription" = "Port-USB-C@1"
    |     "PortTypeDescription" = "USB-C"
    |     "PortNumber" = 1
    |     "ConnectionActive" = Yes
    |     "TransportsSupported" = ("CC","USB2","USB3","CIO","DisplayPort")
    |     "TransportsActive" = ("CC","USB2","USB3","DisplayPort")
    |     +-o DisplayPort  <class IOPortTransportStateDisplayPort, id 0x100000113>
    |     | "Active" = Yes
    |     | "TransportDescription" = "Port-USB-C@1/DisplayPort"
    |     | "SinkCount" = 1
    |     | "LinkRate" = 30
    |     +-o USB3  <class IOPortTransportStateUSB3, id 0x100000114>
    |       "Active" = Yes
    +-o hpm1  <class AppleARMIICDevice, id 0x100000120>
    | "port-number" = <02000000>
    | "port-location" = <"left-front">
    | +-o AppleHPMDevice  <class AppleHPMDeviceHALType3, id 0x100000121>
    |   +-o Port-USB-C@2  <class AppleHPMInterfaceType10, id 0x100000122>
    |     "PortDescription" = "Port-USB-C@2"
    |     "PortTypeDescription" = "USB-C"
    |     "PortNumber" = 2
    |     "ConnectionActive" = Yes
    |     "TransportsSupported" = ("CC","USB2","USB3","CIO","DisplayPort")
    |     "TransportsActive" = ("CC","USB3")
    +-o hpm5  <class AppleARMIICDevice, id 0x100000130>
    | +-o AppleHPMDevice  <class AppleHPMDeviceHALType3, id 0x100000131>
    |   +-o Port-MagSafe 3@1  <class AppleHPMInterfaceType11, id 0x100000132>
    |     "PortType" = 17
    |     "PortDescription" = "Port-MagSafe 3@1"
    |     "PortTypeDescription" = "MagSafe 3"
    |     "PortNumber" = 1
    |     "ConnectionActive" = Yes
    |     "TransportsSupported" = ()
    |     +-o Power In  <class IOPortFeaturePowerIn, id 0x100000133>
    |       +-o USB-PD  <class IOPortFeaturePowerSource, id 0x100000134>
    |       | "PowerSourceName" = "USB-PD"
    |       | "ParentPortTypeDescription" = "MagSafe 3"
    |       | "ParentPortNumber" = 1
    |       | "WinningPowerSourceOption" = {"Voltage (mV)"=20000,"Max Current (mA)"=1750,"Max Power (mW)"=35000}
    |       | "PowerSourceOptions" = ({"Voltage (mV)"=5000,"Max Current (mA)"=3000,"Max Power (mW)"=15000},{"Voltage (mV)"=20000,"Max Current (mA)"=1750,"Max Power (mW)"=35000})
    |       +-o Brick ID  <class IOPortFeaturePowerSource, id 0x100000135>
    |         "PowerSourceName" = "Brick ID"
    |         "WinningPowerSourceOption" = {}
    +-o usb-drd0  <class AppleARMIODevice, id 0x100000200>
    | "port-number" = <01000000>
    | +-o AppleT8122USBXHCI@00000000  <class AppleT8122USBXHCI, id 0x100000201>
    |   "locationID" = 0
    |   +-o usb-drd0-port-hs@00100000  <class AppleUSB20XHCITypeCPort, id 0x100000202>
    |   | "locationID" = 1048576
    |   | "UsbIOPort" = "IOService:/AppleARMPE/arm-io/AppleT811xIO/hpm0/AppleHPMDevice/Port-USB-C@1"
    |   | +-o USB2.1 Hub@00100000  <class IOUSBHostDevice, id 0x100000210>
    |   |   "idVendor" = 8457
    |   |   "idProduct" = 10263
    |   |   "bDeviceClass" = 9
    |   |   "bcdUSB" = 528
    |   |   "USB Product Name" = "USB2.1 Hub"
    |   |   "UsbLinkSpeed" = 480000000
    |   |   "locationID" = 1048576
    |   |   +-o AppleUSB20HubPort@00110000  <class AppleUSB20HubPort, id 0x100000211>
    |   |   | +-o Keychron K2@00110000  <class IOUSBHostDevice, id 0x100000212>
    |   |   |   "idVendor" = 13364
    |   |   |   "idProduct" = 592
    |   |   |   "USB Product Name" = "Keychron K2"
    |   |   |   "USB Vendor Name" = "Keychron"
    |   |   |   "UsbLinkSpeed" = 12000000
    |   |   |   "locationID" = 1114112
    |   |   |   +-o IOUSBHostInterface@0  <class IOUSBHostInterface, id 0x100000213>
    |   |   |     "bInterfaceNumber" = 0
    |   |   |     "bInterfaceClass" = 3
    |   |   |     "bInterfaceProtocol" = 1
    |   |   |     +-o AppleUserUSBHostHIDDevice  <class AppleUserHIDDevice, id 0x100000214>
    |   |   |       "Transport" = "USB"
    |   |   |       "PrimaryUsagePage" = 1
    |   |   |       "PrimaryUsage" = 6
    |   |   |       "DeviceUsagePairs" = ({"DeviceUsagePage"=1,"DeviceUsage"=6})
    |   |   +-o AppleUSB20HubPort@00150000  <class AppleUSB20HubPort, id 0x100000215>
    |   |     +-o USB Billboard@00150000  <class IOUSBHostDevice, id 0x100000216>
    |   |       "idVendor" = 8457
    |   |       "idProduct" = 34832
    |   |       "bDeviceClass" = 17
    |   |       "locationID" = 1376256
    |   +-o usb-drd0-port-ss@00200000  <class AppleUSB30XHCITypeCPort, id 0x100000220>
    |     "locationID" = 2097152
    |     "UsbIOPort" = "IOService:/AppleARMPE/arm-io/AppleT811xIO/hpm0/AppleHPMDevice/Port-USB-C@1"
    |     +-o USB3.1 Hub@00200000  <class IOUSBHostDevice, id 0x100000221>
    |       "idVendor" = 8457
    |       "idProduct" = 2071
    |       "bDeviceClass" = 9
    |       "USB Product Name" = "USB3.1 Hub"
    |       "UsbLinkSpeed" = 5000000000
    |       "locationID" = 2097152
    |       +-o AppleUSB30HubPort@00230000  <class AppleUSB30HubPort, id 0x100000222>
    |         +-o USB 10_100_1000 LAN@00230000  <class IOUSBHostDevice, id 0x100000223>
    |           "idVendor" = 3034
    |           "idProduct" = 33107
    |           "USB Product Name" = "USB 10/100/1000 LAN"
    |           "USB Vendor Name" = "Realtek"
    |           "UsbLinkSpeed" = 5000000000
    |           "locationID" = 2293760
    |           +-o AppleUserECM  <class AppleUserECM, id 0x100000224>
    |             +-o en7  <class IOEthernetInterface, id 0x100000225>
    |               "BSD Name" = "en7"
    |               "IOBuiltin" = No
    +-o usb-drd1  <class AppleARMIODevice, id 0x100000300>
    | "port-number" = <02000000>
    | +-o AppleT8122USBXHCI@01000000  <class AppleT8122USBXHCI, id 0x100000301>
    |   +-o usb-drd1-port-hs@01100000  <class AppleUSB20XHCITypeCPort, id 0x100000302>
    |   | "locationID" = 17825792
    |   +-o usb-drd1-port-ss@01200000  <class AppleUSB30XHCITypeCPort, id 0x100000303>
    |     "locationID" = 18874368
    |     +-o Extreme SSD@01200000  <class IOUSBHostDevice, id 0x100000304>
    |       "idVendor" = 1921
    |       "idProduct" = 21900
    |       "USB Product Name" = "Extreme SSD"
    |       "USB Vendor Name" = "SanDisk"
    |       "USB Serial Number" = "32303437"
    |       "UsbLinkSpeed" = 10000000000
    |       "locationID" = 18874368
    |       +-o IOUSBHostInterface@0  <class IOUSBHostInterface, id 0x100000305>
    |         "bInterfaceClass" = 8
    |         "bInterfaceSubClass" = 6
    |         "bInterfaceProtocol" = 98
    |         +-o IOUSBMassStorageUASDriver  <class IOUSBMassStorageUASDriver, id 0x100000306>
    |           "Protocol Characteristics" = {"Physical Interconnect"="USB","Physical Interconnect Location"="External"}
    |           "Device Characteristics" = {"Vendor Name"="SanDisk ","Product Name"="Extreme SSD     ","Medium Type"="Solid State"}
    |           +-o SanDisk Extreme SSD Media  <class IOMedia, id 0x100000307>
    |             "BSD Name" = "disk4"
    |             "Whole" = Yes
    |             "Size" = 1000204886016
    |             "Removable" = No
    |             +-o IOGUIDPartitionScheme  <class IOGUIDPartitionScheme, id 0x100000308>
    |               +-o Untitled@2  <class IOMedia, id 0x100000309>
    |                 "BSD Name" = "disk4s2"
    |                 "Whole" = No
    |                 "Size" = 999995129856
    |                 +-o AppleAPFSContainerScheme  <class AppleAPFSContainerScheme, id 0x10000030a>
    |                   +-o AppleAPFSMedia  <class AppleAPFSMedia, id 0x10000030b>
    |                     "BSD Name" = "disk5"
    |                     "Whole" = Yes
    |                     "Size" = 999995129856
    |                     +-o AppleAPFSContainer  <class AppleAPFSContainer, id 0x10000030c>
    |                       +-o Photos@1  <class AppleAPFSVolume, id 0x10000030d>
    |                         "BSD Name" = "disk5s1"
    |                         "Whole" = No
    +-o dispext0  <class AppleARMIODevice, id 0x100000400>
    | +-o AppleCLCD2  <class AppleCLCD2, id 0x100000401>
    |   "external" = Yes
    |   "Transport" = {"Upstream"="DP","Downstream"="DP"}
    |   "DisplayAttributes" = {"ProductAttributes"={"ManufacturerID"="DEL","LegacyManufacturerID"=4268,"ProductID"=16795,"ProductName"="DELL U2723QE","SerialNumber"=810889804,"AlphanumericSerialNumber"="ABC1234","YearOfManufacture"=2023,"WeekOfManufacture"=7}}
    +-o ans  <class AppleARMIODevice, id 0x100000500>
    | "Protocol Characteristics" = {"Physical Interconnect"="Apple Fabric","Physical Interconnect Location"="Internal"}
    | +-o APPLE SSD AP0512Z Media  <class IOMedia, id 0x100000501>
    |   "BSD Name" = "disk0"
    |   "Whole" = Yes
    |   "Size" = 500277792768
    +-o wlan  <class AppleBCMWLANCore, id 0x100000600>
    | +-o en0  <class IOSkywalkNetworkInterface, id 0x100000601>
    |   "BSD Name" = "en0"
    |   "IOBuiltin" = Yes
    +-o AppleSmartBatteryManager  <class AppleSmartBatteryManager, id 0x100000700>
    | +-o AppleSmartBattery  <class AppleSmartBattery, id 0x100000701>
    |   "BatteryInstalled" = Yes
    |   "ExternalConnected" = Yes
    |   "IsCharging" = Yes
    |   "FullyCharged" = No
    |   "CurrentCapacity" = 62
    |   "MaxCapacity" = 100
    |   "AppleRawCurrentCapacity" = 2750
    |   "AppleRawMaxCapacity" = 4310
    |   "NominalChargeCapacity" = 4400
    |   "DesignCapacity" = 4563
    |   "CycleCount" = 143
    |   "Voltage" = 12350
    |   "Amperage" = 1240
    |   "TimeRemaining" = 88
    |   "AdapterDetails" = {"Watts"=35,"Name"="35W Dual USB-C Port Compact Power Adapter","AdapterVoltage"=20000,"Current"=1750,"SerialString"="C4H123"}
    |   "BatteryData" = {"CellVoltage"=(4116,4117,4117),"Serial"="F8Y123"}
    |   "PowerTelemetryData" = {"SystemPowerIn"=24830,"SystemLoad"=9140,"BatteryPower"=15690}
    +-o IOBluetoothHCIController  <class IOBluetoothHCIController, id 0x100000800>
      +-o Magic Mouse  <class IOBluetoothHIDDriver, id 0x100000801>
        "Transport" = "Bluetooth"
        "Product" = "Magic Mouse"
        "DeviceAddress" = "aa-bb-cc-00-11-22"
        "PrimaryUsagePage" = 1
        "PrimaryUsage" = 2
        +-o AppleDeviceManagementHIDEventService  <class AppleDeviceManagementHIDEventService, id 0x100000802>
          "DeviceAddress" = "aa-bb-cc-00-11-22"
          "Product" = "Magic Mouse"
          "BatteryPercent" = 71
"#;

fn air() -> Reading {
    let bt = |name: &str, uid: &str, output: bool| Sound { name: name.into(), uid: uid.into(), wire: *b"blue", input: !output, output, source: None };
    Reading {
        registry: photograph(AIR),
        shown: vec![own_screen(), screen(4268, 16795, 810889804, 3840, 2160)],
        sounds: vec![
            Sound { name: "Haut-parleurs".into(), uid: "BuiltInSpeakerDevice".into(), wire: *b"bltn", input: false, output: true, source: Some(*b"ispk") },
            bt("AirPods Pro", "11-22-33-44-55-66:output", true),
            bt("AirPods Pro", "11-22-33-44-55-66:input", false),
        ],
        links: vec![
            Link { name: "en0".into(), label: "Wi-Fi".into(), kind: NetKind::Wifi, mac: "3E:00:00:00:00:01".into(), mbps: 1201.0, wifi: Some(Wifi { signal: 82, generation: 6, channel: 44, mhz: 5500, tx_mbps: 1201.0, ..Default::default() }) },
            Link { name: "en7".into(), label: "USB 10/100/1000 LAN".into(), kind: NetKind::Wired, mac: "00:E0:4C:00:00:01".into(), mbps: 1000.0, wifi: None },
        ],
        mounts: vec![
            Mount { device: "disk3s1s1".into(), dir: "/".into(), fs: "apfs".into(), size: 494e9, free: 200e9 },
            Mount { device: "disk5s1".into(), dir: "/Volumes/Photos".into(), fs: "apfs".into(), size: 1000e9, free: 250e9 },
        ],
        computer: Computer { name: "MacBook Air de Jean".into(), maker: "Apple".into(), model: "MacBook Air (13-inch, M3, 2024)".into(), os: "macOS 26.1".into() },
    }
}

#[test]
fn prises_d_un_macbook_air() {
    let s = collect(&air());
    let kinds: Vec<(&str, &str, Option<u32>, Option<&str>, bool)> = s.ports.iter().map(|p| (p.id.as_str(), p.kind.as_str(), p.n, p.place.as_deref(), p.thunderbolt)).collect();
    assert_eq!(kinds, [("mac|USB-C@1", "usb-c", Some(1), Some("left-back"), true), ("mac|USB-C@2", "usb-c", Some(2), Some("left-front"), true), ("mac|MagSafe 3@1", "magsafe", None, None, false)]);
    let ssd = find(&s, "SanDisk Extreme SSD");
    assert_eq!((port_kind(&s, ssd), ssd.speed_mbps, ssd.usage, ssd.vendor.as_deref(), ssd.id.as_str()), ("mac|USB-C@2", Some(10_000.0), Some(75), Some("SanDisk"), "USB\\VID_0781&PID_558C\\32303437"));
    assert_eq!(ssd.info.iter().filter(|(k, _)| k == "volume").map(|(_, v)| (v["letter"].as_str().unwrap(), v["fs"].as_str().unwrap())).collect::<Vec<_>>(), [("Photos", "APFS")], "volume APFS retrouvé sur son vrai disque");
    assert!(ssd.eject.as_deref().unwrap().starts_with("disk4|"), "le vrai disque, pas celui que macOS fabrique");
}

#[test]
fn station_et_ecran_en_usb_c() {
    let s = collect(&air());
    // L'image passe par la prise 1, macOS le dit : plus jamais « DisplayPort » sans prise
    let screen = find(&s, "DELL U2723QE");
    assert_eq!((port_kind(&s, screen), screen.port_type.as_deref(), screen.connection.as_str()), ("mac|USB-C@1", Some("usb-c"), "dp"));
    assert_eq!((screen.info_str("note"), screen.vendor.as_deref(), screen.info_str("model")), (Some("usbc-dock"), Some("DEL"), Some("DEL419B")));
    let dock = s.devices.iter().find(|d| d.category == "dock").expect("station d'accueil");
    assert_eq!((dock.name_key.as_deref(), port_kind(&s, dock)), (Some("adapter"), "mac|USB-C@1"));
    for name in ["Keychron K2", "USB 10/100/1000 LAN", "DELL U2723QE"] {
        assert_eq!(find(&s, name).dock.as_deref(), Some(dock.id.as_str()), "{name}");
    }
    assert_eq!((find(&s, "Keychron K2").category.as_str(), find(&s, "USB 10/100/1000 LAN").connection.as_str()), ("keyboard", "ethernet-usb"));
    assert_eq!(s.keyboards.iter().map(|k| k.name.as_str()).collect::<Vec<_>>(), ["Keychron K2"]);
}

#[test]
fn chargeur_magsafe_et_consommation() {
    let s = collect(&air());
    let p = &s.power;
    assert_eq!((p.on_ac, p.has_battery, p.laptop, p.battery_percent, p.charging), (true, true, Some(true), Some(62), true));
    assert_eq!((p.charger_seen_w, p.charger_port.as_deref(), p.load_w), (Some(35.0), Some("mac|MagSafe 3@1"), Some(9.1)));
    assert_eq!((p.charge_w, p.voltage, p.cycles, p.health_percent, p.capacity_wh, p.draw_w, p.drain_w), (Some(15.3), Some(12.35), Some(143), Some(96), Some(49.4), None, None));
    let charger = find(&s, "charger");
    assert_eq!((port_kind(&s, charger), charger.info_str("model")), ("mac|MagSafe 3@1", Some("35W Dual USB-C Port Compact Power Adapter")));
}

#[test]
fn sans_fil() {
    let s = collect(&air());
    let mouse = find(&s, "Magic Mouse");
    assert_eq!((mouse.category.as_str(), mouse.battery, mouse.connection.as_str(), mouse.info_str("btAddress")), ("mouse", Some(71), "bluetooth", Some("AA:BB:CC:00:11:22")));
    assert_eq!(find(&s, "AirPods Pro").category, "audio");
    assert_eq!(s.devices.iter().filter(|d| d.name == "AirPods Pro").count(), 1);
    let wifi = s.devices.iter().find(|d| d.connection == "wifi").unwrap();
    assert_eq!((wifi.info_str("wifiAccess"), wifi.info_str("band"), wifi.speed_mbps), (Some("ask"), Some("5"), Some(1201.0)), "nom du réseau réservé par macOS");
    assert!(!s.devices.iter().any(|d| d.connection == "jack"), "aucun casque branché");
}

#[test]
fn rien_de_personnel_dans_le_diagnostic() {
    let s = collect(&air());
    let text = s.diagnostic.to_string();
    for secret in ["32303437", "ABC1234", "810889804", "C4H123", "F8Y123", "aa-bb-cc", "Jean", "Photos"] {
        assert!(!text.contains(secret), "{secret}");
    }
    assert!(text.contains("WinningPowerSourceOption") && text.contains("left-back") && text.contains("Port-USB-C@1/DisplayPort"), "le nécessaire pour comprendre un Mac inconnu");
}

#[test]
fn disque_ejecte_qui_reste_branche() {
    let mut c = Collector::new();
    let before = air();
    c.assemble(&before);
    // Après l'éjection, la clé est toujours reliée en USB, mais son disque a disparu
    let mut after = before.clone();
    after.registry.nodes.retain(|n| n.of != "IOMedia" || n.name.contains("APPLE"));
    assert!(!c.assemble(&after).devices.iter().any(|d| d.name.contains("Extreme")));
    // Lecteur dont aucun disque n'a jamais été vu (lecteur de cartes vide) : montré
    assert!(Collector::new().assemble(&after).devices.iter().any(|d| d.name.contains("Extreme") && d.category == "storage"));
}

#[test]
fn sur_batterie() {
    let mut r = air();
    r.registry = photograph(&AIR.replace("\"ExternalConnected\" = Yes", "\"ExternalConnected\" = No").replace("\"IsCharging\" = Yes", "\"IsCharging\" = No").replace("\"Amperage\" = 1240", "\"Amperage\" = 18446744073709550616"));
    let p = collect(&r).power;
    assert_eq!((p.on_ac, p.draw_w, p.charge_w, p.remaining_minutes, p.charger_seen_w, p.charger_port, p.load_w), (false, Some(12.4), None, Some(88), None, None, None));
}

/// macOS 27 a déplacé les valeurs de la jauge
#[test]
fn batterie_de_macos_27() {
    let moved = AIR.replace("    |   \"AppleRawCurrentCapacity\" = 2750\n    |   \"AppleRawMaxCapacity\" = 4310\n    |   \"NominalChargeCapacity\" = 4400\n    |   \"DesignCapacity\" = 4563\n", "").replace(
        "    +-o IOBluetoothHCIController",
        "    +-o AppleSmartBatteryPack  <class AppleSmartBatteryPack, id 0x100000710>\n    | \"BatteryData\" = {\"DesignCapacity\"=4563,\"NominalChargeCapacity\"=4400,\"AppleRawMaxCapacity\"=4310,\"AppleRawCurrentCapacity\"=2750,\"CellVoltage\"=(4116,4117,4117)}\n    +-o IOBluetoothHCIController",
    );
    assert_ne!(moved, AIR);
    let p = collect(&Reading { registry: photograph(&moved), ..air() }).power;
    assert_eq!((p.battery_percent, p.health_percent, p.capacity_wh), (Some(62), Some(96), Some(49.4)));
}

#[test]
fn noms_des_modeles() {
    assert_eq!(["MacBookPro16,1", "Macmini9,1", "iMac20,2", "Mac14,2", "VirtualMac2,1"].map(model_name), ["MacBook Pro (16,1)", "Mac mini (9,1)", "iMac (20,2)", "Mac (14,2)", "VirtualMac (2,1)"]);
}
