# Project Launcher

[![test](https://github.com/osmantugraseker35-lab/project-launcher/actions/workflows/test.yml/badge.svg)](https://github.com/osmantugraseker35-lab/project-launcher/actions/workflows/test.yml)

A small Windows app that downloads and opens my programs from one place. Pick one in the list and press Download. What you have downloaded also opens without internet.

![Project Launcher window](docs/ekran.png)

*[Türkçe aşağıda.](#türkçe)*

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

## Türkçe

Programlarımı tek yerden indirip açan küçük Windows uygulaması. Listeden seçip İndir'e basmak yeter; inenler internet yokken de açılır.

[project-launcher.exe](https://github.com/osmantugraseker35-lab/project-launcher/releases/latest/download/project-launcher.exe) dosyasını indirip çift tıklayın, kurulum yoktur. Dosya imzasız olduğu için Windows ilk açılışta uyarır: **Ek bilgi**, sonra **Yine de çalıştır**. Microsoft Edge WebView2 gerekir, Windows 11'de hazır gelir. Her açılışta GitHub'a bir kez bağlanır.

Pencere İngilizce açılır. Sağ üstteki **Türkçe** düğmesiyle dil, yanındaki düğmeyle tema değişir; ikisi de hatırlanır.

![Atölye penceresi](docs/ekran-tr.png)

İndirilen her dosyanın boyutu ve SHA-256 özeti denetlenir, tutmazsa kullanılmaz. Dosyalar yalnızca bu hesabın GitHub sürümlerinden iner. **Kaldır** programların kayıtlarını, siz ayrıca istemedikçe silmez.

MIT
