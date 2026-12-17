//! Kalkan tüneli: bilgisayardaki her programın DNS sorusu önce buradan geçer.
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::sync::broadcast;
use vigil_core::Vault;
use vigil_daemon::dnsshield::{self, decide, nxdomain, parse_query, Decision, ShieldConfig, HEALTH_NAME};
use vigil_daemon::events::{CheckKind, EngineEvent};

fn query(id: u16, name: &str, qtype: u16) -> Vec<u8> {
    let mut q = vec![(id >> 8) as u8, id as u8, 0x01, 0x00, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in name.split('.') {
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.push(0);
    q.extend_from_slice(&qtype.to_be_bytes());
    q.extend_from_slice(&1u16.to_be_bytes());
    q
}

#[test]
fn parses_query_name_and_type() {
    let q = parse_query(&query(0xBEEF, "PTT-Odeme-TR.xyz", 1)).unwrap();
    assert_eq!(q.id, 0xBEEF);
    assert_eq!(q.name, "ptt-odeme-tr.xyz");
    assert_eq!(q.qtype, 1);
    assert!(parse_query(&[1, 2, 3]).is_none());
}

#[test]
fn nxdomain_keeps_id_and_question() {
    let req = query(0x1234, "ptt-odeme-tr.xyz", 28);
    let resp = nxdomain(&req).unwrap();
    assert_eq!(&resp[0..2], &[0x12, 0x34]);
    assert_eq!(resp[2] & 0x80, 0x80, "yanıt bayrağı");
    assert_eq!(resp[3] & 0x0F, 3, "NXDOMAIN");
    assert_eq!(&resp[4..6], &[0, 1]);
    assert_eq!(&resp[6..12], &[0, 0, 0, 0, 0, 0]);
    assert_eq!(&resp[12..], &req[12..]);
}

#[test]
fn decides_block_forward_and_health() {
    let v = Vault::embedded();
    let none = HashSet::new();
    assert!(matches!(decide("ptt-odeme-tr.xyz", v, &none), Decision::Block(_)));
    assert!(matches!(decide("www.google.com", v, &none), Decision::Forward));
    assert!(matches!(decide(HEALTH_NAME, v, &none), Decision::Health));
    for local in ["localhost", "yazici.local", "1.1.168.192.in-addr.arpa", "pc.tailnet-x.ts.net", "router"] {
        assert!(matches!(decide(local, v, &none), Decision::Forward), "{local}");
    }
    let trusted: HashSet<String> = ["ptt-odeme-tr.xyz".to_string()].into();
    assert!(matches!(decide("ptt-odeme-tr.xyz", v, &trusted), Decision::Forward), "kullanıcı istisnası");
}

async fn fake_upstream() -> SocketAddr {
    let sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let addr = sock.local_addr().unwrap();
    tokio::spawn(async move {
        let mut buf = [0u8; 512];
        loop {
            let (n, from) = sock.recv_from(&mut buf).await.unwrap();
            let mut resp = buf[..n].to_vec();
            resp[2] |= 0x80; // yanıt
            resp[7] = 9; // "upstream'den geldi" işareti (ANCOUNT alt baytı)
            sock.send_to(&resp, from).await.unwrap();
        }
    });
    addr
}

#[tokio::test]
async fn end_to_end_blocks_phishing_and_forwards_the_rest() {
    let upstream = fake_upstream().await;
    let (tx, mut rx) = broadcast::channel(16);
    let cfg = ShieldConfig {
        bind: "127.0.0.1:0".parse().unwrap(),
        upstreams: Arc::new(move || vec![upstream]),
        vault: Arc::new(Vault::embedded().clone()),
        events: Some(tx),
        exceptions: Arc::new(RwLock::new(HashSet::new())),
    };
    let handle = dnsshield::serve(cfg).await.unwrap();
    let shield_addr = handle.addr;
    let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mut buf = [0u8; 512];

    client.send_to(&query(1, "ptt-odeme-tr.xyz", 1), shield_addr).await.unwrap();
    let (n, _) = tokio::time::timeout(Duration::from_secs(3), client.recv_from(&mut buf)).await.unwrap().unwrap();
    assert_eq!(buf[3] & 0x0F, 3, "sahte site NXDOMAIN almalı");
    assert_eq!(buf[7], 0, "upstream'e gitmemeli");
    let _ = n;
    match rx.try_recv().unwrap() {
        EngineEvent::Threat(t) => {
            assert_eq!(t.kind, CheckKind::Dns);
            assert_eq!(t.host, "ptt-odeme-tr.xyz");
        }
        other => panic!("{other:?}"),
    }

    client.send_to(&query(2, "www.google.com", 1), shield_addr).await.unwrap();
    let _ = tokio::time::timeout(Duration::from_secs(3), client.recv_from(&mut buf)).await.unwrap().unwrap();
    assert_eq!(&buf[0..2], &[0, 2]);
    assert_eq!(buf[7], 9, "güvenli site upstream'e iletilmeli");
    assert!(rx.try_recv().is_err(), "güvenli sitede olay yok");
    use std::sync::atomic::Ordering;
    assert_eq!(handle.stats.queries.load(Ordering::Relaxed), 2);
    assert_eq!(handle.stats.blocked.load(Ordering::Relaxed), 1);
}

#[tokio::test]
async fn trusting_a_domain_later_overrides_the_cached_block() {
    let upstream = fake_upstream().await;
    let exceptions = Arc::new(RwLock::new(HashSet::new()));
    let cfg = ShieldConfig {
        bind: "127.0.0.1:0".parse().unwrap(),
        upstreams: Arc::new(move || vec![upstream]),
        vault: Arc::new(Vault::embedded().clone()),
        events: None,
        exceptions: Arc::clone(&exceptions),
    };
    let addr = dnsshield::serve(cfg).await.unwrap().addr;
    let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mut buf = [0u8; 512];
    client.send_to(&query(1, "ptt-odeme-tr.xyz", 1), addr).await.unwrap();
    tokio::time::timeout(Duration::from_secs(3), client.recv_from(&mut buf)).await.unwrap().unwrap();
    assert_eq!(buf[3] & 0x0F, 3);
    exceptions.write().unwrap().insert("ptt-odeme-tr.xyz".to_string());
    client.send_to(&query(2, "ptt-odeme-tr.xyz", 1), addr).await.unwrap();
    tokio::time::timeout(Duration::from_secs(3), client.recv_from(&mut buf)).await.unwrap().unwrap();
    assert_eq!(buf[7], 9, "güvenilen site artık iletilmeli");
}

#[tokio::test]
async fn tcp_queries_are_shielded_too() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let upstream = fake_upstream().await;
    let cfg = ShieldConfig {
        bind: "127.0.0.1:0".parse().unwrap(),
        upstreams: Arc::new(move || vec![upstream]),
        vault: Arc::new(Vault::embedded().clone()),
        events: None,
        exceptions: Arc::new(RwLock::new(HashSet::new())),
    };
    let addr = dnsshield::serve(cfg).await.unwrap().addr;
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    let q = query(7, "ptt-odeme-tr.xyz", 1);
    s.write_all(&(q.len() as u16).to_be_bytes()).await.unwrap();
    s.write_all(&q).await.unwrap();
    let len = s.read_u16().await.unwrap() as usize;
    let mut resp = vec![0u8; len];
    s.read_exact(&mut resp).await.unwrap();
    assert_eq!(resp[3] & 0x0F, 3);
}

#[tokio::test]
async fn health_probe_returns_sentinel_ip_not_nxdomain() {
    let upstream = fake_upstream().await;
    let cfg = ShieldConfig {
        bind: "127.0.0.1:0".parse().unwrap(),
        upstreams: Arc::new(move || vec![upstream]),
        vault: Arc::new(Vault::embedded().clone()),
        events: None,
        exceptions: Arc::new(RwLock::new(HashSet::new())),
    };
    let addr = dnsshield::serve(cfg).await.unwrap().addr;
    let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mut buf = [0u8; 512];
    client.send_to(&query(0x564C, HEALTH_NAME, 1), addr).await.unwrap();
    let (n, _) = tokio::time::timeout(Duration::from_secs(3), client.recv_from(&mut buf)).await.unwrap().unwrap();
    assert_eq!(&buf[0..2], &[0x56, 0x4C]);
    assert_eq!(buf[3] & 0x0F, 0, "sağlık yoklaması NOERROR dönmeli (Google DoH NXDOMAIN ile karışmasın)");
    assert_eq!(u16::from_be_bytes([buf[6], buf[7]]), 1, "ANCOUNT=1 olmalı");
    assert_eq!(&buf[n - 4..n], &[127, 0, 0, 2], "yanıt 127.0.0.2 olmalı");
}

#[tokio::test]
async fn udp_forward_overload_returns_servfail_instead_of_exhausting_ports() {
    // Hiç yanıt vermeyen bir upstream: aşırı eşzamanlı sorgu geldiğinde port tüketmek yerine SERVFAIL dönmeli.
    let blackhole = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let bh_addr = blackhole.local_addr().unwrap();
    let cfg = ShieldConfig {
        bind: "127.0.0.1:0".parse().unwrap(),
        upstreams: Arc::new(move || vec![bh_addr]),
        vault: Arc::new(Vault::embedded().clone()),
        events: None,
        exceptions: Arc::new(RwLock::new(HashSet::new())),
    };
    let addr = dnsshield::serve(cfg).await.unwrap().addr;
    let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let total = dnsshield::MAX_IN_FLIGHT_UDP + 20;
    for i in 0..total {
        client.send_to(&query(i as u16, &format!("ornek-{i}.com"), 1), addr).await.unwrap();
    }
    let mut servfails = 0usize;
    let mut buf = [0u8; 512];
    for _ in 0..20 {
        if let Ok(Ok((n, _))) = tokio::time::timeout(Duration::from_millis(500), client.recv_from(&mut buf)).await {
            if n >= 12 && (buf[3] & 0x0F) == 2 {
                servfails += 1;
            }
        } else {
            break;
        }
    }
    assert!(servfails >= 1, "eşzamanlı limit aşılınca en az bir SERVFAIL hemen dönmeliydi");
}
