# **Keyz — Development Roadmap & Technical Specification**

**Project:** Keyz\
**Scope:** Audio Engine, DSP, Keyboard Event Handling, Settings, UI/UX, Desktop Integration, and macOS Compatibility.

The following specification consolidates all the requirements, removes repetitions, and organises them into implementation-ready tasks.

The macOS equivalents are included wherever a Windows-specific behaviour, shortcut, modifier, or desktop feature is mentioned.

# **1. Audio Engine & DSP Improvements**

**Objective:** Make keyboard sounds feel natural, tactile, and physically distinct without requiring additional sound files.

The existing `SliceSource` plays raw, pre-decoded `f32` samples without sufficient variation. Improve it using lightweight DSP applied directly to existing sample buffers.

## **1.1 Per-Keystroke Humanization**

Apply subtle random variation on every initial keypress to prevent repetitive, mechanical-sounding playback.

| Parameter              | Required range        |
| ---------------------- | --------------------- |
| Playback speed / pitch | `0.975–1.025` (±2.5%) |
| Volume                 | `0.93–1.07` (±7%)     |

**Implementation:**

- Apply fresh randomization for each initial keystroke.
- Use linear interpolation resampling inside `SliceSource`.
- Advance the playback position using `pos_f64 += speed_ratio`.
- Interpolate between adjacent samples (`samples[i]` and `samples[i + 1]`).
- Avoid allocating additional sample buffers for pitch variation.

## **1.2 Deterministic Per-Key Character**

Each physical key should have a subtle, consistent acoustic personality.

Apply deterministic pitch and tone shaping based on key identity, row, and physical key size. Combine this with the random humanization above.

| Key group                | Pitch multiplier      | Tone shaping                   |
| ------------------------ | --------------------- | ------------------------------ |
| Spacebar                 | `0.86`                | Low-pass \~2,800 Hz, +15% gain |
| Enter / Return           | `0.90`                | Low-pass \~3,400 Hz, +10% gain |
| Backspace                | `0.92`                | Low-pass \~3,800 Hz, +5% gain  |
| Shift / Ctrl / Alt / Tab | `0.94`                | Low-pass \~4,500 Hz            |
| Number row (1–0)         | `1.04`                | High-pass \~180 Hz             |
| F-keys / Esc             | Slightly higher pitch | Brighter character             |
| Alphanumeric (A–Z)       | `0.97–1.03`           | No additional filtering        |

Additional requirements:

- Use a deterministic hash or physical column-based offset for alphanumeric keys.
- Ensure that keys such as `A`, `S`, `D`, and `L` have slightly different pitch characteristics.
- Keep the variation subtle enough that the keyboard still sounds like one coherent soundpack.
- Use lightweight one-pole IIR filters where appropriate.

Low-pass filter formula:

\\[ y[n]=y[n-1]+\alpha(x[n]-y[n-1]) \\]

\\[ \alpha=\frac{dt}{RC+dt} \\]

## **1.3 Key-Release Audio**

Currently, `KeyRelease` events are ignored. Implement a separate, softer release sound to simulate the keycap returning after a keystroke.

| Parameter                    | Target                    |
| ---------------------------- | ------------------------- |
| Volume                       | 28–38% of key-down volume |
| Pitch                        | 1.12–1.18×                |
| High-pass filter             | \~400 Hz                  |
| Optional sample start offset | 5–10 ms                   |

Requirements:

- Trigger release audio when a key is released.
- Use a lighter, higher-pitched character than the key-down sound.
- Track held keys using `HashSet<Key>`.
- Avoid generating release sounds for keys that were never registered as pressed.
- Handle missing OS release events through modifier/key-state recovery logic.

## **1.4 Polyphony & Audio Limiting**

Prevent distortion and excessive overlapping voices during rapid typing.

- Maximum simultaneous voices: configurable internally, default `16`.
- Support a possible increase to `20` voices after testing.
- When the voice limit is reached, drop or fade out the oldest voice rather than continuously creating new overlapping sinks.
- Apply gentle soft-clipping to the final mixed audio.

Possible soft-clipping functions:

\\[ y=\tanh(x) \\]

Or:

\\[ y=\frac{x}{1+|x|} \\]

Avoid harsh digital clipping during fast typing.

## **1.5 Acoustic Enhancements**

Implement additional audio refinements:

**A. Subtle Stereo Width**

- Introduce slight left-to-right panning based on physical key position.
- Left-side keys: approximately `-0.15`.
- Right-side keys: approximately `+0.15`.
- Keep the effect subtle, particularly for headphone users.

**B. Micro Fade-In / Fade-Out**

- Apply a `1–2 ms` fade-in and fade-out to sample slices.
- Prevent digital clicks and pops at the beginning and end of `[start_ms, duration_ms]`.
- Apply to existing packs, including Creams, eg-oreo, and Glorious Panda.

**C. Cadence-Aware Softening**

- Detect rapid typing bursts.
- Above approximately 80 WPM, subtly reduce consecutive hit volumes by `5–8%`.
- Prevent rapid typing from becoming unnecessarily loud or fatiguing.

**D. Rapid Double-Tap Enhancement**

- Detect repeated taps within approximately `180 ms`.
- Slightly brighten and tighten the second tap.
- Apply particularly to Space, Esc, and Shift.

**E. Instant Soundpack Audition**

- Selecting a soundpack should immediately play one signature keystroke.
- Use Space or Enter as the preview sound.
- The user should hear the pack immediately after selecting it.

# **2. Keyboard Event Handling & Intelligent Sound Behaviour**

**Objective:** Improve how Keyz interprets physical keyboard interactions, including held keys, modifiers, shortcuts, and special keys.

## **2.1 Initial Press, Hold, Repeat & Release**

Implement proper key-state tracking using:

```rust

HashSet<Key>

```

Every key should have three distinct playback states.

| Event                        | Behaviour                                         |
| ---------------------------- | ------------------------------------------------- |
| Initial KeyPress             | Play normal full key-down sound                   |
| Repeated KeyPress while held | Play softer, shorter repeat tick                  |
| KeyRelease                   | Remove key from held state and play release sound |

### **Initial Press**

When a key is not present in `held_keys`:

- Register the key as held.
- Play the normal key-down sound.
- Apply normal per-key DSP and humanization.

### **Held Repeat**

When the same key is already in `held_keys`, treat the event as an OS-generated repeat rather than another initial press.

| Parameter                | Target              |
| ------------------------ | ------------------- |
| Volume                   | 25–35%              |
| Duration                 | 25–35 ms            |
| Pitch                    | Approximately 1.08× |
| Filter                   | Light band-pass     |
| Optional repeat throttle | Every 60–80 ms      |

Requirements:

- Give repeat events their own short, tactile sound.
- Avoid replaying the full sample on every OS repeat event.
- Allow a smooth, controlled repeat character instead of a machine-gun effect.
- Make repeat handling configurable through Settings.

### **Release**

- Remove the key from `held_keys`.
- Play the softer key-up sound.
- Clear its held state properly.

## **2.2 Modifier & Shortcut Handling**

**Problem:** Pressing combinations such as `Ctrl+A` currently produces multiple clacks because every modifier and regular key triggers an independent sound.

Implement intelligent modifier handling.

### **A. Play Modifiers on Release**

Modifiers should not immediately play sounds when pressed.

Instead:

1. On modifier `KeyPress`, register it as held.
2. Track whether another key is pressed while the modifier is held.
3. On modifier `KeyRelease`:
   - If no other key was pressed, play the modifier's normal sound.
   - If it was used in a combination, suppress its release sound.

Apply to:

- Ctrl
- Alt / Option
- Win / Command
- Shift

### **B. Shortcut Suppression**

Introduce a setting:

**Mute Keyboard Shortcuts**

When enabled:

- Suppress sounds for `Ctrl` combinations.
- Suppress sounds for `Alt` combinations.
- Suppress sounds for `Win` / `Command` combinations.
- Keep ordinary `Shift+A` typing audible.
- Avoid multiple modifier sounds during a shortcut.

Examples:

| Shortcut     | Expected behaviour |
| ------------ | ------------------ |
| Ctrl+C       | Muted              |
| Ctrl+V       | Muted              |
| Ctrl+A       | Muted              |
| Alt+Tab      | Muted              |
| Ctrl+Alt+Esc | Muted              |
| Shift+A      | Audible            |
| Shift+B      | Audible            |

### **C. Special Word Deletion Exception**

Even when shortcut suppression is enabled, word deletion should remain audible.

- `Ctrl+Backspace` on Windows/Linux.
- `Option+Backspace` on macOS.

Play a slightly deeper, heavier deletion sound instead of muting the entire interaction.

## **2.3 Stuck Modifier Recovery**

Some system shortcuts and focus changes can cause the OS to drop `KeyRelease` events.

Implement automatic recovery:

- Track the timestamp of held modifiers.
- Automatically expire stale modifier states after approximately 3 seconds of inactivity.
- Reset the state when another `KeyPress` arrives for the same modifier.
- Prevent permanently stuck modifier states from suppressing future sounds.

Apply the same recovery mechanism on Windows and macOS.

## **2.4 Caps Lock Character**

Give Caps Lock different acoustic feedback depending on its toggle state.

| State         | Pitch |
| ------------- | ----- |
| Caps Lock ON  | +8%   |
| Caps Lock OFF | -8%   |

The user should be able to hear whether Caps Lock was activated or deactivated.

## **2.5 Ignore Unwanted Keys**

Do not generate keyboard sounds for non-typing system controls.

Ignore:

- Volume Up / Down
- Mute
- Brightness controls
- Play / Pause
- Media Next / Previous
- Other irrelevant media-control keys

Also ignore Scroll Lock if it is not explicitly supported as a typing sound.

# **3. Operating System Compatibility & macOS-Specific Behaviour**

**Objective:** Ensure Keyz works reliably as a global keyboard-audio utility on both Windows and macOS.

## **3.1 Platform-Specific Modifier Mapping**

Keyz must recognise and display modifiers according to the operating system.

| Internal key                   | Windows               | macOS                                                  |
| ------------------------------ | --------------------- | ------------------------------------------------------ |
| `MetaLeft` / `MetaRight`       | Win                   | ⌘ Command                                              |
| `ControlLeft` / `ControlRight` | Ctrl                  | ⌃ Control                                              |
| `Alt`                          | Alt                   | ⌥ Option                                               |
| `ShiftLeft` / `ShiftRight`     | Shift                 | ⇧ Shift                                                |
| `AltGr`                        | AltGr                 | Option-related behaviour, depending on keyboard layout |
| `Fn`                           | Fn (device-dependent) | Fn / Globe                                             |

Requirements:

- Use OS-specific labels in the visual keyboard.
- Use OS-specific modifier handling in shortcut suppression.
- Do not display Windows terminology on macOS.
- Keep internal key identification separate from displayed labels.

## **3.2 macOS Accessibility & Input Monitoring Permissions**

The global keyboard listener (`rdev::listen`) uses macOS event monitoring through `CGEventTap`.

macOS requires appropriate permissions for global keyboard monitoring.

Implement permission detection on application startup.

**Required permission checks:**

- Accessibility: `AXIsProcessTrusted()`
- Input Monitoring: `CGPreflightListenEventAccess()`

Requirements:

1. Check permissions before starting the keyboard listener.
2. Detect missing or denied permissions.
3. Do not silently fail when keyboard events are unavailable.
4. Display a clear onboarding card explaining which permissions are required.
5. Provide buttons that open the relevant macOS System Settings pages directly.
6. Provide a way to recheck permissions after the user grants them.
7. Handle listener startup and recovery gracefully.

**macOS settings location:**

`System Settings → Privacy & Security → Accessibility`

`System Settings → Privacy & Security → Input Monitoring`

## **3.3 macOS App Sandbox**

Keep macOS App Sandbox disabled for the standard Keyz distribution.

Reason:

- Global keyboard event monitoring requires access that is incompatible with the intended sandboxed application behaviour.
- Keyz must be able to monitor global keystrokes outside its own application window.

Do not enable App Sandbox as part of the macOS build configuration.

## **3.4 Code Signing & Notarization**

Prepare macOS distribution builds properly.

Requirements:

- Support Developer ID code signing.
- Support Apple's notarization process.
- Ensure distributed `.app` and `.dmg` builds can pass Gatekeeper checks.
- Maintain consistent signing identities between releases.
- Avoid unnecessary changes to the signed application identity that could invalidate existing Accessibility or Input Monitoring trust.

**Important:** Unsigned development builds may trigger Gatekeeper warnings and macOS may require users to grant permissions again after application identity changes.

## **3.5 Dock Icon & Menu Bar Behaviour**

Make Keyz behave like a native macOS background utility.

Required behaviour:

- When the main window is visible, use regular application activation behaviour.
- When the window is hidden, switch to accessory activation behaviour.
- Use Tauri's macOS activation policy support:
  - `ActivationPolicy::Regular` — normal application with Dock presence.
  - `ActivationPolicy::Accessory` — background/menu-bar utility without a normal Dock presence.

Expected behaviour:

| Action               | Expected macOS behaviour                    |
| -------------------- | ------------------------------------------- |
| Open Keyz            | Show window and normal application presence |
| Click red X          | Hide window, keep Keyz running              |
| Reopen from menu bar | Show the window again                       |
| Quit from menu bar   | Completely terminate Keyz                   |

The red X must not terminate the keyboard listener or audio engine.

## **3.6 macOS System Shortcuts & Secure Input**

Account for macOS shortcuts that can change focus or interrupt global event monitoring.

| macOS shortcut | Function                              | Keyz behaviour              |
| -------------- | ------------------------------------- | --------------------------- |
| ⌘ + ⌥ + Esc    | Force Quit                            | Suppress combo              |
| ⌘ + Space      | Spotlight                             | Suppress combo              |
| ⌘ + Tab        | App Switcher                          | Suppress combo              |
| ⌃ + ⌘ + Q      | Lock Screen                           | Suppress combo              |
| Fn / Globe     | Emoji, Dictation and system functions | Ignore or handle separately |

Additional requirements:

- Handle missing `KeyRelease` events during focus changes.
- Implement the same approximately 3-second stale modifier recovery used on Windows.
- Account for macOS Secure Keyboard Entry and protected input contexts, where global event monitoring may become unavailable.
- Recover gracefully when event monitoring resumes.
- Never assume that a missing release event means the user is still holding the modifier.

# **4. Settings, Volume & Persistent Configuration**

**Objective:** Introduce proper settings management and ensure user preferences survive application restarts.

## **4.1 Master Volume**

Implement a master volume control.

Requirements:

- Slider range: `0–100%`.
- Apply volume globally across all soundpacks and playback voices.
- Update volume immediately without restarting the audio engine.
- Persist the selected volume.

## **4.2 Global Mute Shortcut**

Implement a global mute/unmute shortcut.

| Platform | Default shortcut   |
| -------- | ------------------ |
| Windows  | `Ctrl + Shift + M` |
| macOS    | `⌘ + ⇧ + M`        |

Requirements:

- Toggle between Active and Muted.
- Work globally, even when Keyz is minimised.
- Update the UI and tray icon immediately.
- Allow the shortcut to be customised later.

## **4.3 Persistent Configuration**

Currently, settings reset when Keyz is closed.

Implement persistent JSON-based configuration.

Store the following:

```json
{
  "active_pack": "default",
  "volume": 80,
  "enabled": true,
  "dsp": {
    "humanization": true,
    "stereo_width": true,
    "cadence_softening": true,
    "key_release": true,
    "repeat_sound": true
  },
  "keyboard": {
    "ignore_key_repeat": false,
    "mute_shortcuts": true,
    "mute_option_shortcuts": false
  },
  "startup": {
    "launch_on_login": false,
    "start_minimized": false
  },
  "window": {
    "compact_mode": false
  }
}
```

This is a proposed configuration structure; adjust fields to match the final implemented settings.

Requirements:

- Save preferences automatically when changed.
- Load preferences on application startup.
- Handle missing or corrupted configuration files safely.
- Provide sensible default values.
- Store configuration in the appropriate OS application-data directory.

| Platform | Configuration location                  |
| -------- | --------------------------------------- |
| Windows  | `%APPDATA%` / Keyz application data     |
| macOS    | `~/Library/Application Support/` / Keyz |
| Linux    | `~/.config/` / Keyz                     |

Use Tauri's platform-appropriate application data directory rather than hardcoding paths.

## **4.4 Startup & Background Behaviour**

Implement:

**A. Auto-start on Login**

- Use the Tauri Autostart plugin.
- Allow users to enable or disable automatic startup.
- Support Windows and macOS login behaviour.

**B. Start Minimized**

- When enabled, launch Keyz in the background.
- Do not automatically open the main window.
- Keep the keyboard listener and audio engine running.

**C. Ignore Key Repeat Toggle**

- Add a setting to ignore OS key-repeat events.
- When enabled, only the initial press and release should produce sounds.
- When disabled, use the distinct hold/repeat behaviour defined in Section 2.1.

## **4.5 Optional Smart Auto-Pause**

Introduce optional automatic muting based on application activity.

Potential conditions:

- Zoom meetings.
- Google Meet.
- Microsoft Teams.
- Discord calls.
- Fullscreen applications.
- Active microphone usage.

Requirements:

- Allow users to enable or disable this feature.
- Automatically mute Keyz when a configured condition is detected.
- Restore the previous enabled/muted state when the condition ends.
- Avoid changing the user's manual mute preference permanently.

**Platform equivalents:**

| Function                       | Windows                    | macOS                             |
| ------------------------------ | -------------------------- | --------------------------------- |
| Detect active applications     | Foreground window APIs     | NSWorkspace                       |
| Detect application focus       | Win32 foreground window    | NSWorkspace frontmost application |
| Detect microphone activity     | Windows audio/session APIs | CoreAudio                         |
| Detect fullscreen applications | Windows window-state APIs  | macOS window/application APIs     |

This feature is optional and should be implemented after the core audio and keyboard functionality.

# **5. UI/UX Redesign**

**Objective:** Replace the current plain vertical list with a cleaner, more interactive interface.

## **5.1 Live Key Tester / Visual Keyboard**

Add a compact interactive keyboard at the top of the main interface.

Requirements:

- Display a visual keyboard layout appropriate to the operating system.
- Highlight keys when they are physically pressed.
- Show a subtle visual release animation when keys are released.
- Allow users to click individual keys to audition their sounds.
- Display the correct OS-specific modifier labels.

Examples:

- Windows: Ctrl, Alt, Win.
- macOS: Control, Option, Command, Shift.

The visual keyboard should reflect actual keyboard activity in real time.

## **5.2 Audio Controls Header**

Create a dedicated audio-control bar at the top of the application.

Include:

1. Master volume slider.
2. DSP / Humanization toggle.
3. Active / Muted switch.
4. Current playback state.

Requirements:

- Keep controls accessible without navigating through Settings.
- Reflect changes immediately.
- Display the current volume percentage using tabular numerals.
- Include a subtle live keystroke indicator or pulse when typing.

## **5.3 Soundpack Cards**

Replace the existing plain vertical soundpack list with a card-based layout.

Preferred layout:

- Two-column grid on suitable window sizes.
- Compact cards when space is limited.
- Responsive layout for different window dimensions.

Each card should contain:

- Soundpack name.
- Short description.
- Relevant tags.
- Preview/test button.
- Selected/active state.

### **Soundpack Search & Filtering**

Support filtering by sound characteristics.

Example tags:

- `clicky`
- `tactile`
- `linear`

Requirements:

- Search soundpacks by name.
- Filter by tags.
- Clearly identify the currently selected soundpack.
- Allow immediate audition through a preview button.
- Automatically play a signature keystroke when a pack is selected.

## **5.4 Settings Drawer / Settings Tab**

Keep the main screen focused on soundpacks and essential audio controls.

Move secondary settings into a dedicated Settings tab or drawer.

Organise settings into categories:

| Category  | Settings                                        |
| --------- | ----------------------------------------------- |
| Audio     | DSP, humanization, release sounds, stereo width |
| Keyboard  | Repeat behaviour, shortcut suppression          |
| Startup   | Auto-start, start minimized                     |
| Behaviour | Auto-pause, ignore media keys                   |
| Interface | Compact mode                                    |
| System    | Permissions, application information            |

Avoid overcrowding the main interface.

## **5.5 Compact / Mini Mode**

Introduce a compact mode for users who want Keyz running without occupying much screen space.

Include only:

- Active / Muted switch.
- Soundpack selector.
- Master volume slider.

Requirements:

- Provide a way to return to the full interface.
- Keep the compact window usable while Keyz runs in the background.
- Preserve the selected soundpack and volume.
- Maintain the same audio behaviour as the full interface.

## **5.6 Visual & Tactile Micro-interactions**

Improve interface feedback without introducing unnecessary animations.

Requirements:

- Buttons should have a crisp approximately `1px` press-down interaction.
- Add subtle live keystroke pulses in the header.
- Use tabular numerals for volume percentages and key counts.
- Provide immediate visual feedback for mute/unmute.
- Use consistent transitions for key presses, releases, and soundpack selection.

## **5.7 macOS Permission Onboarding**

When Accessibility or Input Monitoring permissions are missing, show a dedicated onboarding card.

The card should:

- Explain the missing permission in simple language.
- Avoid technical jargon.
- Provide a button to open the relevant System Settings page.
- Provide a second action to recheck permissions.
- Explain that Keyz cannot detect global keystrokes until the required permissions are granted.

Do not leave the user with a blank or apparently broken application.

# **6. Desktop Integration & OS-Level Polish**

**Objective:** Make Keyz behave like a proper desktop utility rather than an application that needs to remain open in the foreground.

## **6.1 Minimise to System Tray on Close**

Currently, clicking the `X` button terminates Keyz.

Change this behaviour:

- Clicking `X` should hide the main window.
- The application should continue running in the background.
- The global keyboard listener should remain active.
- Audio playback should continue functioning.
- The user should be able to reopen Keyz from the system tray or menu bar.
- Provide an explicit Quit option to terminate the application.

| Function            | Windows      | macOS                     |
| ------------------- | ------------ | ------------------------- |
| Background presence | System Tray  | Menu Bar                  |
| Close window        | Hide to Tray | Hide window, keep running |
| Reopen application  | Tray icon    | Menu bar icon             |
| Completely exit     | Tray → Quit  | Menu bar → Quit           |

## **6.2 Tray / Menu Bar Icon State**

Make the system tray icon reflect Keyz's current state.

Required states:

- **Active:** Normal icon.
- **Muted:** Visually different icon.
- **Disabled:** Appropriate inactive appearance, if different from Muted.

Additional requirements:

- Provide a tooltip showing the current state.
- Clicking the icon should provide access to the main window.
- Include quick mute/unmute functionality.
- Include a Quit option.

## **6.3 Custom Soundpack Importer**

Add soundpack management directly inside Keyz.

Provide two methods:

**A. Open Soundpacks Folder**

- Add a button that opens the existing soundpacks directory in the OS file manager.
- Allow users to manage their soundpack files manually.

**B. Import Soundpack**

- Allow users to select a `.zip` archive or a soundpack folder.
- Import it directly through the interface.
- Validate the imported soundpack structure.
- Handle invalid or incomplete soundpacks with clear error messages.
- Refresh the soundpack list after successful import.
- Make newly imported soundpacks immediately selectable.

| Function                 | Windows                     | macOS                       |
| ------------------------ | --------------------------- | --------------------------- |
| Open soundpack directory | File Explorer               | Finder                      |
| Select ZIP/folder        | Windows file picker         | macOS file picker           |
| Extract ZIP              | Standard archive extraction | Standard archive extraction |

# **7. Audio Device Management & Recovery**

**Objective:** Ensure Keyz continues producing audio when output devices change or the computer resumes from sleep.

## **7.1 Audio Device Switching**

Currently, the audio `OutputStream` may become stale after:

- Connecting headphones.
- Disconnecting headphones.
- Switching to Bluetooth audio.
- Changing the default output device.
- Waking the computer from sleep.

Implement automatic audio-device recovery.

Requirements:

1. Detect audio stream failures.
2. Detect output-device changes where supported.
3. Reinitialise the audio output stream when necessary.
4. Recreate playback sinks after stream reinitialisation.
5. Restore the previous volume and audio configuration.
6. Avoid requiring an application restart.

If `Sink::try_new` fails, handle the failure gracefully rather than allowing Keyz to remain permanently silent.

**Platform equivalents:**

| Function                | Windows                      | macOS                          |
| ----------------------- | ---------------------------- | ------------------------------ |
| Audio output management | Windows Audio APIs / WASAPI  | CoreAudio                      |
| Device-change detection | Windows device notifications | CoreAudio device notifications |
| Output recovery         | Reinitialise output stream   | Reinitialise output stream     |

# **8. Platform Feature Compatibility Matrix**

Use this as the implementation reference when developing the Windows and macOS versions.

| Feature                      | Windows                                | macOS                            |
| ---------------------------- | -------------------------------------- | -------------------------------- |
| Global keyboard monitoring   | `rdev` / low-level hooks               | `rdev` / `CGEventTap`            |
| Keyboard permissions         | Generally no equivalent TCC permission | Accessibility + Input Monitoring |
| Primary shortcut modifier    | Ctrl                                   | Command                          |
| Secondary shortcut modifier  | Alt                                    | Option                           |
| System modifier              | Win                                    | Command                          |
| Configuration storage        | `%APPDATA%`                            | Application Support              |
| Auto-start                   | Login/startup registration             | Login Items                      |
| Background utility           | System Tray                            | Menu Bar                         |
| Hide on close                | Hide to Tray                           | Hide window                      |
| Audio device management      | WASAPI / Windows audio                 | CoreAudio                        |
| Active application detection | Win32 APIs                             | NSWorkspace                      |
| Microphone monitoring        | Windows audio APIs                     | CoreAudio                        |
| Application signing          | Code signing                           | Developer ID + Notarization      |
| Application sandbox          | Not required                           | Keep disabled                    |
| File manager                 | File Explorer                          | Finder                           |
| Modifier labels              | Ctrl, Alt, Win                         | ⌃, ⌥, ⌘                          |

# **9. Suggested Implementation Order**

The features should be developed in stages to avoid introducing multiple audio-engine and OS-integration bugs simultaneously.

1. **Phase 1 — Core Keyboard Event Engine**
   - Initial press, held state and release tracking.
   - Distinct repeat sounds.
   - Modifier handling.
   - Shortcut suppression.
   - Stuck modifier recovery.
   - Caps Lock behaviour.
   - Ignore unwanted media keys.
2. **Phase 2 — DSP & Audio Engine**
   - Micro-randomization.
   - Per-key character.
   - Key-up audio.
   - Polyphony limiting.
   - Soft-clipping.
   - Stereo width.
   - Fade-in/out.
   - Cadence-aware softening.
   - Double-tap enhancement.
3. **Phase 3 — Settings & Persistence**
   - Master volume.
   - Global mute shortcut.
   - JSON configuration.
   - DSP settings.
   - Ignore key-repeat toggle.
   - Auto-start and start minimized.
4. **Phase 4 — UI/UX Redesign**
   - Interactive visual keyboard.
   - Audio controls header.
   - Soundpack cards.
   - Search and filtering.
   - Settings tab.
   - Compact mode.
   - Micro-interactions.
5. **Phase 5 — Desktop Integration**
   - Minimise to tray/menu bar.
   - Tray icon states.
   - Soundpack importer.
   - Audio device recovery.
6. **Phase 6 — macOS Compatibility**
   - Accessibility and Input Monitoring onboarding.
   - Permission checking.
   - Activation policy switching.
   - macOS modifier mapping.
   - Secure Input recovery.
   - Code signing and notarization.
   - macOS-specific testing.
7. **Phase 7 — Optional Smart Features**
   - Meeting-aware auto-pause.
   - Microphone-aware muting.
   - Fullscreen application detection.
   - Additional per-app focus rules.

# **10. Final Acceptance Criteria**

Keyz should be considered ready after the following behaviours have been verified.

- Every physical key has a natural, slightly distinct sound.
- Rapid typing does not produce harsh machine-gun audio.
- Holding a key produces a distinct repeat sound.
- Releasing a key produces a softer release sound.
- Modifier-only presses are audible, but shortcut combinations are handled intelligently.
- Shift-based normal typing remains audible.
- Caps Lock ON/OFF has distinct feedback.
- Word deletion remains audible even with shortcut suppression enabled.
- Media keys do not generate keyboard sounds.
- Rapid typing does not cause excessive clipping or overlapping voices.
- Audio recovers after changing output devices or waking from sleep.
- Volume and preferences survive application restarts.
- Keyz can run in the background.
- Closing the main window does not terminate Keyz.
- Soundpacks can be imported through the UI.
- Windows and macOS display their respective keyboard modifier labels.
- macOS permission failures are clearly explained.
- macOS builds can be signed and notarized for distribution.

**Implementation note:** Keep the core audio engine and keyboard-event logic as platform-independent as possible. Isolate OS-specific functionality such as permissions, activation policies, tray/menu-bar integration, and audio-device notifications behind platform-specific modules.

This will make future Linux support considerably easier without duplicating the entire application.
