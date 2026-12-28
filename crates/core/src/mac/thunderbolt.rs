//! Appareils Thunderbolt et USB4 : stations d'accueil, disques, écrans. Chacun contient un aiguillage, que macOS nomme.
use super::registry::Registry;

pub const SWITCH: &str = "IOThunderboltSwitch";

#[derive(Clone, Debug, Default)]
pub struct Router {
    pub maker: String,
    pub model: String,
    /// Rang dans la chaîne : 1 pour ce qui est branché directement sur le Mac
    pub depth: i64,
    /// Prise du Mac par laquelle il passe
    pub socket: Option<i64>,
}

pub fn read(r: &Registry) -> Vec<Router> {
    let mut out: Vec<Router> = r
        .all(SWITCH)
        .filter_map(|n| {
            let depth = n.props.int("Depth").unwrap_or(0);
            let route = n.props.int("Route String").unwrap_or(0);
            // L'aiguillage du Mac lui-même est au rang 0
            (depth > 0 || route != 0).then(|| Router {
                maker: n.props.text("Device Vendor Name").unwrap_or_default(),
                model: n.props.text("Device Model Name").unwrap_or_default(),
                depth: depth.max(1),
                socket: n.props.text("Socket ID").and_then(|s| s.parse().ok()).or_else(|| n.props.int("Socket ID")),
            })
        })
        .collect();
    out.sort_by_key(|x| (x.socket, x.depth));
    out
}
