# Keyz

**Keyz** is a lightweight, open-source desktop app built with **Tauri**, **React**, and **Rust** that plays mechanical keyboard soundpacks in real time as you type anywhere on your OS.

---

## Features

- **Pre-decoded Low-Latency Audio:** Decodes audio files once on startup into shared `f32` PCM buffers and plays zero-copy slices via `rodio` — no per-keystroke disk reads, buffer cloning, or re-decoding.
- **Full Soundpack Format Support:**
  - **Multi-file Mechvibes packs** (`key_define_type: "multi"` with scancode mappings and `null` entries)
  - **Single-file sprite Mechvibes packs** (`key_define_type: "single"` with `[start_ms, duration_ms]` slices)
  - **Simple category packs** (`files` map with `default`, `space`, `enter`, `backspace`)
- **Accurate Mechvibes Scancode Mapping:** Maps `rdev::Key` events directly to IBM PC / Set 1 scancodes used by Mechvibes packs.
- **Dynamic Soundpack Discovery:** Automatically lists all valid packs found in `resources/soundpacks/` (dev) or the bundled `soundpacks/` resource directory.
- **System Tray Sync:** Toggle sound on/off from the tray icon or app window; state stays synchronized via Tauri events.

---

## Project Structure

```text
KEYZ/
├── resources/soundpacks/   # Bundled soundpacks (each folder has config.json + audio)
├── src/                    # React + Vite frontend
│   ├── App.jsx
│   ├── App.css
│   ├── index.css
│   └── main.jsx
├── src-tauri/              # Rust + Tauri backend
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── src/
│       ├── main.rs         # Binary entry point
│       ├── lib.rs          # Tauri commands, state, tray menu & events
│       ├── engine.rs       # Keyboard hook & zero-copy audio playback engine
│       ├── soundpack.rs    # Config parsing, discovery & PCM decoding/slicing
│       └── keymap.rs       # rdev::Key -> Mechvibes scancode mapping
├── docs/commands.md        # Build & dev command reference
└── package.json
```

---

## Prerequisites

### Windows
- **Node.js** 18+
- **Rust** (`x86_64-pc-windows-msvc`, native Windows install — **not** WSL)
- **Visual Studio C++ Build Tools** (MSVC x64/x86 + Windows 10/11 SDK)
- **WebView2 Runtime** (pre-installed on Windows 11)

### macOS
- **Node.js** 18+
- **Rust**
- **Xcode Command Line Tools**
- Grant **Accessibility** and **Input Monitoring** permissions to your terminal (in dev mode) or `Keyz.app` under *System Settings → Privacy & Security*.

---

## Setup & Commands

```powershell
# 1. Install frontend dependencies & Tauri CLI
npm install

# 2. Run in development mode
npm run tauri dev

# 3. Build production installers
npm run tauri build
```

See [docs/commands.md](docs/commands.md) for platform-specific bundle targets (Windows NSIS/MSI and macOS `.app`).

---

## Adding Custom Soundpacks

Place a new folder inside `resources/soundpacks/` containing a `config.json` and its audio files (`.wav`, `.mp3`, or `.ogg`), then restart Keyz. Supported schemas:

- **Simple category format:**
  ```json
  {
    "name": "Custom Switches",
    "volume_modifier": 1.0,
    "files": {
      "default": "default.wav",
      "space": "space.wav",
      "enter": "enter.wav",
      "backspace": "backspace.wav"
    }
  }
  ```
- **Mechvibes multi-file** (`"key_define_type": "multi"`, `"defines": { "57": "space.wav", "28": "enter.wav", "91": null }`)
- **Mechvibes single-file sprite** (`"key_define_type": "single"`, `"sound": "pack.ogg"`, `"defines": { "57": [1000, 120] }`)

---

## License

MIT License
