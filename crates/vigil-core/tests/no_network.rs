//! Çekirdek crate'inin ağ yapabilen hiçbir bağımlılığı olmamalı (spec §6.1).
#[test]
fn core_has_no_network_dependencies() {
    let out = std::process::Command::new(env!("CARGO"))
        .args(["tree", "-p", "vigil-core", "-e", "normal", "--prefix", "none", "--offline"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo tree çalıştırılabilmeli");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let tree = String::from_utf8_lossy(&out.stdout);
    for forbidden in ["hyper ", "reqwest ", "tokio ", "ureq ", "curl ", "socket2 ", "mio ", "native-tls ", "rustls "] {
        assert!(!tree.lines().any(|l| l.starts_with(forbidden)), "yasak ağ bağımlılığı: {forbidden}\n{tree}");
    }
    assert!(tree.lines().any(|l| l.starts_with("psl ")), "beklenen bağımlılık listesi okunamadı:\n{tree}");
}
