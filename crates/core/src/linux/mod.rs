//! Tout ce qui est propre à Linux. Les appareils sont lus dans /sys, comme le font `lsusb` ou les réglages du bureau :
//! aucun programme lancé, aucun droit d'administrateur, et rien ne tourne entre deux branchements.
mod audio;
mod bluetooth;
pub mod collect;
pub mod desktop;
mod display;
mod net;
mod netlink;
mod power;
mod storage;
mod sysfs;
mod typec;
mod usb;
pub mod watch;
