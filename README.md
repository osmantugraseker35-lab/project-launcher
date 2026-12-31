# Project Launcher

A small Windows app that downloads and opens my programs from one place.

**[Download for Windows](https://github.com/osmantugraseker35-lab/project-launcher/releases/latest/download/project-launcher.exe)**

English · [Türkçe](#türkçe-atölye)

![Project Launcher](docs/ekran.png)

[![test](https://github.com/osmantugraseker35-lab/project-launcher/actions/workflows/test.yml/badge.svg)](https://github.com/osmantugraseker35-lab/project-launcher/actions/workflows/test.yml)

Pick a program in the list and press Download. What you have downloaded also opens without internet. In Turkish the app is called Atölye.

## Install

Download [project-launcher.exe](https://github.com/osmantugraseker35-lab/project-launcher/releases/latest/download/project-launcher.exe) and double-click it. There is no setup.

- The file is unsigned, so Windows says "Windows protected your PC" on first run. Press **More info**, then **Run anyway**.
- It needs Microsoft Edge WebView2, which Windows 11 already has.
- It contacts GitHub once each time you open it, to read the program list, new versions and its own update.

## How it works

The window opens in English. The buttons at the top right switch between English and Turkish and between light and dark, and both choices are remembered.

Every downloaded file is checked against its size and SHA-256 and is not used if they differ. Files come only from this account's GitHub releases. Programs are kept in `%LOCALAPPDATA%\osmantugraseker35-lab\atolye`. **Remove** keeps the work you saved unless you also ask to delete it.

Programs installed under their old names are still recognised, and **Update** moves them to the new file. Webhook Delivery versions before 0.4 are only a server, so they open in demo mode (`kanca --dene`).

## Adding a project

Add a row to `projeler.json` and push. The `katalog` workflow publishes the list, so the launcher does not need to be rebuilt. A project with no release does not show up.

The file named in `surum.json` must be `<depo>.exe` or `<repo>.exe`. If the release has no `surum.json`, put the file to download in `dosya`; its digest is taken from GitHub. The list is refreshed every hour, or by hand with `gh workflow run katalog`.

`depo` is the permanent identity of a program (install folder, exe name). If the repository is renamed, only `repo` changes.

## Build

```sh
cargo test
cargo build --release
```

Pushing a `v*` tag publishes `project-launcher.exe` and `surum.json`.

## License

[MIT](LICENSE)

---

# Türkçe: Atölye

Programlarımı tek yerden indirip açan küçük Windows uygulaması.

**[Windows için indir](https://github.com/osmantugraseker35-lab/project-launcher/releases/latest/download/project-launcher.exe)**

[English](#project-launcher) · Türkçe

![Project Launcher, Türkçe arayüz](docs/ekran-tr.png)

Listeden bir program seçip İndir'e basmak yeter; inenler internet yokken de açılır.

## Kurulum

[project-launcher.exe](https://github.com/osmantugraseker35-lab/project-launcher/releases/latest/download/project-launcher.exe) dosyasını indirip çift tıkla, kurulum yoktur.

- Dosya imzasız olduğu için Windows ilk açılışta uyarır: **Ek bilgi**, sonra **Yine de çalıştır**.
- Microsoft Edge WebView2 gerekir, Windows 11'de hazır gelir.
- Her açılışta program listesi, yeni sürümler ve kendi güncellemesi için GitHub'a bir kez bağlanır.

## Nasıl çalışır

Pencere İngilizce açılır. Sağ üstteki düğmelerle dil ve tema değişir, ikisi de hatırlanır.

İndirilen her dosyanın boyutu ve SHA-256 özeti denetlenir, tutmazsa kullanılmaz. Dosyalar yalnızca bu hesabın GitHub sürümlerinden iner. Programlar `%LOCALAPPDATA%\osmantugraseker35-lab\atolye` altında durur. **Kaldır**, siz ayrıca istemedikçe kayıtlarınızı silmez.

Eski adlarıyla kurulan programlar yine tanınır, **Güncelle** onları yeni dosyaya taşır. Webhook Delivery'nin 0.4'ten önceki sürümleri yalnızca sunucudur, bu yüzden deneme kipinde (`kanca --dene`) açılır.

## Proje ekleme

`projeler.json` dosyasına bir satır ekleyip gönder. `katalog` iş akışı listeyi yayımlar, uygulamayı yeniden derlemek gerekmez. Sürümü olmayan proje görünmez.

`surum.json` içinde adı geçen dosya `<depo>.exe` ya da `<repo>.exe` olmalı. Sürümde `surum.json` yoksa indirilecek dosyayı `dosya` alanına yaz; özeti GitHub'dan alınır. Liste saatte bir yenilenir, elle `gh workflow run katalog` ile de yenilenir.

`depo` bir programın kalıcı kimliğidir (kurulum klasörü, exe adı). Depo adı değişirse yalnızca `repo` değişir.

## Derleme

```sh
cargo test
cargo build --release
```

`v*` etiketi gönderince `project-launcher.exe` ve `surum.json` yayımlanır.

## Lisans

[MIT](LICENSE)
