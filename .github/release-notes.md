Capture your screen, mark it up, record it. Everything runs on your own computer.

**New in 0.10.12**  Live prepares previews in the background and opens without waiting for meter startup or monitor discovery. Linux downloads now include DEB, RPM and Arch packages.

**New in 0.10.11**  Choose Screenshot, Record or Live from Home. Screenshot contains the image tools. Record shows your recording controls and clips. Live brings Studio and Stream together. Snagster remembers the last section you opened.

**New in 0.10.10**  Linux recordings and streams can use PipeWire computer sound and microphone audio. Studio recordings use the scene mixer. Fixed unreadable H.264 videos on affected AMD Linux systems. Guides protect their source images. This version also adds live ink on X11 and macOS and translates the Getting started and What's new pages.

## Download

Pick your computer below. For Linux, [follow the Flatpak instructions](https://github.com/SoloSaftis/Snagster/blob/__TAG__/README.md#install-on-linux-x86-64) to install the runtime and application together.

| Your computer | Download | Then |
|---|---|---|
| 🪟 **Windows** 10 or 11 | **[⬇️ Download for Windows](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-windows-x64-portable.zip)** | Open the downloaded folder and double-click **Snagster** |
| 🪟 **Windows**, Microsoft Store | **[Get it from the Microsoft Store](https://apps.microsoft.com/detail/9MVZGNTS547Z)** | Click **Get**; no security warning, and the Store keeps it up to date |
| 🍎 **Mac** with Apple chip (M1 or newer) | **[⬇️ Download for Mac](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-macos-arm64.zip)** | Open the download and drag **Snagster** to Applications |
| 🐧 **Linux** | **[⬇️ Download for Linux](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-linux-x86_64.AppImage)** | Right-click the file → Properties → allow running as a program, then double-click it |
| 🐧 **Linux, sandboxed** (Flatpak) | **[⬇️ Download the Flatpak](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-linux-x86_64.flatpak)** | Run `flatpak install --user Snagster-linux-x86_64.flatpak`, then start Snagster from your apps menu |

### Native Linux packages (x86-64)

Choose one installation method. If you already use Flatpak, keep using it to retain your settings. For a native install, download the package below, open a terminal in Downloads and run the matching command. Your package manager installs the required libraries. Use the same command with a newer download to upgrade.

| Distribution | Download | Install from Downloads |
|---|---|---|
| Debian 13+ or Ubuntu 24.04+ | [DEB](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-linux-x86_64.deb) | `sudo apt install ./Snagster-linux-x86_64.deb` |
| Fedora 40+ | [RPM](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-linux-x86_64.rpm) | `sudo dnf install ./Snagster-linux-x86_64.rpm` |
| Arch Linux or CachyOS | [Arch package](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-linux-x86_64.pkg.tar.zst) | `sudo pacman -U ./Snagster-linux-x86_64.pkg.tar.zst` |

Use an up-to-date desktop with PipeWire, the desktop portal for your session and the GPU driver for your hardware. On older distributions use Flatpak.

<a href="https://buymeacoffee.com/solosaftis"><img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me a Coffee" height="50"></a>

If Snagster saves you time, a small tip is a nice thank-you: buy me a coffee. Snagster stays free either way.

## The first time you open it

The app is not signed yet, so your computer may warn you once:

- **Windows** says "Windows protected your PC": click **More info**, then **Run anyway** (the Microsoft Store edition doesn't ask).
- **Mac** says Apple "could not verify" Snagster: click **Done**, open System Settings → Privacy & Security, scroll down and click **Open Anyway**. Then allow Snagster under **Screen Recording**.

## For AI apps

`Snagster-mcp-windows-x64.mcpb`, `Snagster-mcp-linux-x86_64.mcpb` and `Snagster-mcp-macos-arm64.mcpb` are MCP bundles (the Mac one for Apple silicon): AI apps that install bundles (such as Claude Desktop) add Snagster's tools in one step. `server.json` is the listing for the MCP Registry. With the normal download, Settings → AI apps shows the lines to copy instead.
