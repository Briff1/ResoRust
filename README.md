<div align="center">

# ResoRust

**Your offline music player — light, beautiful, and yours alone.**

![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust)
![egui](https://img.shields.io/badge/UI-egui%200.37-6b4f3a)
![Windows](https://img.shields.io/badge/Windows-11%2F10-0078D4?logo=windows)
![License](https://img.shields.io/badge/license-Personal-gray)

Built in Rust, with care and no ads.  
**By Briff** 🎧

</div>

---

## ✨ Features

- **Local library** — recursively scans your music folder (MP3, FLAC, WAV, OGG and M4A).
- **Covers and metadata** — read and edit title, artist, album and cover inside the file itself. Folder covers (`cover.jpg`, `folder.jpg`, `front.jpg`) work too.
- **Playlists with custom covers** — create, edit, delete and pick an image for each playlist.
- **Playback queue** — playing a playlist follows its order; favorites and the library become a queue as well.
- **YouTube / YouTube Music downloads** — paste a link and the track lands straight in your library, with cover and tags. No `ffmpeg`, no Spotify, no heavy services.
- **Repeat that keeps working** — repeat a single track with the app minimized and playback continues normally.
- **Black & brown interface** with hand-drawn icons, animated vinyl, favorites, search and keyboard shortcuts.
- **Automatic updates** — on launch the app quietly checks GitHub for a newer release. If one exists, a pop-up asks whether to update; saying "not now" keeps the app fully usable and leaves an **Atualizar** button pinned in the sidebar. You can also check manually in Settings → Atualizações.

> 🎵 Spotify is not supported: the service uses DRM, so legal downloading is not possible without its official app running.

## 🎮 Shortcuts

| Key | Action |
| --- | --- |
| `Space` | Play / pause |
| `Ctrl + →` / `Ctrl + ←` | Next / previous |
| `↑` / `↓` | Volume |
| `M` | Mute |

## 📁 Where things live

| Item | Path |
| --- | --- |
| Music | `%USERPROFILE%\Music\ResoRust` (configurable) |
| Preferences, favorites and playlists | `%APPDATA%\ResoRust\state.json` |
| Playlist covers | `%APPDATA%\ResoRust\covers` |
| `yt-dlp` | `%APPDATA%\ResoRust\bin` |

## 🚀 Building

Requirement: [Rust](https://rustup.rs/) (toolchain `stable-x86_64-pc-windows-msvc`).

```powershell
cargo build --release
```

The executable is at `target\release\resorust.exe`.  
For development, run `cargo run`.

## 🔄 Automatic updates

The app checks the latest GitHub Release of this repository in the background when it opens (and on demand in Settings → Atualizações). No release published yet? It falls back to comparing the `main` commit with the one embedded at build time and still notifies you, opening the commit page.

**How updates reach users:**

1. Bump `version` in `Cargo.toml` (for example `0.1.0` → `0.2.0`).
2. Commit, then tag that commit with the same version prefixed by `v`: `git tag v0.2.0`.
3. Push the tag: `git push origin v0.2.0`. The `Release` workflow compiles the exe and publishes a GitHub Release with `resorust-<tag>-windows-x64.exe` attached. The workflow refuses to publish if the tag and `Cargo.toml` disagree — the app compares the two, so they must match or it would nag forever.
4. Running apps see the pop-up. **Atualizar** downloads the new exe, swaps it in after the app closes, and reopens updated. **Agora não** dismisses that exact version (the sidebar button stays), and a newer release pops up again.

Notes:

- The check is silent and best-effort: offline or GitHub down means nothing changes, and music keeps playing.
- Development builds (`cargo run` / `target\debug`) never replace themselves; their update button opens the Release page instead.
- The only network the app ever makes is this update check (plus optional `yt-dlp` downloads).

## 🧱 Stack

| Layer | Tool |
| --- | --- |
| Interface | [`egui` / `eframe`](https://github.com/emilk/egui) 0.37 |
| Audio | [`rodio`](https://github.com/RustAudio/rodio) 0.23 |
| Metadata | [`lofty`](https://github.com/Serial-ATA/lofty-rs) 0.25 |
| Images | [`image`](https://github.com/image-rs/image) |
| Native dialogs | [`rfd`](https://github.com/PolyMeilex/rfd) |
| Downloads | external, optional `yt-dlp` |
| Updates | [`ureq`](https://github.com/algesten/ureq) (GitHub Releases API) |

## 📄 License

Personal prototype. The Poppins fonts are under the SIL Open Font License.

<div align="center">

By Briff

</div>
