# 🎹 Keyz

**Keyz** is a lightweight, open-source desktop utility that brings customizable mechanical keyboard audio feedback to your Mac typing experience. Built using Rust and Tauri, Keyz intercepts global keystrokes with ultra-low latency to play synchronized mechanical switch soundpacks.

---

## ⚡ Features

* **Ultra-Low Latency Audio:** Powered by Rust and decoupled event-processing workers to ensure audio feedback triggers with microsecond response times.
* **Custom Soundpacks:** Easily load custom soundpack configurations and `.wav` audio sets.
* **Non-Blocking Architecture:** Decoupled C-event tap listeners prevent UI thread lagging and system-level input stuttering.
* **Open & Free:** Completely open-source, non-commercial, and free for personal use forever.

---

## 🛠️ Architecture & Stack

* **Frontend:** React / Vite / TypeScript (Tauri Webview Interface)
* **Backend:** Rust (Tauri Core)
* **Audio & Input Engine:** `cpal` / `rdev` with custom crossbeam channel workers
* **Target OS:** macOS (Apple Silicon / Intel)

---

## 📋 System Requirements & macOS Permissions

Because Keyz registers a global keyboard event tap to detect keystrokes system-wide, **macOS requires explicit TCC security permissions**.

### Mandatory Permissions:
1. **Accessibility:** Enables global event hooks.
2. **Input Monitoring:** Allows the process to capture keyup/keydown events.

---

Running in Development Mode
To run Keyz locally with live reloading:

```Bash
cargo tauri dev
```
Note for macOS Developers: Ensure the terminal application hosting cargo tauri dev (e.g., Terminal, iTerm2, or VS Code) is granted Accessibility and Input Monitoring privileges under System Settings → Privacy & Security.

📦 Building the Application Bundle
To compile a production .app bundle for your Mac:

``` Bash
npx @tauri-apps/cli build
```
Once the build completes, copy the bundle to your Applications directory:
```
Bash
cp -r src-tauri/target/release/bundle/macos/"Keyz App.app" /Applications/
```
macOS First-Time Launch Instructions:
Open System Settings → Privacy & Security → Accessibility.

Click + and add /Applications/Keyz App.app. Enable the toggle.

Open System Settings → Privacy & Security → Input Monitoring.

Click + and add /Applications/Keyz App.app. Enable the toggle.

Launch the application via Launchpad or Finder (open "/Applications/Keyz App.app").

🗂️ Adding Custom Soundpacks
Soundpacks are stored in JSON configuration format alongside audio samples.
```bash
JSON
{
  "name": "Custom Switches",
  "volume_modifier": 1.0,
  "keys": {
    "default": "default.wav",
    "36": "enter.wav",
    "49": "space.wav"
  }
}
Place custom soundpack folders under src-tauri/soundpacks/.
```
🤝 Contributing
Contributions, bug reports, and pull requests are welcome! Feel free to submit an issue or open a PR to improve soundpack management, reduce latency, or add features.

📜 License
Distributed under the MIT License. Free and open-source for everyone.

## 🚀 Getting Started

### 1. Prerequisites
* [Node.js](https://nodejs.org/) (v18+)
* [Rust](https://www.rust-lang.org/tools/install)
* [Tauri CLI](https://v2.tauri.app/)

### 2. Installation & Setup

Clone the repository and install dependencies:

```bash
git clone [https://github.com/YOUR_USERNAME/keyz.git](https://github.com/YOUR_USERNAME/keyz.git)
cd keyz
npm install
