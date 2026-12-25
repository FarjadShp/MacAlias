<div align="center">

<img src="assets/logo.png" width="160" alt="MacAlias logo">

# MacAlias

**Open macOS Finder aliases on Windows, straight in File Explorer.**

![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0067C0)
![Rust](https://img.shields.io/badge/built%20with-Rust-orange)
![License](https://img.shields.io/badge/license-MIT-green)

English | [فارسی](README.fa.md)

<img src="assets/screenshot.png" width="420" alt="MacAlias main window in dark mode">

</div>

## Why?

If you organize an external drive on a Mac using aliases, those aliases are useless on Windows. MacAlias reads the alias, finds the target on your drive and takes you there. No built-in file browser, no heavy runtime.

## Features

- **Opens folder and file targets.** Folders open in the current Explorer window, so **Back** keeps working.
- **Drive-letter independent.** The drive is matched by its volume name.
- **Finds moved folders.** A unique match opens directly, a weaker one asks first, ambiguous ones are never guessed.
- **Convert to Windows shortcut** from the right-click menu.
- **Hide Mac clutter** (`._*` and `.DS_Store`) without hiding your other hidden files. Run it manually, from the right-click **Refresh** menu, or automatically when the drive is connected.
- **Light and dark theme**, following Windows.
- **Never modifies your alias files.**

## Installation

Download from the [Releases](../../releases) page:

| File | Description |
|---|---|
| `MacAlias-Setup.exe` | Per-user installer, lets you choose the folder, no admin needed |
| `MacAlias-Portable.zip` | Unzip, run `MacAlias.exe`, click **Register File Association** |

> The binaries are not code-signed. If SmartScreen warns you, choose **More info → Run anyway**.

## Usage

| I want to… | Do this |
|---|---|
| Open an alias | Right-click → **Open with MacAlias** |
| Make a double-clickable shortcut | Right-click → **Convert to Windows shortcut** |
| Double-click aliases | **Create .alias copies in a folder**, then open the copies |
| Hide `._` files now | Right-click a folder or drive → **Refresh: hide Mac ._ files** |
| Hide them automatically | **Auto-hide when the drive is connected** |

On Windows 11 the right-click entries are under **Show more options**.

Mac aliases usually have no real file extension, so Windows cannot associate them directly. That is why the right-click menu and `.alias` copies exist.

## Limitations

- Supports bookmark-format aliases (`book…mark`), not legacy resource-fork aliases.
- Renamed targets are not tracked.
- Targets on the Mac's internal disk or network shares are not reachable.
- Names containing `: * ? " < > |` may not be found.
- Elevated Explorer windows cannot be controlled.
- Hiding `._` files relies on **Hide protected operating system files** staying enabled.
- Auto-hide runs a small background process that checks for the drive every 5 seconds.

## Build from source

```bash
cargo build --release
makensis installer.nsi   # optional, needs NSIS; copy the exe next to the script first
```

## Credits

Created by **FarjadShp (Ali)** and **Claude**.
The code was written with the help of Claude (Anthropic).

## License

[MIT](LICENSE). MacAlias is not affiliated with or endorsed by Apple Inc.
