# Strata Hub

Every Klipper printer on your network in one window, plus one page with every printer camera, like a CCTV system.

![Strata Hub icon](app-icon.png)

Strata Hub is a small app for Windows, macOS, Linux and Android (made with tablets in mind). It works with any Klipper printer running Moonraker, whatever web page it uses: Strata Dashboard, Mainsail or Fluidd. It is not limited to printers running Strata firmware.

## What it does

- **One tab per printer.** Each tab shows that printer's own web page (Strata Dashboard, Mainsail or Fluidd, your pick per printer). Tabs stay loaded, so switching between printers is instant.
- **Tab names you choose.** Double-click a tab (or right-click > Rename) to name it. Two printers of the same model get "K3M" and "K3M 2" automatically until you rename them.
- **Cameras page.** Every camera on every printer, laid out in a grid that sizes itself to how many there are. Each picture is labelled with the printer's name and what it is doing (Printing 42%, Paused, Ready, Offline). Double-click a camera, or use its corner button, to show just that one; Esc goes back.
- **Cycle.** Tick Cycle (bottom left of the Cameras page) and the cameras take turns full size, 10 seconds each, starting with camera 1. Untick it, press Esc or use the corner button to go back to the grid.
- **Find printers for you.** "Find printers on my network" looks for Moonraker on your local network. You can also type an IP address or host name.
- **Status dots.** Each tab has a dot (green ready, blue printing, amber paused or starting, red error, grey offline) and shows the print percentage while printing.
- **Right-click a tab** to rename it, choose which page it shows, look for pages again, reload, open it in your browser, move it left or right, or remove it.
- **Ctrl+1 to Ctrl+9** jump between tabs (Ctrl+1 is Cameras).

Your printers and tab names are saved on your computer and are there next time you open it.

## Install

Download the installer for your computer from the [latest release](https://github.com/A-to-PC/strata-hub/releases/latest):

| Computer | File |
| --- | --- |
| Windows 10 / 11 (64-bit) | `Strata.Hub_x.y.z_x64-setup.exe` (or the `.msi`) |
| macOS (Apple silicon and Intel) | `Strata.Hub_x.y.z_universal.dmg` |
| Linux | `.AppImage` (any distro), `.deb` (Debian, Ubuntu) or `.rpm` (Fedora) |
| Android 7 or newer (tablet or phone) | `Strata.Hub_x.y.z_android.apk` |

The installers are not code-signed yet:

- **Windows** may show "Windows protected your PC". Click **More info**, then **Run anyway**.
- **macOS** may say the app "cannot be opened". Right-click the app, choose **Open**, then **Open** again. macOS also asks for permission to find devices on your local network: allow it, or Strata Hub cannot see your printers.

- **Android** installs from the APK file, not the Play Store: open it on the tablet and allow installs from that app when Android asks. On Android 17 Strata Hub asks to "find, connect to, and determine the relative position of nearby devices": allow it, or it cannot reach your printers.

Windows uses the Microsoft Edge WebView2 runtime, which Windows 10 and 11 already have.

## Cameras

Cameras come from each printer's Moonraker camera list (the same list Mainsail and Fluidd use), so a camera that shows in your printer's web page shows here. MJPEG streams, snapshot cameras and go2rtc streams are shown directly; other camera pages (WebRTC and similar) are shown as the camera's own page.

A note on Kobra 3 Max and other single-core printers: every printer tab keeps its web page connected. On a printer with a very slow processor, a web page connecting in the middle of a print adds load, and on the Kobra 3 Max we have seen that cause a "Timer too close" stop once. If that worries you, remove that printer's tab while it prints, or open it only when you need it.

## What has been tested

Version 0.1.0:

- The network side (finding printers, reading cameras and print status) was tested against two real printers, a Creator 5 Pro and a Kobra 3 Max, and found both in about 9 seconds.
- The window (tabs, renaming, the right-click menu, the cameras page with two live cameras, settings kept after a restart) was tested on Windows in Microsoft Edge's engine, the same one the Windows app uses.
- The Cycle option was tested on Windows in the same engine (two cameras, 10 seconds each, back to the grid).
- The Linux AppImage was run on Ubuntu (under WSL): a printer added by IP address showed its page and its camera.
- Android was tested on an Android 17 tablet emulator: the local network permission, adding a printer by IP address, its Strata Dashboard page and its camera. "Find printers on my network" has not been tried on a real Android tablet yet.
- The macOS build comes from GitHub's build machines and has not yet been tried on a Mac.

If something does not work, please open an [issue](https://github.com/A-to-PC/strata-hub/issues).

## Building it yourself

You need [Node.js](https://nodejs.org) 20 or newer and [Rust](https://rustup.rs). On Linux you also need the WebKitGTK packages listed in [Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/).

```
npm install
npm run tauri dev      # run it
npm run tauri build    # build the installer for this computer
```

Tests: `cd src-tauri && cargo test`.

Strata Hub is built with [Tauri](https://tauri.app) (Rust) and Vue. The network work (probing printers, scanning, reading cameras and status) happens in Rust, so it does not depend on each printer's Moonraker CORS settings.

## Licence

MIT, see [LICENSE](LICENSE). Made by A to PC.
