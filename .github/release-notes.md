Capture your screen, mark it up, record it. Everything runs on your own computer.

**New in 0.10.18**  Search and expand tools in AI apps settings. Linux Grab Text uses compact offline neural models and improves low-contrast text. Hardware video encoding uses faster color conversion on AVX2 processors. Check for updates now finds native Linux downloads. The MCP server reports Linux OCR support and returns structured text results.  On KDE Wayland the tray panel opens compact, stays out of the taskbar and disappears before capture. The hide-window setting now applies on KDE Wayland too. Native KDE installs skip the standard Squash effect for tray transitions at launch. Settings opens separately. Choose Open Snagster for the full app.

**Also included**  On Linux, press Print Screen during recording or streaming to take a still of the outgoing video. Ctrl+Print Screen requests a separate desktop capture. Left-click the Linux or Windows tray icon for Screenshot, Record and Live. Open Snagster continues on the selected tab. The compact panel fits scaled Linux displays and opens in the lower-right corner on KDE Wayland. Closing to the tray on KDE Wayland removes the window from the taskbar and Alt+Tab. Choose Quit to exit.

## Download

Pick your computer below. For Linux, [choose your distribution](https://github.com/SoloSaftis/Snagster/blob/__TAG__/README.md#install-on-linux-x86-64).

| Your computer | Download | Then |
|---|---|---|
| 🪟 **Windows** 10 or 11 | **[⬇️ Download for Windows](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-windows-x64-portable.zip)** | Open the downloaded folder and double-click **Snagster** |
| 🪟 **Windows**, Microsoft Store | **[Get it from the Microsoft Store](https://apps.microsoft.com/detail/9MVZGNTS547Z)** | Click **Get**; no security warning, and the Store keeps it up to date |
| 🍎 **Mac** with Apple chip (M1 or newer) | **[⬇️ Download for Mac](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-macos-arm64.zip)** | Open the download and drag **Snagster** to Applications |

### Native Linux packages (x86-64)

Download the package below, open a terminal in Downloads and run the matching command. Your package manager installs the required libraries. Use the same command with a newer download to upgrade.

| Distribution | Download | Install from Downloads |
|---|---|---|
| Debian 13+ or Ubuntu 24.04+ | [DEB](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-linux-x86_64.deb) | `sudo apt install ./Snagster-linux-x86_64.deb` |
| Fedora 40+ | [RPM](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-linux-x86_64.rpm) | `sudo dnf install ./Snagster-linux-x86_64.rpm` |
| Arch Linux or CachyOS | [Arch package](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-linux-x86_64.pkg.tar.zst) | `sudo pacman -U ./Snagster-linux-x86_64.pkg.tar.zst` |

Use an up-to-date desktop with PipeWire, the desktop portal for your session and the GPU driver for your hardware. Flatpak is optional for older or immutable systems. Native and Flatpak installs use separate settings folders.

### Optional Linux downloads

| Format | Download | Then |
|---|---|---|
| 🐧 **AppImage** | **[⬇️ Download for Linux](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-linux-x86_64.AppImage)** | Right-click the file → Properties → allow running as a program, then double-click it |
| 🐧 **Linux, sandboxed** (Flatpak) | **[⬇️ Download the Flatpak](https://github.com/SoloSaftis/Snagster/releases/download/__TAG__/Snagster-linux-x86_64.flatpak)** | Run `flatpak install --user Snagster-linux-x86_64.flatpak`, then start Snagster from your apps menu |

<a href="https://buymeacoffee.com/solosaftis"><img src="https://cdn.buymeacoffee.com/buttons/v2/default-yellow.png" alt="Buy Me a Coffee" height="50"></a>

If Snagster saves you time, a small tip is a nice thank-you: buy me a coffee. Snagster stays free either way.

## The first time you open it

The app is not signed yet, so your computer may warn you once:

- **Windows** says "Windows protected your PC": click **More info**, then **Run anyway** (the Microsoft Store edition doesn't ask).
- **Mac** says Apple "could not verify" Snagster: click **Done**, open System Settings → Privacy & Security, scroll down and click **Open Anyway**. Then allow Snagster under **Screen Recording**.

## For AI apps

`Snagster-mcp-windows-x64.mcpb`, `Snagster-mcp-linux-x86_64.mcpb` and `Snagster-mcp-macos-arm64.mcpb` are MCP bundles (the Mac one for Apple silicon): AI apps that install bundles (such as Claude Desktop) add Snagster's tools in one step. `server.json` is the listing for the MCP Registry. With the normal download, Settings → AI apps shows the lines to copy instead.
