# Umbra Reimagined

> **A remake of [Lucent Obsidian](https://github.com/Ayoub-Yone/Lucent-Obsidian) by [@Ayoub-Yone](https://github.com/Ayoub-Yone).**
> Umbra is built on their code. Thank you, @Ayoub-Yone, for making the original and for sharing it with everyone.
> If you like this, star [the original](https://github.com/Ayoub-Yone/Lucent-Obsidian) and [support its author on Ko-fi](https://ko-fi.com/ayoubyone).

<img src="docs/icon.png" alt="The Umbra Reimagined icon: an eclipse" width="96">

A glass bar that replaces the Windows 10 and 11 taskbar (x64), written as one native Rust program: no WebView, no browser engine.

### [Download Umbra Reimagined for Windows](https://github.com/XLDbee1212/Umbra-Reimagined/releases/latest)

1. On that page, under **Assets**, click `UmbraReimagined_<version>_x64-setup.exe`.
2. Run it. If SmartScreen warns you (the app is not signed), click **More info**, then **Run anyway**.
3. The bar appears at the bottom of the screen. Press **Ctrl + Alt + Shift + R** at any time to get the Windows taskbar back.

![The music player pulled off the bar, with live lyrics](docs/player.jpg)

## What it does

- **Music on the bar.** The bar takes the colours of the cover and moves with the sound. Pull the player off the bar to place it anywhere, stretch it, and show the synced lyrics.
- **Volume by scrolling.** Turn the wheel over an app's icon or over the music to change that app's volume only.
- **Pin by dragging.** Drag shortcuts (`.lnk` or `.url`), programs (`.exe`) or folders from the desktop or Explorer onto the bar. Release at the insertion marker to pin them. Keep the originals in place so the pins can open them.
- **File Shelf.** Drop files directly on the shelf to keep them one click away.
- **Games.** The bar hides in front of a game and gives its memory back while you play.
- **Your look.** Thirteen themes in glass, stone and plain colours, your own picture or GIF as the Start button or as an app's icon, a bar on any edge and on every screen.
- **Your config in one file.** Export everything you set up (settings, pins, widgets, pictures, saved looks) and import it on another PC, or give it to a friend: Settings, General, Config. Accounts, sign-ins, notes and places are never in the file.
- Pinned and open apps, search, calendar, weather, prayer times, system stats, clipboard history and the other widgets of Lucent Obsidian.

![The themes of Umbra Reimagined](docs/themes.jpg)

## Coming from Lucent Obsidian

Run the installer above. On its first start Umbra copies your settings, pinned apps, widgets and pictures from Lucent Obsidian. Lucent Obsidian stays installed and its data in `%APPDATA%\lucent-obsidian` is not changed, so you can go back at any time. Only one of the two can run at once.

**Tray icons.** Drag an icon from Hidden icons to a gap between apps. A check mark shows where you can pin it. Press Esc or release away from the bar to cancel. Right-click a pinned icon to open its menu or remove it. Umbra remembers its position while the app is closed.

## Good to know

- Windows 10 or 11, 64-bit. Live glass needs Windows 10 version 2004 or later; older builds keep a frosted surface.
- **Ctrl + Alt + Shift + R** gives the Windows taskbar back at any time.
- Updates: the app checks this repository's releases and installs one only when you ask for it. Each update is checked against a SHA-256 hash and a signature before it runs.
- No telemetry. Your data stays in `%APPDATA%\umbra-reimagined`.
- Lyrics are off by default: turning them on sends the title of the song that plays to [lrclib.net](https://lrclib.net).
- 17 languages, Arabic, Persian and Hebrew right to left.

## Verify the download

Each release's notes give the SHA-256 hash of the installer. To compare:

```powershell
Get-FileHash .\UmbraReimagined_*_x64-setup.exe -Algorithm SHA256
```

## Build from source

Requirements: Windows 10 or 11 x64, Rust stable (MSVC), NSIS 3 for the installer.

```powershell
cargo test --workspace
cargo run --release -p lucent-app
powershell -ExecutionPolicy Bypass -File scripts\build-release.ps1
```

The build goes to `C:\BuildCache\lucent-optimized` (see `.cargo/config.toml`).

## Antivirus transparency

An unsigned installer is sometimes flagged by one or two antivirus heuristics. These are the sensitive system APIs the app uses, and why:

| API | Why |
|---|---|
| DXGI desktop duplication, `WDA_EXCLUDEFROMCAPTURE` | The glass shows what is behind the bar. Frames stay in memory, never saved or sent. |
| `SetWinEventHook` | Know which window comes to the front, to hide the bar in front of a fullscreen game. |
| `SetWindowsHookEx` (mouse, keyboard) | The window animation on Minimize, the Windows key and Alt+Tab. Keys are never recorded. |
| `SendInput` | Paste a clipboard item, media keys, the Windows key. |
| `AddClipboardFormatListener` | Clipboard history. Copies from password managers are ignored. |

The app never reads or writes another program's memory and injects no code.

## Contributors

Umbra Reimagined is maintained by [XLDbee1212](https://github.com/XLDbee1212). The code it is built on came from [Ayoub-Yone](https://github.com/Ayoub-Yone) and from these people, through pull requests to Lucent Obsidian:

[levox00](https://github.com/levox00) · [Torfiy](https://github.com/Torfiy) · [74benet](https://github.com/74benet) · [xzcrpw](https://github.com/xzcrpw) · [Rutra09](https://github.com/Rutra09) · [gomeslxy](https://github.com/gomeslxy) · [QJChen-CN](https://github.com/QJChen-CN) · [enwying](https://github.com/enwying)

## Thanks

To [@Ayoub-Yone](https://github.com/Ayoub-Yone) for Lucent Obsidian, and to everyone who reported bugs and tested fixes there:

[antocaffa](https://github.com/antocaffa) · [Danat3](https://github.com/Danat3) · [danielc1304](https://github.com/danielc1304) · [DejaVuDarren](https://github.com/DejaVuDarren) · [dxrksin](https://github.com/dxrksin) · [F1nty-tech](https://github.com/F1nty-tech) · [gethetheh](https://github.com/gethetheh) · [IMMENSE-BUILDER](https://github.com/IMMENSE-BUILDER) · [Itsdawid14](https://github.com/Itsdawid14) · [knmaomao](https://github.com/knmaomao) · [Mete682](https://github.com/Mete682) · [mitoisgrowing](https://github.com/mitoisgrowing) · [ppholl](https://github.com/ppholl) · [SifouByte](https://github.com/SifouByte) · [tideter](https://github.com/tideter) · [TotallyNotSeif](https://github.com/TotallyNotSeif) · [worldwide22](https://github.com/worldwide22) · [xoteqh](https://github.com/xoteqh) · [zoyadzaka](https://github.com/zoyadzaka)

## License

[MIT](LICENSE), like Lucent Obsidian. See [CREDITS.md](CREDITS.md).
