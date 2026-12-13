<p align="center">
  <img src="docs/dial.svg" width="100%" alt="Internet Radio Desktop — a Windows x64 radio player built with Rust">
</p>

<p align="center">
  <a href="https://github.com/bboyJohnn/InternetRadio-Desktop/releases/latest/download/InternetRadio-Portable-Windows-x64.zip"><img src="docs/download.svg" width="330" alt="Download the portable ZIP for Windows x64"></a>
</p>

<p align="center">
  <a href="https://github.com/bboyJohnn/InternetRadio-Desktop/releases/latest">Release notes &amp; SHA-256</a> &nbsp; · &nbsp;
  <a href="#build-from-source">Build from source</a> &nbsp; · &nbsp;
  <a href="README.ru.md">По-русски</a>
</p>

**Start with jazz in Paris. End up at an electronic set in Tokyo.** Search by country, genre or language, save the stations you want to hear again, and let *My Wave* choose where to go next.

The player comes with **146 stations** and searches the wider [Radio Browser](https://www.radio-browser.info/) directory. It builds recommendations locally from your favorites and listening history. You don't need an account.

![The home screen with My Wave, station artwork, genre shortcuts and the player dock](docs/home.png)

## First broadcast

1. **Unzip** the [portable edition](https://github.com/bboyJohnn/InternetRadio-Desktop/releases/latest/download/InternetRadio-Portable-Windows-x64.zip) into a folder you can write to. Keep the files together and launch `InternetRadio.exe`. Windows x64 and an internet connection are required.
2. **Press play** on the white **Слушать** button to start *My Wave*. Or press <kbd>Ctrl</kbd> + <kbd>K</kbd> and enter a station name.
3. **Keep a discovery.** Press <kbd>Ctrl</kbd> + <kbd>D</kbd> to favorite the current station. Drag its card onto a folder in the sidebar to organize it.

> [!NOTE]
> The app interface is in Russian. The labels below match what you'll see on screen. The portable ZIP includes the player and its artwork, so you can listen without installing Rust.

## Three ways to tune in

| What you want to hear | Where to start |
| --- | --- |
| **A change of scenery every 15 minutes** | Open **Моя волна → Настроить**. Pick a mood and a genre, then choose **Каждые 15 минут**. The player can rotate through up to 28 stations. |
| **The local sound of another country** | Open **Страны** or use the sliders in the search bar. Combine a country code such as `BR` with a language, a genre, a codec or a bitrate range. |
| **That one station you bookmarked years ago** | Go to **Мои станции → Добавить станцию** and paste its HTTP or HTTPS stream URL. For a whole playlist, use **Избранное → Импорт**. |

Scroll down the home screen for picks that change with the time of day. **Обновить** refreshes your personal selection. Click a station name in the bottom bar to open the full player with a live spectrum.

<table>
  <tr>
    <td width="50%"><img src="docs/style.png" alt="Theme panel with four scenes and wave color controls"></td>
    <td width="50%"><img src="docs/eq.png" alt="Six-band equalizer with frequency controls from 60 Hz to 12 kHz"></td>
  </tr>
  <tr>
    <td valign="top"><strong>Set the scene</strong><br>Open <strong>Оформление</strong> with the palette icon. Pick neon, northern lights, a Tokyo evening or sunset. Tune the wave color and motion. Save with <strong>Готово</strong>.</td>
    <td valign="top"><strong>Shape the sound</strong><br>Start with a jazz, rock or electronic preset, then adjust six EQ bands. The moon icon sets a sleep timer that fades the audio over the last 20 seconds.</td>
  </tr>
</table>

## A little radio on top of everything

<p align="center">
  <img src="docs/mini.png" width="460" alt="The floating mini-player showing Radio Paradise, playback and volume controls">
</p>

Press <kbd>Ctrl</kbd> + <kbd>M</kbd> for the always-on-top mini-player. The monitor icon sends the main window to the system tray. Click the radio icon in the tray to bring it back.

| Keys | Action | Keys | Action |
| --- | --- | --- | --- |
| `Space` | Play or pause | `Ctrl K` | Search stations |
| `Ctrl ←` / `Ctrl →` | Previous or next station | `Ctrl D` | Toggle favorite |
| `↑` / `↓` | Change volume | `M` | Mute or unmute |
| `Alt ←` / `Alt →` | Back or forward | `Esc` | Dismiss a dialog or leave the player |

## Take your library with you

**Portable mode** keeps favorites, history and settings in `Data\library.json` beside the executable. Leave `portable.flag` next to `InternetRadio.exe`. Close the app, including its tray icon, before copying the folder to another drive. When updating, keep `Data` and replace the program files.

**Running from source** uses `%APPDATA%\Internet Radio Rust\library.json` by default. On first run it can copy an earlier Internet Radio profile. The portable edition starts with a separate library.

<details>
<summary><strong>Playlists, supported streams and troubleshooting</strong></summary>

- Import M3U, M3U8 station lists, PLS, TXT or JSON files up to 5 MB. Export M3U for other players, or JSON to preserve folders. Neither export includes your history or settings.
- Direct MP3 and AAC streams, M3U and PLS links, and unencrypted HLS with MP3, AAC or MPEG-TS segments are supported. Encrypted HLS and fragmented MP4 segments are unsupported.
- Pause disconnects from a live stream. Play reconnects to the broadcast in progress. Station availability, artwork and track titles depend on each broadcaster.
- If a station is silent, try another station, check the volume and confirm your network connection. If settings won't save, move the entire portable folder to a writable location.
- To verify the ZIP, run `Get-FileHash .\InternetRadio-Portable-Windows-x64.zip -Algorithm SHA256` in PowerShell and compare the result with `SHA256SUMS.txt` on the same release.

</details>

## Build from source

Use Windows x64, stable Rust for `x86_64-pc-windows-msvc` (1.89 or newer), Visual Studio C++ Build Tools and the Windows SDK. The lockfile pins the dependency versions.

```powershell
git clone https://github.com/bboyJohnn/InternetRadio-Desktop.git
cd InternetRadio-Desktop
cargo run --locked
```

You can also double-click `Запустить из исходников.cmd`. To build the portable ZIP with the Windows icon, version information and a SHA-256 checksum, run `.\scripts\portable.ps1`. The files are written to `target\portable` by default.

<details>
<summary><strong>Tests and architecture</strong></summary>

The [Windows workflow](.github/workflows/ci.yml) checks formatting, Clippy, tests, offscreen rendering and resizing. The three live network tests are opt-in. They decode audio without playing it through your speakers.

```powershell
cargo fmt --all -- --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked --lib -- --ignored --skip live_ --test-threads=1
cargo test --locked --lib live_ -- --ignored --nocapture
```

- [Interface](src/chrome.rs) and [home feed](src/feed.rs) use egui and eframe. [Artwork](src/art.rs) is cached while the window resizes.
- [Audio](src/audio.rs) uses Symphonia for decoding and Rodio for playback. The [signal processor](src/audio/dsp.rs) runs the EQ and spectrum analysis.
- [My Wave](src/recommend.rs) selects stations locally. [Catalog search](src/catalog.rs) queries Radio Browser. [Library storage](src/model.rs) manages standard and portable profiles.

</details>

## Credits

Created by **bboyJohnn**. The code is available under the [MIT license](LICENSE). See [NOTICE.txt](NOTICE.txt) for the station directory, artwork, fonts and other credits. Station names, logos and broadcasts belong to their respective owners.
