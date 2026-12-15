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
`brand_hits` en fazla 20 öğe alır, her öğe en fazla 40 karakter. Yanıt `/v1/check/url` ile aynı biçimdedir.

## Karar eşikleri
Skor 0–1 arasındadır ve iki ondalığa yuvarlanır: `< 0.31` ALLOW, `0.31–0.65` WARN, `≥ 0.66` BLOCK.
Gerekçe kodlarının Türkçe metinleri `brand-vault/reason_texts_tr.json` dosyasındadır.
