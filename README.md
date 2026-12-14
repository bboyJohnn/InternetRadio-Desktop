<p align="center">
  <img src="docs/dial.svg" width="100%" alt="Internet Radio Desktop — a Windows x64 radio player built with Rust">
</p>

<p align="center">
  <a href="https://github.com/bboyJohnn/InternetRadio-Desktop/releases/latest/download/InternetRadio-Portable-Windows-x64.zip"><img src="docs/download.svg" width="330" alt="Download the portable ZIP for Windows x64"></a>
</p>

<p align="center">
  <a href="https://github.com/bboyJohnn/InternetRadio-Desktop/releases/latest">Latest release &amp; SHA-256</a> &nbsp; · &nbsp;
  <a href="#build-from-source">Build from source</a> &nbsp; · &nbsp;
  <a href="README.ru.md">По-русски</a>
</p>

**Start with jazz in Paris. End up at an electronic set in Tokyo.** Search by country, genre or language, save the stations you want to hear again, and let *My Wave* choose where to go next.

The player comes with **146 stations** and searches the wider [Radio Browser](https://www.radio-browser.info/) directory. It builds recommendations locally from your favorites and listening history. You don't need an account.

**Source version 1.3.0.** The download button always points to the **latest published release**, which may be an earlier version. Check the [release notes](https://github.com/bboyJohnn/InternetRadio-Desktop/releases/latest) for the ZIP version or [build this source](#build-from-source) for the features below.

![The home screen with My Wave, station artwork, genre shortcuts and the player dock](docs/home.png)

## First broadcast

Use an up-to-date **Windows 10 or 11 x64** system and an internet connection for streaming.

1. **Unzip** the [portable edition](https://github.com/bboyJohnn/InternetRadio-Desktop/releases/latest/download/InternetRadio-Portable-Windows-x64.zip) into a folder you can write to. Keep the files together and launch `InternetRadio.exe`. The ZIP includes the player, artwork and translations. You don't need Rust to run it.
2. **Switch to English.** A new profile starts in Russian. Click the gear **Настройки** at the bottom of the sidebar and choose **English** in the top dropdown **Язык интерфейса**. The change takes effect immediately.
3. **Press Listen** on the home screen to start *My Wave*. Or press <kbd>Ctrl</kbd> + <kbd>K</kbd> and enter a station name.
4. **Save a discovery.** Press <kbd>Ctrl</kbd> + <kbd>D</kbd> to favorite the current station. Drag its card onto a folder in the sidebar to organize it.

In the left sidebar, just above **Settings**, click the round GitHub icon to open the [project page](https://github.com/bboyJohnn/InternetRadio-Desktop). The **Support** button next to it has a heart icon and opens the [author’s page](https://dalink.to/bboy_johnnlii) in your browser.

## What's new since 1.1.0

- **Explore 100 genres and tags.** Search **Genres** or try the 12 themed mixes in **Collections**. The round play button starts a mix. Click its cover to find more stations in that genre. Your favorites and listening history help the player choose four mixes to feature on **Home**.
- **Switch between List and Grid** in search results and your library. Let **Auto** fit the cards to the window or choose 2–8 columns, space permitting. Give folders one of six covers or choose a JPEG, PNG, WebP or GIF.
- **Customize the interface.** Choose from 18 display languages. In **Appearance**, select **Dark**, **Light** or **Match Windows** and choose the **Android** or **Radio waves** header icon. Adjust the player text size separately from the interface scale.
- **Choose what appears in the sidebar.** Under **Settings → Sidebar counts**, show or hide counts by section. Under **Settings → Library**, turn off **Queue button in the sidebar** to hide that shortcut. The queue stays available in the bottom player bar.

**Listener counts** show connections reported by participating Icecast and SHOUTcast servers for the selected stream, or by SomaFM for the channel. The numbers refresh periodically and can include multiple connections from one person. HLS streams and stations without matching public data show `—`. A reported `0` is a valid count. **Advanced search** can filter or sort the results loaded so far. Under **Settings → Listener count**, move or resize the counter, or switch it off to stop new requests.

## Your language, your stations

**Settings → Display language** changes the interface and country names. The player remembers your choice in your profile. Station names, track titles and your folder names stay as written. To find broadcasts in another language, use the **Language** filter in **Advanced search**.

<table>
  <tr>
    <td width="50%"><img src="docs/settings.png" alt="Settings in English with the display language picker and playback switches in the light theme"></td>
    <td width="50%"><img src="docs/station.png" alt="Station details in Russian with stream information, queue controls and favorite folders in the dark theme"></td>
  </tr>
  <tr>
    <td valign="top"><strong>Choose how the player behaves</strong><br>In <strong>Settings → Playback</strong>, choose whether to play the last station on startup, reconnect after a drop, show the spectrum or keep playing in the tray when you close the window.</td>
    <td valign="top"><strong>Open the station menu</strong><br>Click <strong>…</strong> to check the codec and bitrate, copy the stream link or add the station to the queue. Select several folders or create one here. Press <kbd>Enter</kbd> to save its name.</td>
  </tr>
</table>

If the station sends a track title, open **…** in the full player to copy it or search for it on **Spotify** or **YouTube Music** in your browser.

<details>
<summary><strong>All 18 language options and Windows font requirements</strong></summary>

Russian, English, German, French, Spanish, Italian, Brazilian Portuguese, Polish, Ukrainian, Turkish, Dutch, Indonesian, Vietnamese, Simplified Chinese, Traditional Chinese, Japanese, Korean and Arabic.

The translations work offline. The player uses the Windows ICU library for localized country names and Arabic text shaping.

The player uses fonts installed on the PC. If characters appear as squares, install the corresponding language fonts in Windows and reopen the player. Examples include Microsoft YaHei or JhengHei for Chinese, Yu Gothic for Japanese, Malgun Gothic for Korean and Tahoma or Arial for Arabic.

</details>

## Three ways to tune in

| What you want to hear | Where to start |
| --- | --- |
| **A change of scenery every 15 minutes** | Open **My Wave → Customize**. Pick a mood and a genre, then choose **Every 15 minutes**. The player can rotate through up to 28 stations. |
| **The local sound of another country** | Open **Countries** or use the sliders in the search bar. Combine a country code such as `BR` with a language, a genre, a codec or a bitrate range. |
| **That one station you bookmarked years ago** | Go to **My stations → Add station** and paste its HTTP or HTTPS stream URL. For a whole playlist, use **Favorites → Import**. |

Scroll down the home screen for picks that change with the time of day. **Refresh** updates your personal selection. Click a station name in the bottom bar to open the full player with a live spectrum.

<table>
  <tr>
    <td width="50%"><img src="docs/style.png" alt="Theme panel with four scenes and wave color controls"></td>
    <td width="50%"><img src="docs/eq.png" alt="Six-band equalizer with frequency controls from 60 Hz to 10 kHz"></td>
  </tr>
  <tr>
    <td valign="top"><strong>Set the scene</strong><br>Open <strong>Appearance</strong> with the palette icon. Pick neon, northern lights, a Tokyo evening or sunset. Tune the wave color and motion. Save with <strong>Done</strong>.</td>
    <td valign="top"><strong>Shape the sound</strong><br>Start with a jazz, rock or electronic preset, then adjust six EQ bands. The moon icon sets a sleep timer that fades the audio over the last 20 seconds.</td>
  </tr>
</table>

## A little radio on top of everything

<p align="center">
  <img src="docs/mini.png" width="460" alt="The floating mini-player showing Radio Paradise, playback and volume controls">
</p>

Press <kbd>Ctrl</kbd> + <kbd>M</kbd> for the always-on-top mini-player. The monitor icon sends the main window to the system tray. Click the radio icon in the tray to bring it back.

Open **Settings → Keyboard shortcuts** for a quick reference.

| Keys | Action | Keys | Action |
| --- | --- | --- | --- |
| `Space` | Play or pause | `Ctrl K` | Search stations |
| `Ctrl ←` / `Ctrl →` | Previous or next station | `Ctrl D` | Toggle favorite |
| `↑` / `↓` | Change volume | `M` | Mute or unmute |
| `Alt ←` / `Alt →` | Back or forward | `Esc` | Dismiss a dialog or leave the player |
| `Ctrl` + mouse wheel or `Ctrl +` / `Ctrl -` | Zoom from 70% to 200% as the window allows | `Ctrl 0` | Reset zoom to 100% |

## Take your library with you

**Portable mode** keeps favorites, folder covers, history and settings in `Data\library.json` beside the executable. Leave `portable.flag` next to `InternetRadio.exe`. Close the app, including its tray icon, before copying the folder to another drive. **When updating, keep the entire `Data` folder** and replace the program files.

**New portable profiles in 1.3.0** start in Russian with the dark Tokyo scene, 8% volume and autoplay off. Stations open in list view, with five columns selected for the grid. Listener counts are on. Sidebar counts and the sidebar queue shortcut are off. These initial settings apply only when the player creates a new portable profile.

**Running from source** uses `%APPDATA%\Internet Radio Rust\library.json` by default. On first run it can copy an earlier Internet Radio profile. The portable edition starts with a separate library.

<details>
<summary><strong>Playlists, supported streams and troubleshooting</strong></summary>

- Import M3U, M3U8 station lists, PLS, TXT or JSON files up to 5 MB. Export M3U for other players, or JSON to preserve folder names and membership. Folder covers, history and settings stay in your profile.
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

The [Windows workflow](.github/workflows/ci.yml) checks formatting, Clippy, tests, offscreen rendering and resizing. The optional live tests check the catalog and public listener data, and decode two streams without playing them through your speakers.

```powershell
cargo fmt --all -- --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked --lib -- --ignored --skip live_ --test-threads=1
cargo test --locked --lib live_ -- --ignored --nocapture
```

- [Interface](src/chrome.rs) and [home feed](src/feed.rs) use egui and eframe. [Artwork](src/art.rs) is cached while the window resizes.
- [Display languages](src/i18n.rs) use Russian source strings and [17 bundled translations](src/locales). Tests check translation coverage, language switching and dialog layout.
- [Audio](src/audio.rs) uses Symphonia for decoding and Rodio for playback. The [signal processor](src/audio/dsp.rs) runs the EQ and spectrum analysis.
- [My Wave](src/recommend.rs) and [Collections](src/feed/mixes.rs) select stations locally. [Catalog search](src/catalog.rs) queries Radio Browser. [Listener counts](src/audience.rs) come from public station data.
- [Library storage](src/model.rs) manages standard and portable profiles, including [folder covers](src/covers.rs).

</details>

## Credits

Created by **bboyJohnn**. The code is available under the [MIT license](LICENSE). See [NOTICE.txt](NOTICE.txt) for the station directory, artwork, fonts and other credits. Station names, logos and broadcasts belong to their respective owners.
