# VigilLocal Mimarisi (Faz 0 + 1)

```
            ┌─────────────────────── brand-vault/*.json (derleme anında gömülü) ───────────────────────┐
            ▼                                                                                          ▼
   crates/vigil-core  (saf Rust: ağ yok, dosya yok)                                         crates/vigil-wasm
   ├─ vault        marka/domain kasası                                                      (aynı çekirdek, WebAssembly)
   ├─ url_parse    WHATWG URL + PSL                                                                    │
   ├─ allowlist    resmi/güvenilir domain kısayolu                                                     │
   ├─ lexical      marka taklidi, harf hilesi, yapısal sinyaller                                       │
   ├─ dom_rules    hassas form sinyalleri                                                              │
   └─ scoring      0–1 skor + reasons[]                                                                │
            │                                                                                          │
            ▼                                                                                          ▼
   crates/vigil-daemon (axum, 127.0.0.1:8765)  ◄── HTTP (yalnızca eklenti origin'i) ──  extension/ (Chrome/Edge MV3)
   ├─ Host/Origin koruması, 16 KB sınırı                                                ├─ background.ts: gezinme kontrolü
   ├─ TTL önbellek (bellekte)                                                           │   daemon → yoksa WASM çekirdek
   └─ Tranco 100K (diskten, isteğe bağlı)                                               ├─ content.ts: canlı form kalkanı (TS)
                                                                                        └─ blocked.html / sarı şerit / popup
```

## Veri akışı
1. Kullanıcı bir linke gider. `background.ts` gezinmeyi yakalar ve sırayla şunlara bakar: istisna → geçiş izni → önbellek → daemon (300 ms) → WASM çekirdek.
2. BLOCK gelirse sekme `blocked.html?id=…` adresine çevrilir. WARN gelirse sayfada sarı şerit gösterilir ve hassas form gönderimi kilitlenir.
3. `content.ts` sayfadaki hassas alanları sınıflar. Güvenilmeyen domainde kart, CVV, SKT, TCKN veya SMS kodu alanına odaklanıldığında kırmızı kalkan açılır. Şifre alanında kalkan yalnızca iki durumda açılır: sayfa bir marka gibi görünüyorsa ya da adres şüpheliyse.
4. Sayfadaki evet/hayır sinyalleri (değerler değil) daemon'a gider ve sayfanın bütünü hakkında karar alınır.

## Neden tek Rust çekirdek?
Aynı kurallar PC servisi, tarayıcı eklentisi ve ileride Android/iOS (uniffi) tarafından kullanılacak. Tek kopya, kuralların platformlar arasında kaymasını önler. Sonraki fazlar: [ROADMAP.md](ROADMAP.md).
