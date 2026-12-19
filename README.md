# noiz

![Rust](https://img.shields.io/badge/Rust-stable-dea584?logo=rust)
![Platform](https://img.shields.io/badge/platform-macOS%20·%20Linux-lightgrey)
![License](https://img.shields.io/badge/License-MIT-green)
![Open Source](https://img.shields.io/badge/open%20source-%E2%9D%A4-c4a7e7)
![Audio](https://img.shields.io/badge/audio-pink%20·%20clay%20·%20brown-fab387)

Terminal noise generator for focus and concentration.

Real-time stereo noise synthesis with binaural brainwave presets, rain overlay, and a minimal TUI. Noise and binaural tones are generated in real-time, while rain uses looping wav samples.

![noiz TUI](noiz-3.png)

## Install

Requires [Rust](https://www.rust-lang.org/tools/install) (stable).

```bash
# Install Rust (if you don't have it)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install noiz
git clone https://github.com/Gaurgle/noiz.git
cd noiz
cargo install --path .
```

## Usage

```bash
noiz                    # clay noise (default, 30% vol)
noiz pink               # pink noise
noiz clay               # between pink and brown
noiz brown 45m          # timer, fade out after 45 minutes
noiz brown 1h           # any duration: 30s, 15m, 2h, etc.
noiz pink -v 0.5        # set noise volume (0.0-1.0)
```

Press `t` in the TUI to cycle preset timers (15m, 45m, 1h), or pass any duration via CLI.

Everything else is controlled from the TUI: binaural presets, rain overlay, and all volumes.

## TUI Controls

Navigate with `hjkl` (vim) or arrow keys. Selected parameters are shown with `[brackets]`. Press `i` for an in-app info overlay. The header shows the version, as does `noiz --version`.

### Sources

Source labels highlight the first letter as a keybind hint. The rest lights up in color when active.

| Row | Options | Keys |
|-----|---------|------|
| **noise** | off, pink, clay, brown | `n` cycle, `N` toggle on/off |
| **bin** | off, delta, theta, alpha, beta, gamma | `b` cycle, `B` toggle on/off |
| **rain** | off, light, calm, heavy | `r` cycle, `R` toggle on/off |

Shift toggles remember your last active setting per source.

### Controls

| Row | Range | What it does |
|-----|-------|-------------|
| **noise** vol | 0-100% | Noise volume |
| **bin** vol | 0-100% | Binaural tone volume |
| **rain** vol | 0-100% | Rain sample volume (starts at 25%) |
| **tone** | 30-120 Hz | Binaural carrier frequency (starts at 100 Hz) |
| **mod** | 0-20% | Stereo LFO modulation depth |

### Other keys

| Key | Action |
|-----|--------|
| `t` | Timer presets: 15m → 45m → 1h → off. Fades out + morse "AR" (end of message) signal |
| `h`/`l` or `←`/`→` on the timer row | ±1 minute (select the `tmr` row to tweak) |
| `Shift`+`h`/`l` or `Shift`+`←`/`→` on the timer row | ±1 second |
| `+` / `-` | Master volume ±5% (starts at 75%, shown in the header). Scales all sources and timer tones |
| `Shift` + `+` / `-` | Master tilt ±0.5 dB, up to ±4.5 dB around 1 kHz. Plus is brighter, minus is darker |
| `m` | Mute/unmute (0.4s fade) |
| `p` | Pause: mute and freeze the timer countdown. Press again to resume |
| `c` | Compact mode (no border, no animations, short bars, active source only) |
| `i` | Info overlay |
| `q` / `Esc` / `Ctrl+C` | Quit (750ms fade out) |

## Noise Types

| Type | Description |
|------|-------------|
| **pink** | Energy drops 3 dB/octave (natural, balanced) |
| **clay** | Energy drops 4.5 dB/octave (halfway between pink and brown) |
| **brown** | Energy drops 6 dB/octave (deep, dark, lowpass-filtered for warmth) |

Each noise generator runs independently with its own volume envelope. Transitions between types are seamless with 1.5s crossfade.

## Binaural Presets

Binaural beats are created by playing two discrete sine tones (one per ear) with a slight frequency difference. The brain perceives this difference as a rhythmic pulse. **Requires headphones.**

Presets are completely independent from noise, so you can combine any noise type with any binaural preset.

| Preset | Brainwave | Split | Default carrier | Effect |
|--------|-----------|-------|-----------------|--------|
| **delta** | 1-4 Hz | 2 Hz | 200 Hz | Deep sleep, healing |
| **theta** | 4-8 Hz | 6 Hz | 250 Hz | Meditation, creativity |
| **alpha** | 8-14 Hz | 10 Hz | 300 Hz | Relaxed focus, flow |
| **beta** | 14-30 Hz | 18 Hz | 350 Hz | Active focus, energy |
| **gamma** | 30+ Hz | 40 Hz | 400 Hz | Deep concentration |

Carrier frequency is adjustable (40-400 Hz) via the **tone** control.

## Rain Overlay

Rain samples are layered on top of any noise/binaural combination. Press `r` to cycle through:

| Rain | Description |
|------|-------------|
| **light** | Gentle patter |
| **calm** | Steady rain |
| **heavy** | Downpour |

Samples are loaded from `samples-rain/` next to the binary, or in the current directory. If neither exists (for example after `cargo install` without the samples), rain is silently unavailable, so run noiz from the cloned repo or copy `samples-rain/` next to the binary.

Each sample is turned into a seamless loop once at startup: any baked-in fade-out at the end of the file is trimmed, the audio is resampled to the output device rate (so 44.1 kHz files keep their pitch on a 48 kHz device), and the end of the file is blended into its start with an equal-power (sin/cos) crossfade one tenth of the sample long (between 1 and 5 s), so a 15 s file loops every 13.5 s. Loops louder than -30 dBFS RMS are then turned down to that level so the rain types sit at comparable loudness; quieter samples are left untouched (nothing is boosted). Playback then just reads the loop and wraps. Switching rain types crossfades the old and new rain with 500 ms equal-power envelopes.

## Features

- **Three independent layers**: noise, binaural, and rain with separate volume controls
- **Seamless transitions**: each noise generator has its own 1.5s volume envelope
- **Fade in/out**: 750ms on start/quit, 0.4s on pause, 5s on timer expiry
- **Stereo modulation**: adjustable slow LFO with different phase per channel
- **Binaural beats**: pure discrete L/R sine tones, no channel bleed
- **Rain overlay**: wav samples baked into seamless loops at startup (fade trim, resample to device rate, equal-power crossfade, level normalisation)
- **Master**: volume, tilt around 1 kHz, and a fixed low cut at 25 Hz (48 dB/octave) against rumble
- **Visualizer**: spectrum bars for noise, L/R sweep for binaural, rain drops by intensity
- **Timer**: preset 15m/45m/1h via `t` in the TUI, or any duration via CLI (`30s`, `2h`, etc.). Fades out, plays a morse "AR" (end of message) signal, stays open

## Stack

Rust, [cpal](https://github.com/RustAudio/cpal), [ratatui](https://github.com/ratatui/ratatui), [crossterm](https://github.com/crossterm-rs/crossterm), [hound](https://github.com/ruuda/hound)

## See Also

- [repoz](https://github.com/Gaurgle/repos-cli): terminal dashboard for managing multiple git repos
- [notez](https://github.com/Gaurgle/notez): fast terminal note-taking with fuzzy search
