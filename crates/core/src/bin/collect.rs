//! `rustports-collect` : affiche l'instantané du PC en JSON (diagnostic, comparaison, mesure de vitesse).
//!   rustports-collect            instantané enrichi (prises, conseils), en JSON
//!   rustports-collect --raw      sortie brute du collecteur
//!   rustports-collect --bench N  durée de N collectes (médiane, en millisecondes)
//!   rustports-collect --watch    une ligne par changement signalé par le système (contrôles automatiques)
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--bench") {
        let n: usize = args.get(i + 1).and_then(|v| v.parse().ok()).unwrap_or(20);
        let mut c = rustports_core::collect::Collector::new();
        let mut times = Vec::new();
        for _ in 0..n.max(1) {
            let t = std::time::Instant::now();
            let s = c.collect();
            times.push(t.elapsed().as_secs_f64() * 1000.0);
            std::hint::black_box(s);
        }
        times.sort_by(|a, b| a.total_cmp(b));
        println!("collectes: {}  médiane: {:.1} ms  min: {:.1} ms  max: {:.1} ms", times.len(), times[times.len() / 2], times[0], times[times.len() - 1]);
        return;
    }
    if args.iter().any(|a| a == "--watch") {
        let (tx, rx) = std::sync::mpsc::channel();
        rustports_core::watch::start(move |c| {
            let _ = tx.send(c);
        });
        for c in rx {
            println!("{c:?}");
        }
        return;
    }
    let mut s = rustports_core::collect::Collector::new().collect();
    if !args.iter().any(|a| a == "--raw") {
        rustports_core::ports::enrich(&mut s);
    }
    println!("{}", serde_json::to_string_pretty(&s).unwrap());
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn main() {
    eprintln!("rustports-collect ne fonctionne que sous Windows, Linux et macOS.");
    std::process::exit(2);
}
