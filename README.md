# Atölye

[![test](https://github.com/osmantugraseker35-lab/atolye/actions/workflows/test.yml/badge.svg)](https://github.com/osmantugraseker35-lab/atolye/actions/workflows/test.yml)

Programlarımı tek yerden indirip açan küçük Windows uygulaması. Listeden seçip İndir'e basmak yeter; inenler internet yokken de açılır.

![Atölye penceresi](docs/ekran.png)

*[English summary below.](#english)*

## Kurulum

[atolye.exe](https://github.com/osmantugraseker35-lab/atolye/releases/latest/download/atolye.exe) dosyasını indirip çift tıklayın. Kurulum yoktur.

- Dosya imzasız olduğu için Windows ilk açılışta "Windows kişisel bilgisayarınızı korudu" diye uyarır. **Ek bilgi**, sonra **Yine de çalıştır** deyin.
- Microsoft Edge WebView2 gerekir. Windows 11'de hazır gelir.
- Atölye her açılışta GitHub'a bir kez bağlanır: proje listesini, yeni sürümleri ve kendi güncellemesini sorar. Açık kaldığı sürede yeniden sormaz.

## Nasıl çalışır

Sağ üstteki düğme açık ve koyu tema arasında geçer; seçmezseniz Windows ayarına uyulur.

İndirilen her dosyanın boyutu ve SHA-256 özeti denetlenir, tutmazsa kullanılmaz. Dosyalar yalnızca bu hesabın GitHub sürümlerinden iner. Programlar `%LOCALAPPDATA%\osmantugraseker35-lab\atolye` altında durur. **Kaldır** programların kayıtlarını, siz ayrıca istemedikçe silmez.

Kanca'nın 0.4'ten önceki sürümleri yalnızca sunucu olduğu için deneme kipinde (`kanca --dene`) açılır.

## Listeye proje eklemek

`projeler.json` dosyasına bir satır ekleyip gönderin. `katalog` iş akışı listeyi yayımlar, başlatıcıyı yeniden derlemek gerekmez. Sürümü olmayan proje listede görünmez.

Projenin sürümünde `surum.json` yoksa indirilecek dosyanın adını `dosya` alanına yazın; özet GitHub'dan alınır. Liste saat başı yenilenir; elle de çalıştırılabilir (`gh workflow run katalog`).

## Derleme

```sh
cargo test
cargo build --release
```

`v*` etiketi gönderilince `atolye.exe` ve `surum.json` yayımlanır.

## English

A small Windows launcher that downloads, opens, updates and removes my projects. Downloads come only from this account's GitHub releases and are checked against size and SHA-256. The executable is unsigned, so Windows warns on first run. It contacts GitHub once at startup to check for updates.

MIT
