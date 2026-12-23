/// Bibliothèques de Windows chargées seulement au premier usage, donc une fois `os::system_libraries_only()` passé.
/// Au démarrage, Windows ne protège que les plus courantes (« KnownDLLs »). Les autres ont beau être prises dans son
/// dossier, celles dont elles ont elles-mêmes besoin (`MobileNetworking.dll`…) sont d'abord cherchées à côté du programme.
/// `tools/check-portable.ps1` échoue si une dépendance en ajoute une nouvelle.
const ON_FIRST_USE: [&str; 9] = ["bcryptprimitives", "cfgmgr32", "comctl32", "dwmapi", "dxva2", "iphlpapi", "msimg32", "powrprof", "wlanapi"];

fn main() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        for dll in ON_FIRST_USE {
            println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{dll}.dll");
        }
        println!("cargo:rustc-link-arg-bins=delayimp.lib");
        // Celles qui restent nécessaires au démarrage : prises dans le dossier de Windows (LOAD_LIBRARY_SEARCH_SYSTEM32),
        // jamais à côté du programme, où une fausse pourrait avoir été déposée
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    tauri_build::build()
}
