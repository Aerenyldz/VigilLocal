# VigilLocal Yerel Motor API'si (v1)

Adres: `http://127.0.0.1:8765` (yalnızca bu bilgisayar). Port `VIGIL_PORT` ile değişebilir, adres değişemez.

## Erişim kuralları
| Kural | Ayrıntı | Hata |
|---|---|---|
| Host başlığı | Yalnızca `127.0.0.1:<port>` veya `localhost:<port>` (DNS rebinding önlemi) | 403 |
| Origin (`/v1/*`) | Yalnızca `chrome-extension://<32 harf a-p>`. `VIGIL_ALLOWED_EXTENSION_IDS` doluysa yalnızca listedeki ID'ler. Geliştirme için `VIGIL_DEV_ALLOW_NO_ORIGIN=1` | 403 |
| Gövde boyutu | En fazla 16 KB | 413 |
| URL | En fazla 4096 karakter, yalnızca http/https | 422 |
| Fazladan alan | Tüm istek gövdeleri bilinmeyen alanı reddeder (değer sızdırma önlemi) | 422 |

## `GET /health`
```json
{"status":"ok","version":"0.1.0","rules_version":"a1b2c3d4e5f6","mode":"heuristic","tranco_loaded":false}
```

## `POST /v1/check/url`
İstek:
```json
{"url":"https://ptt-odeme-tr.xyz/borc","source":"navigation"}
```
`source`: `navigation` | `redirect` | `manual` (isteğe bağlı).

Yanıt:
```json
{
  "verdict":"BLOCK","score":0.69,
  "reasons":["BRAND_IMPERSONATION:ptt","SUSPICIOUS_TLD:.xyz","SCAM_KEYWORD:odeme"],
  "host":"ptt-odeme-tr.xyz","registrable_domain":"ptt-odeme-tr.xyz","matched_brand":"ptt",
  "rules_version":"a1b2c3d4e5f6","latency_ms":0.21
}
```

## `POST /v1/check/dom`
İstek yalnızca evet/hayır bayrakları ve marka id'leri taşır. Alan **değerleri asla gönderilmez**:
```json
{
  "url":"https://ziraat-giris.xyz/",
  "signals":{
    "has_card_field":false,"has_cvv_field":false,"has_expiry_field":false,"has_tckn_field":true,
    "has_sms_code_field":false,"has_password_field":true,"form_action_external":false,"is_https":true,
    "brand_hits":["ziraat"]
  }
}
```
`brand_hits` en fazla 20 öğe alır, her öğe en fazla 40 karakter. Yanıt `/v1/check/url` ile aynı biçimdedir. İsteğe bağlı alanlar: `has_text_input`, `scam_phrases`, `exfil_known_endpoint` (≤ 120 karakter), `exfil_cross_domain_target` (≤ 120 karakter), `exfil_sensitive_payload` (bool), `visual_dhash` (tam 32 hex karakter).

## `POST /v1/check/exfil`
Arka plan `fetch` / `XMLHttpRequest` / `sendBeacon` / `form.submit` hedeflerini analiz eder. Gövde/form değeri **asla** gönderilmez:
```json
{
  "page_url":"https://kucukdukkan-ornek.com/odeme",
  "target_url":"https://api.telegram.org/bot.../sendMessage",
  "method":"POST",
  "has_sensitive_payload":true,
  "page_has_sensitive_form":true
}
```

## `POST /v1/check/tls`
İstek gövdesi `/v1/check/dom` ile aynıdır. Güvenilmeyen HTTPS sitelerde hedef sunucunun 443 portuna yalın TLS el sıkışması (HTTP/çerez/yol gönderilmeden) yaparak `notBefore`, `issuer` ve doğrulama durumunu okur; özel/yerel IP'leri (SSRF) reddeder. Sonuçlar 6 saat RAM önbellekte tutulur. `/v1/check/dom` önbellekte kayıt varsa ağ beklemeden aynı sinyali anında ekler.

## Karar eşikleri
Skor 0–1 arasındadır ve iki ondalığa yuvarlanır: `< 0.31` ALLOW, `0.31–0.65` WARN, `≥ 0.66` BLOCK.
Gerekçe kodlarının Türkçe metinleri `brand-vault/reason_texts_tr.json` dosyasındadır.
