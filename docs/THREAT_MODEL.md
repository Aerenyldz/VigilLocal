# VigilLocal Tehdit Modeli (Faz 0 + 1)

## Korunan şey
Kullanıcının kart numarası, CVV, son kullanma tarihi, T.C. kimlik numarası, banka şifresi ve SMS doğrulama kodu. Saldırgan bunları sahte bir sayfada kullanıcıya yazdırmaya çalışır.

## Saldırgan profili
SMS, WhatsApp veya e-postayla sahte link gönderen dolandırıcı. Kullandığı tipik hileler:
- Marka adını domain içinde geçirmek (`ptt-odeme-tr.xyz`)
- Harf hilesi (`g00gle`, Kiril `р`)
- Ucuz TLD'ler, link kısaltıcılar ve ücretsiz barındırma platformları
- Resmi kurumun görünüşünü kopyalamak

## Bilinen sınırlar (Faz 1)
| Sınır | Sonuç | Telafi / Plan |
|---|---|---|
| Chrome MV3 sayfa yüklenmesini bekletemez | Sahte sayfa engel ekranından önce çok kısa süre görünebilir | Kullanıcı bu sürede veri giremez; form kalkanı ikinci kilit. Faz 2 link yakalayıcı linki tarayıcıdan önce tarar |
| Daemon kapalıyken DOM skorlaması yapılmaz | Sayfa içeriğine dayalı engel kararı verilmez | WASM çekirdek URL kurallarını uygular, form kalkanı çalışmaya devam eder |
| Alan adı/etiketi tanınmayan bir kart alanı, ancak değer yazılınca (Luhn) yakalanır | Sayfanın kendi scripti tuş vuruşlarını o ana kadar okumuş olabilir | Odak anı kalkanı çoğu durumu yakalar; Faz 3 sandbox sayfayı önceden analiz eder |
| Tranco listesinde kötü niyetli domain bulunabilir | Nadiren yanlış ALLOW | Barındırma platformları ve kısaltıcılar Tranco'dan gelse bile güvenilir sayılmaz; Faz 2 imzalı kara liste güncellemesi |
| JS ile yapılan gönderim (`fetch`) `submit` olayını atlar | Gönderim anı kilidi devreye girmeyebilir | Odaklanma anı kalkanı veri girişinden önce açılır |
| Kendi tasarımı olan yepyeni bir sahte site, marka adı kullanmıyorsa URL kurallarından geçebilir | Gri bölge | Form kalkanı kart/TCKN/SMS alanlarında her güvenilmeyen sitede çalışır |

## Yerel servise yönelik saldırılar
- **Kötü niyetli bir web sitesinin `127.0.0.1:8765`'e istek atması:** Origin kontrolü yalnızca `chrome-extension://` kaynaklı isteklere izin verir.
- **DNS rebinding:** Host başlığı yalnızca `127.0.0.1:<port>` veya `localhost:<port>` olabilir.
- **Büyük gövdeyle kaynak tüketme:** 16 KB gövde sınırı ve 4096 karakter URL sınırı.
- **Değer sızdırma denemesi** (`card_value` gibi fazladan bir alan göndermek): tüm şemalar bilinmeyen alanı reddeder.

## Gizlilik
- Daemon üçüncü parti bir WHOIS, CT veya bulut servisine bağlanmaz. Çekirdek crate'inde ağ bağımlılığı olmadığını bir test doğrular.
- **Modül 3 şeffaflık notu (`/v1/check/tls`):** Yalnızca güvenilmeyen HTTPS bir sitede hassas form/kurum anahtar kelimesi tetiklendiğinde, tarayıcının zaten az önce bağlandığı hedef sitenin kendi 443 portuna yalın bir TLS el sıkışması yapılır. Hiçbir HTTP isteği, yol veya çerez gönderilmez; özel/yerel IP'ler (SSRF) engellenir; ham sertifika anında bellekten silinir. Hedef sunucu ikinci bir TLS ClientHello görebilir.
- **Modül 2 gizlilik notu (`visual_dhash`):** Görünür sekmeden alınan geçici görüntü yalnızca RAM'de `OffscreenCanvas` ile 128-bit dual dHash'e indirgenir; hemen ardından `ImageBitmap.close()` çağrılır ve piksel tamponları sıfırlanır. Görüntü hiçbir zaman diske veya dış sunucuya gönderilmez.
- URL'ler varsayılan olarak loglanmaz ve diske yazılmaz.
- Form değerleri yalnızca tarayıcıda, olay anında desen kontrolünden geçer. Hiçbir yere kaydedilmez ve hiçbir yere gönderilmez.
