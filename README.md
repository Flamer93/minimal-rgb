# Minimal RGB

Ultra-lightweight native Windows motherboard & GPU RGB controller built in Rust + Win32 (single `.exe` under 1 MB, ~3 MB RAM in the tray, zero kernel drivers, zero runtime dependencies).

## Download & Run (Windows 10/11 64-bit)

1. Download **`minimal-rgb.exe`** from the [**Latest Release**](https://github.com/Flamer93/minimal-rgb/releases/latest) (or directly from [`release/minimal-rgb.exe`](release/minimal-rgb.exe)).
2. Double-click `minimal-rgb.exe` to open it immediately — no installer required.
3. *(Optional)* To install it as a normal Windows app in your Start Menu & Installed Apps list so you can open it anytime:
   - Open **Settings → Install / Update App**, or
   - Run `minimal-rgb.exe --install` in PowerShell.

## Features

- **Native Motherboard RGB** over USB HID (Gigabyte ITE `IT5711` / `IT5702` / `IT8297`, ASUS Aura USB, MSI Mystic Light USB, ASRock Polychrome USB, plus HID LampArray fallback).
- **User-Mode GPU RGB Sync** via AMD ADL I2C (`atiadlxx.dll`) — supports Gigabyte RX 9000 / RDNA 4 (`0x75`) and legacy RX 6000/7000 GPUs without installing kernel drivers.
- **Two-Color Mode**: Toggle **Use 2 colors** in **Settings** to pick **Color 1** and **Color 2** directly in Settings or with the Lighting tab switcher (splits zones/headers in `Static` and drives dual-color animations).
- **Custom Per-Mode Color Palettes**: Pick up to 5 exact colors per lighting mode (`Static`, `Breathing`, `Flash`, `Double Flash`, `Color Cycle`, `Wave`, `Music Sync`) in **Settings → Mode Colors** — no random rainbow colors.
- **Music Sync Mode** using native Windows WASAPI loopback audio capture — reacts smoothly to system audio & bass beats across motherboard and GPU using your chosen colors.
- **Light & Dark Mode**: Live-switchable `System`, `Dark`, and `Light` themes in **Settings**.
- **System Tray Persistence**: Close button (`X`) minimizes cleanly into the Windows tray overflow menu instead of exiting, with optional **Start with Windows**.
- **Per-Header Control & Custom Names**: Enable/disable individual headers, rename headers to match your build (e.g. *Top Fans*, *AIO Pump*), override colors per header, set 5V ARGB LED counts, and calibrate 12V RGB wire order.
- **Full CLI Support**: `--detect`, `--apply`, `--color #RRGGBB`, `--brightness 0-100`, `--mode <mode>`, `--off`, `--minimized`, `--install`, `--uninstall`, `--licenses`.

## Typeface

The interface is set in [Russo One](https://fonts.google.com/specimen/Russo+One) by Jovanny Lemonad, used under the [SIL Open Font License 1.1](crates/rgb-app/assets/fonts/OFL.txt). The font file is embedded unmodified in the executable and loaded for this app only when it starts, so nothing is installed on your PC and there is no second file to keep next to the `.exe`. Run `minimal-rgb.exe --licenses` to print the licence.

## Building from Source

```powershell
cargo test --workspace
cargo build --release
```

The standalone executable is written to `target\release\minimal-rgb.exe`.
