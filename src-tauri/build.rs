fn main() {
    // Bibliothèques nécessaires au démarrage (dxva2, wlanapi, iphlpapi…) : prises dans le dossier de Windows uniquement
    // (LOAD_LIBRARY_SEARCH_SYSTEM32), jamais à côté du programme, où une fausse pourrait avoir été déposée
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
    tauri_build::build()
}
