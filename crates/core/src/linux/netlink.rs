//! Messages échangés avec le noyau (netlink) : état du Wi‑Fi, et annonces de branchements.
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::time::Duration;

/// Une discussion avec le noyau, d'un protocole donné ; `groups` : annonces auxquelles s'abonner
pub struct Netlink(OwnedFd);

impl Netlink {
    pub fn open(protocol: i32, groups: u32, blocking: bool) -> Option<Netlink> {
        unsafe {
            let flags = libc::SOCK_RAW | libc::SOCK_CLOEXEC | if blocking { 0 } else { libc::SOCK_NONBLOCK };
            let fd = libc::socket(libc::AF_NETLINK, flags, protocol);
            if fd < 0 {
                return None;
            }
            let s = Netlink(OwnedFd::from_raw_fd(fd));
            let mut addr: libc::sockaddr_nl = std::mem::zeroed();
            addr.nl_family = libc::AF_NETLINK as u16;
            addr.nl_groups = groups;
            (libc::bind(fd, &addr as *const _ as *const libc::sockaddr, std::mem::size_of::<libc::sockaddr_nl>() as u32) == 0).then_some(s)
        }
    }
    pub fn fd(&self) -> RawFd {
        self.0.as_raw_fd()
    }
    /// Une réponse ne se fait jamais attendre : au-delà, on s'en passe
    pub fn set_timeout(&self, t: Duration) {
        let tv = libc::timeval { tv_sec: t.as_secs() as libc::time_t, tv_usec: t.subsec_micros() as libc::suseconds_t };
        unsafe { libc::setsockopt(self.fd(), libc::SOL_SOCKET, libc::SO_RCVTIMEO, &tv as *const _ as *const libc::c_void, std::mem::size_of_val(&tv) as u32) };
    }
    pub fn send(&self, message: &[u8]) -> bool {
        unsafe { libc::send(self.fd(), message.as_ptr() as *const libc::c_void, message.len(), 0) == message.len() as isize }
    }
    /// Message suivant, seulement s'il vient du noyau : un autre programme peut écrire à cette adresse
    pub fn recv<'a>(&self, buf: &'a mut [u8]) -> Received<'a> {
        unsafe {
            let mut from: libc::sockaddr_nl = std::mem::zeroed();
            let mut len = std::mem::size_of::<libc::sockaddr_nl>() as u32;
            let n = libc::recvfrom(self.fd(), buf.as_mut_ptr() as *mut libc::c_void, buf.len(), 0, &mut from as *mut _ as *mut libc::sockaddr, &mut len);
            match n {
                n if n > 0 && from.nl_pid == 0 => Received::Message(&buf[..n as usize]),
                n if n > 0 => Received::Other,
                // Trop d'annonces d'un coup : certaines sont perdues, il faut tout relire
                _ if std::io::Error::last_os_error().raw_os_error() == Some(libc::ENOBUFS) => Received::Lost,
                _ => Received::Nothing,
            }
        }
    }
}

pub enum Received<'a> {
    Message(&'a [u8]),
    /// Message d'un autre programme : ignoré
    Other,
    Lost,
    Nothing,
}

const HEADER: usize = 16;
fn align(n: usize) -> usize {
    (n + 3) & !3
}
pub fn u16_at(b: &[u8], at: usize) -> u16 {
    b.get(at..at + 2).map_or(0, |v| u16::from_ne_bytes([v[0], v[1]]))
}
pub fn u32_at(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |v| u32::from_ne_bytes([v[0], v[1], v[2], v[3]]))
}

/// Attribut d'un message : longueur, type, valeur
pub fn attr(kind: u16, value: &[u8]) -> Vec<u8> {
    let mut a = Vec::with_capacity(align(4 + value.len()));
    a.extend(((4 + value.len()) as u16).to_ne_bytes());
    a.extend(kind.to_ne_bytes());
    a.extend(value);
    a.resize(align(a.len()), 0);
    a
}
/// Message « generic netlink » complet
pub fn request(family: u16, flags: u16, command: u8, attrs: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(HEADER + 4 + attrs.len());
    m.extend(((HEADER + 4 + attrs.len()) as u32).to_ne_bytes());
    m.extend(family.to_ne_bytes());
    m.extend((libc::NLM_F_REQUEST as u16 | flags).to_ne_bytes());
    m.extend(1u32.to_ne_bytes()); // numéro de la demande
    m.extend(0u32.to_ne_bytes());
    m.extend([command, 1, 0, 0]); // commande, version
    m.extend(attrs);
    m
}
/// Attributs d'un message ou d'un attribut composé : (type, valeur)
pub fn attrs(mut b: &[u8]) -> impl Iterator<Item = (u16, &[u8])> {
    std::iter::from_fn(move || {
        let len = u16_at(b, 0) as usize;
        if len < 4 || len > b.len() {
            return None;
        }
        // Les deux bits du haut sont des indications, pas le type
        let item = (u16_at(b, 2) & 0x3FFF, &b[4..len]);
        b = &b[align(len).min(b.len())..];
        Some(item)
    })
}
pub fn find(b: &[u8], kind: u16) -> Option<&[u8]> {
    attrs(b).find(|(k, _)| *k == kind).map(|(_, v)| v)
}

/// Messages contenus dans une réponse : (type, contenu)
pub fn messages(mut b: &[u8]) -> impl Iterator<Item = (u16, &[u8])> {
    std::iter::from_fn(move || {
        let len = u32_at(b, 0) as usize;
        if len < HEADER || len > b.len() {
            return None;
        }
        let item = (u16_at(b, 4), &b[HEADER..len]);
        b = &b[align(len).min(b.len())..];
        Some(item)
    })
}

/// Envoie une demande et réunit les réponses (sans l'en-tête « generic netlink »)
pub fn ask(s: &Netlink, request: &[u8], dump: bool) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    if !s.send(request) {
        return out;
    }
    let mut buf = vec![0u8; 32 * 1024];
    for _ in 0..64 {
        let Received::Message(m) = s.recv(&mut buf) else { break };
        for (kind, body) in messages(m) {
            if kind == libc::NLMSG_DONE as u16 || kind == libc::NLMSG_ERROR as u16 {
                return out;
            }
            out.push(body.get(4..).unwrap_or(&[]).to_vec());
        }
        if !dump {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributs_aller_retour() {
        let b = [attr(2, b"nl80211\0"), attr(0x8015, &attr(7, &[200])), attr(3, &7u32.to_ne_bytes())].concat();
        assert_eq!(find(&b, 2), Some(&b"nl80211\0"[..]));
        assert_eq!(find(&b, 0x15).and_then(|n| find(n, 7)), Some(&[200u8][..]), "attribut composé");
        assert_eq!(find(&b, 3).map(|v| u32_at(v, 0)), Some(7));
        assert_eq!(find(&b, 9), None);
    }

    #[test]
    fn messages_abimes_sans_danger() {
        let r = request(0x1C, 0, 5, &attr(3, &1u32.to_ne_bytes()));
        assert_eq!(messages(&r).next().map(|(k, b)| (k, b[0])), Some((0x1C, 5)));
        for bad in [&[][..], &[0; 3], &[255; 16], &r[..10], &[4, 0, 0, 0, 0, 0, 0, 0]] {
            assert_eq!(messages(bad).count(), 0);
        }
        assert_eq!(attrs(&[3, 0, 1, 0]).count(), 0);
        assert_eq!(attrs(&[200, 0, 1, 0, 9]).count(), 0);
    }
}
