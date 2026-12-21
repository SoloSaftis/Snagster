<div align="center">

<img src="assets/snagster-256.png" alt="" width="96">

# Snagster

**Capture your screen, mark it up, record it, share it.**

Windows · Mac · Linux · 86 languages · works offline · written in Rust · free and open source

[**⬇️ Windows**](https://github.com/SoloSaftis/Snagster/releases/latest/download/Snagster-windows-x64-portable.zip) ([Microsoft Store](https://apps.microsoft.com/detail/9MVZGNTS547Z)) &nbsp;·&nbsp;
[**⬇️ Mac**](https://github.com/SoloSaftis/Snagster/releases/latest/download/Snagster-macos-arm64.zip) &nbsp;·&nbsp;
[**⬇️ Linux — Debian / Ubuntu · Fedora · Arch**](#install-on-linux-x86-64)

<a href="https://buymeacoffee.com/solosaftis"><img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me a Coffee" height="50"></a>

If Snagster saves you time, a small tip is a nice thank-you: buy me a coffee. Snagster stays free either way.

<img src="assets/screenshots/snagster.png" alt="Screenshot with annotation tools, the image canvas and drawing options" width="900">

</div>

## Install on Linux (x86-64)

### Native Linux packages (x86-64)

Download the package below, open a terminal in Downloads and run the matching command. Your package manager installs the required libraries. Use the same command with a newer download to upgrade.

| Distribution | Download | Install from Downloads |
|---|---|---|
| Debian 13+ or Ubuntu 24.04+ | [DEB](https://github.com/SoloSaftis/Snagster/releases/latest/download/Snagster-linux-x86_64.deb) | `sudo apt install ./Snagster-linux-x86_64.deb` |
| Fedora 40+ | [RPM](https://github.com/SoloSaftis/Snagster/releases/latest/download/Snagster-linux-x86_64.rpm) | `sudo dnf install ./Snagster-linux-x86_64.rpm` |
| Arch Linux or CachyOS | [Arch package](https://github.com/SoloSaftis/Snagster/releases/latest/download/Snagster-linux-x86_64.pkg.tar.zst) | `sudo pacman -U ./Snagster-linux-x86_64.pkg.tar.zst` |

Use an up-to-date desktop with PipeWire, the desktop portal for your session and the GPU driver for your hardware. Flatpak is optional for older or immutable systems. Native and Flatpak installs use separate settings folders.

Open **Snagster** from your apps menu. Approve screen sharing when prompted, then make a short test recording.

### Optional Flatpak

1. [Set up Flatpak](https://flatpak.org/setup/) if your desktop does not already include it.
2. [Download Snagster](https://github.com/SoloSaftis/Snagster/releases/latest/download/Snagster-linux-x86_64.flatpak) to Downloads.
3. Open a terminal and run the command below. Accept the runtime download if prompted.

```sh
flatpak install --user "$HOME/Downloads/Snagster-linux-x86_64.flatpak"
```

Open **Snagster** from the apps menu and press **Print Screen**. Approve screen sharing when your desktop asks. Use **Record** for a short test and play it back before streaming.

Flatpak supplies the application libraries and runtime. Your desktop provides graphics drivers, screen sharing and PipeWire. Snagster uses the PipeWire socket for audio, including your default microphone. Check your sound selection before recording or going live.

### KDE Plasma shortcuts

On native KDE Plasma Wayland with the tray enabled, Snagster automatically skips the standard Squash animation for its tray transitions at launch. It briefly reloads the active effect with a Snagster-only exception and removes the temporary files. Existing user overrides, disabled effects, unsupported versions and Flatpak are left alone. Set `SNAGSTER_KEEP_KDE_ANIMATIONS=1` before launch to opt out in a fresh session.

Left-click the tray icon to open **Screenshot**. Choose **Record** for video or **Live** to broadcast. Close the panel with **×** or **Esc**. Choose **Open Snagster** to continue on the same tab in the full app. **Settings** opens separately from the compact panel. Right-click the icon for more choices or **Quit**. To keep shortcuts active when closing the editor, enable the tray icon and **Closing the window keeps Snagster running there** in Settings.

For Print Screen to work even after Quit, open **System Settings → Keyboard → Shortcuts** and add a command. Use `/usr/bin/snagster --action AllInOne` for native packages or `flatpak run io.github.SoloSaftis.Snagster --action AllInOne` for Flatpak. Assign **Print Screen** to that command and remove any conflicting Print Screen assignments. This launches Snagster on demand or sends the capture request to the running app.

### Take a screenshot while recording or streaming on Linux

Press **Print Screen** to grab a still of the outgoing video without opening a selection overlay. A live stream takes priority over a simultaneous recording. When a video is paused you get its last frame. **Ctrl+Print Screen** requests a separate desktop capture, which may prompt for permission. During GIF recording, Print Screen also requests the desktop.

Look in Recent or your enabled screenshot destinations (Library, clipboard or save folder). The editor stays out of the way. Hardware H.264 encoding on AMD Linux uses Mesa VA-API when available. Check the encoder in Live statistics to confirm which device is active.

## Find your tools

Choose **Screenshot**, **Record** or **Live** from **Home**. Snagster remembers your last section when you quit. Reopening a section does not start a recording or broadcast.

- **Screenshot** includes Tools, Capture, Edit, Image, View and Share.
- **Record** lets you select an area or the whole screen and play saved clips.
- **Live** includes Studio for arranging scenes and Stream for choosing a service and going live.

## What it does

- **Capture anything** – press Print Screen, then drag an area or click a window, button or menu (or pick a window from a list). While you select, the window, button or panel under the pointer lights up: click to take it, turn the mouse wheel for the bigger part around it. Or the whole screen, all screens, a fixed size, or fun shapes: circle, lasso, star, heart.
- **Long pages** – scrolling capture scrolls by itself, keeps sticky headers once and stops at the end of the page, stitching a whole web page or document into one picture (sideways too).
- **Mark it up** – arrows, boxes, text in any of your fonts, speech bubbles, numbered steps, 1,300+ color emojis, highlighter (a box for text, or freehand), spotlight, magnifier, blur and smart redact for private details. A new arrow or box stays picked, so you drag its ends or corners to adjust it straight away.
- **Tidy it up** – crop, cut out, move parts of the picture, borders, shadows, torn edges and more.
- **Linux, Wayland too** – on Wayland desktops and inside a Flatpak, Studio, recording, live streaming and screen captures use the desktop's screen sharing, which asks once and then remembers; an area or a window is picked in the desktop's own screenshot tool. Hotkeys go through the desktop's shortcut service (GNOME 48 and later, KDE Plasma 6), which lets you change them in the desktop's keyboard settings; where a desktop has none, a shortcut you set there can run `snagster --action Area` (or AllInOne, Window, Screen, RecordGif…). Checked on Ubuntu 26.04 with GNOME; scrolling capture needs an X11 session for now.
- **Grab text** – copy text from a picture or screen selection on Windows and Linux. Native Linux packages and Flatpak include compact [Tesseract neural models](https://github.com/tesseract-ocr/tessdata_fast) for English and Norwegian (Apache-2.0). For AppImage or portable builds, install Tesseract with English or Norwegian language data from your distribution.
- **Record videos with sound** – MP4 (H.264 or HEVC) or WMV, 1 to 120 frames per second, with the computer's sound, your microphone or both (sound on Windows and on Linux with PipeWire). The graphics chip does the encoding where it can (Intel Quick Sync, AMD or NVIDIA on Windows; VideoToolbox on Mac, checked on an Apple M1; VA-API for Intel and AMD and NVENC for NVIDIA on Linux, new and not yet tried on real hardware), so recording barely touches the processor or the battery. Snagster picks the best encoder by itself, or you choose one in Settings; if it can't start, Snagster quietly uses the best one that works. Videos go to your **Videos/Snagster** folder, pictures to **Pictures/Snagster**.
- **Studio mode** – a live recording and streaming studio: scenes made of screens, windows, screen areas, pictures, text and colours, arranged by dragging; each scene with its own sound (up to 6 sources: computer sound, one program's sound, microphones, music files) and a mixer with level meters; one-click recording or going live, and scene buttons (Ctrl+1–9) to switch scenes while on air, the sound fading across. **Draw on the screen while you stream** (live ink that fades after a few seconds or stays until you clear it; over every monitor on Windows, macOS and Linux X11 with a compositor, on the Studio preview on Wayland).
- **Go live** – stream the screen, a window, an area or a Studio scene to Twitch, YouTube, Kick, Facebook Live, Restream or your own RTMP server, up to 4K at 60 fps or 1080p at 120 fps where the service takes it. **Multistream** to up to five services at once from one encode, each with its own key and connection, so one slow or failing service never affects the others. A LIVE badge, automatic reconnecting, an encoder that takes over if the graphics chip's stops working, an optional copy on disk, and **stream details** that warn you when the upload or the computer can't keep up. Your stream keys are kept encrypted (Windows), in the Keychain (Mac) or in a private file (Linux), never in the settings file. New in 0.10; not yet tried against the real services.
- **Replay buffer** – keep the last 30 to 120 seconds in memory and save them with one hotkey after something happened.
- **Record GIFs** that stay small, and step-by-step guides as PDF, Word or web pages.
- **Library** – every capture is kept, searchable by date, program and tags; works from your OneDrive or Dropbox folder.
- **Never stops answering** – saving, exporting, opening files and making guides all happen in the background, so the window stays quick even with big captures.
- **Everything you took, at hand** – the Recent strip lists this session's captures and the pictures and videos already on your computer, newest first. Settings and dialogs open in their own windows, and opening Snagster again brings the running one to the front (more than one at a time is a setting).
- **Your language** – 86 languages, picked automatically from your computer and changeable at any time; right-to-left languages read right to left.
- **A ribbon like Word's** – four main tabs with a separate Help button, every tool with an icon and an explanation when you point at it. Everything works from the keyboard too: F6 moves between the ribbon, the tools, the picture and the options, and on Windows Alt shows key tips as in Office.
- **Keeps itself up to date** – Snagster checks for a new version once a day (you can turn it off) and installs it with one click.
- **For AI apps** – Snagster is an MCP server with 82 tools that reach every button and setting: Claude, ChatGPT, Cursor, VS Code and local AI (Ollama, LM Studio, llama.cpp through apps such as Open WebUI) can capture, mark up, read text, record videos, run Studio and go live.

**Your pictures stay on your computer.** No account, no ads, no tracking. Nothing is sent anywhere
(Snagster goes online only for the daily look for a new version, which you can switch off, and
when you start a live stream).

<div align="center">
<img src="assets/screenshots/home.png" alt="Home with Screenshot, Record and Live" width="900">
<br><br>
<img src="assets/screenshots/record.png" alt="Record an area or the whole screen and find saved recordings" width="900">
<br><br>
<img src="assets/screenshots/studio.png" alt="Studio mode: scenes and sources on the left, the live picture in the middle, the selected source and the sound mixer on the right" width="900">
<br><sub>Studio mode: build scenes from screens, windows, pictures and text, each with its own sound, draw on the screen with live ink, then record or go live.</sub>
<br><br>
<img src="assets/screenshots/stream.png" alt="Live, Stream section with the scene buttons, audio controls and broadcast status" width="900">
<br><sub>The Stream tab: switch scenes and mute sounds while you are live.</sub>
<br><br>
<img src="assets/screenshots/streaming-settings.png" alt="Streaming settings: Twitch as the main service, YouTube under Also stream to, picture size, frame rate, bitrate, the video encoder, sound and reconnecting" width="620">
<br><sub>Multistreaming: Twitch and YouTube at once, from one encode.</sub>
<br><br>
<img src="assets/screenshots/capture-panel.png" alt="The small capture panel on its Stream tab: selection, service, status and a big Go live button" width="680">
<br><sub>The small capture panel goes live too.</sub>
<br><br>
<img src="assets/screenshots/languages.png" alt="Snagster in Arabic (right to left) and Japanese" width="900">
<br><sub>86 languages, including right-to-left ones.</sub>
</div>

## Download

| Your computer | Download | Then |
|---|---|---|
| **Windows** 10 or 11 | [⬇️ Download for Windows](https://github.com/SoloSaftis/Snagster/releases/latest/download/Snagster-windows-x64-portable.zip) | Open the folder and double-click **Snagster** |
| **Windows**, from the Microsoft Store | [Get it from the Microsoft Store](https://apps.microsoft.com/detail/9MVZGNTS547Z) | Click **Get**. It installs like any Store app, with no security warning, and the Store keeps it up to date (also where work laptops allow only Store apps) |
| **Mac** with Apple chip (M1 or newer) | [⬇️ Download for Mac](https://github.com/SoloSaftis/Snagster/releases/latest/download/Snagster-macos-arm64.zip) | Open it and drag **Snagster** to Applications. Then allow it under System Settings → Privacy & Security → **Screen Recording** |
| **Linux** | [DEB, RPM and Arch packages](#install-on-linux-x86-64) | Choose your distribution above |
| **Linux, portable** | [⬇️ Download for Linux](https://github.com/SoloSaftis/Snagster/releases/latest/download/Snagster-linux-x86_64.AppImage) | Right-click → Properties → allow running as a program, then double-click it ([folder version](https://github.com/SoloSaftis/Snagster/releases/latest/download/Snagster-linux-x86_64-portable.tar.gz)) |
| **Linux, sandboxed** (Flatpak) | [⬇️ Download the Flatpak](https://github.com/SoloSaftis/Snagster/releases/latest/download/Snagster-linux-x86_64.flatpak) | Run `flatpak install --user Snagster-linux-x86_64.flatpak`, then start Snagster from your apps menu |

<details>
<summary><b>Your computer warns you the first time?</b></summary>

The app is not signed yet, so you may see a warning once:

- **Windows** says "Windows protected your PC": click **More info**, then **Run anyway** (the Microsoft Store edition doesn't ask).
- **Mac** says Apple "could not verify" Snagster: click **Done**, open System Settings → Privacy & Security, scroll down and click **Open Anyway** next to Snagster.

</details>

All versions and what changed: [Releases](https://github.com/SoloSaftis/Snagster/releases).
Use **Help → Check for updates** to check GitHub. On native Linux, download the matching package and repeat the install command above. Restart Snagster after installation. Flatpak and Microsoft Store users update through their respective stores or package managers.

## For AI apps

Snagster speaks MCP, the standard way for AI apps to use tools. Open **Settings → AI apps → Tools** to search by name, category or description. Try `ocr` for text recognition or `read_screen_text` for its full explanation. Open **Connection (MCP)** to copy the setup commands with the right path filled in.

<div align="center">
<img src="assets/screenshots/ai-apps.png" alt="AI apps search showing the read_screen_text tool and its explanation" width="620">
</div>

**Apps that start Snagster themselves** (Claude Desktop, Claude Code, Cursor, VS Code, Windsurf, Zed,
LM Studio, Jan, Cline, Continue, Goose...):

```sh
claude mcp add snagster -- "path/to/snagster" --mcp
```

```json
{ "mcpServers": { "snagster": { "command": "path/to/snagster", "args": ["--mcp"] } } }
```

**Apps that connect to a server** (Open WebUI, AnythingLLM, LibreChat, n8n, your own agent; this is how
local models from Ollama or llama.cpp reach Snagster): switch on **Settings → AI apps → Let AI apps on
this computer connect**, or run it without the window:

```sh
snagster mcp-http --port 45831
```

| Transport | Address |
|---|---|
| Streamable HTTP (current MCP) | `http://127.0.0.1:45831/mcp` |
| HTTP + SSE (older apps) | `http://127.0.0.1:45831/sse` |

The server only listens on this computer, refuses web pages from other sites, and can require a
password (`Authorization: Bearer ...`).

**What an AI can do** (82 tools): everything a person can do in the window. It can capture the screen, a window, an area or a scrolling page; read text;
add arrows, boxes, text, steps and blur; crop, resize and apply effects; undo and redo; save in every
format; make PDF, Word and web-page guides; search and add to the library; record videos with sound at
1–120 fps; set up and record Studio scenes; start, watch and stop a live stream (the saved stream key
is used and never shown); cut out, fill, erase and lift parts of a picture; trim and combine GIFs;
save to OneDrive, Dropbox, Google Drive or iCloud folders; read and change every setting (each one
checked against its kind and range); switch language; check for updates. `list_commands` lists every
ribbon button, menu item and tick box with the tool or setting that does the same, and `app_command`
presses any of them in the open window (zoom, pins, dialogs, email, print, Studio and stream buttons).
Commands that would print, email, install an update or delete something are marked, and the ones that
open a dialog still leave the decision to you. The AI-app server's own settings (on/off, port, password)
can only be changed by you. Your AI app lists every tool with what it does. It also offers ready-made prompts (annotate a screenshot, redact one, record a demo, make a
guide) and the current picture, settings and library as resources.

**A skill for AI coding agents**: [skills/snagster/SKILL.md](skills/snagster/SKILL.md) (Agent Skills
format, free) tells an agent such as Claude Code when and how to use these tools, with setup for stdio and
HTTP and ready recipes (see your UI change, annotate a bug, redact, record, make a guide). Copy the
`skills/snagster` folder into your agent's skills folder (for Claude Code: `~/.claude/skills/` or the
project's `.claude/skills/`).

**From a terminal**, the same tools: `snagster help` lists commands such as
`snagster capture region 0 0 800 600 -o shot.png`, `snagster record 10 --fps 60 -o clip.mp4`,
`snagster ocr picture.png` and `snagster call list_languages`.

## Building it yourself

Snagster is one Rust program. With [Rust](https://rustup.rs) 1.88 or newer:

```sh
cargo build --release      # target/release/snagster
cargo test                 # the unit tests (no screen, sound card or network needed)
```

Linux needs a few development packages first (on Ubuntu:
`sudo apt install pkg-config clang libclang-dev libpipewire-0.3-dev libspa-0.2-dev libwayland-dev libxkbcommon-dev libgbm-dev libegl1-mesa-dev libgl1-mesa-dev libdrm-dev libxcb1-dev libxcb-randr0-dev libxcb-shm0-dev libxcb-xfixes0-dev libxcb-shape0-dev libdbus-1-dev nasm`).
What changed in each version: [CHANGELOG.md](CHANGELOG.md).

## How it's made

Snagster is written with an AI coding assistant (Claude). [`AI-DISCLOSURE.md`](AI-DISCLOSURE.md) lists which
parts are AI-generated and to what extent.

## Licence

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. A contribution you submit is
licensed the same way. Icons: [Phosphor](https://phosphoricons.com) (MIT). Fonts for other scripts:
[Noto](https://fonts.google.com/noto) (SIL Open Font License).
