# Zenith

Webcam gesture-controlled music synthesizer. Wave your hands to play chords, shape sounds, and mix effects in real time.

**[Watch the demo](https://youtu.be/JbsY0DDOqTY)**

## How it works

Your webcam tracks hand position and finger movements via MediaPipe. The Rust audio engine turns those gestures into music — chords, filter sweeps, chorus, tremolo, and more.

```
Webcam → MediaPipe (Python) → UDP → Rust Audio Engine + UI
```

### Controls

**Right hand (primary):**
| Gesture | Effect |
|---------|--------|
| Palm position X/Y | Chord selection on the grid |
| Wrist bend up/down | Filter cutoff sweep |
| Wrist tilt side-to-side | Supersaw detune width |
| Hand close/far from camera | Reverb depth + volume |

**Fingers (extend = ON, curl = OFF):**
| Finger | Effect |
|--------|--------|
| Index | Filter sweep |
| Middle | Chorus (thick 80s doubling) |
| Ring | Tremolo (pulsating volume) |
| Pinky | Stereo widener |

**Left hand (secondary) — FX mixing:**
| Gesture | Effect |
|---------|--------|
| Palm Y | Filter cutoff blend |
| Palm X | LFO rate |
| Wrist bend | Tape drive / saturation |
| Wrist tilt | Sub-oscillator mix |
| Thumb-index pinch | Filter resonance |

**Keyboard shortcuts:**
| Key | Action |
|-----|--------|
| `1`–`9`, `0` | Change key (C through A) |
| `↑` / `↓` | Octave up/down |
| `←` / `→` | Cycle scale |
| `Space` | Toggle drum machine |
| `[` / `]` | Change drum pattern (Techno/Lofi/Trap) |
| `-` / `=` | BPM ±5 |
| `F1` | Performance HUD |

## Quick start

```bash
./run.sh
```

Requires: Rust toolchain, Python 3.10+, webcam.

On first run, the Python venv is created automatically and the MediaPipe hand tracking model is downloaded (~10MB).

## Architecture

```
zenith/
├── crates/
│   ├── zn-engine/    # Audio: synth (supersaw + sub), drums, FX chain, ADSR
│   ├── zn-bridge/    # UDP/msgpack protocol between Python and Rust
│   ├── zn-ui/        # egui: chord grid, expression meters, config panel
│   └── zn-app/       # Binary: wires vision → audio → UI
├── python/
│   └── zenith_vision/  # MediaPipe hand tracking + gesture classification
├── config/             # Grid and preset TOML files
└── run.sh              # One-command launcher
```

## Synth engine

- 5-voice **supersaw** unison per note (detuned sawtooth bank)
- **Sub-oscillator** (sine, one octave below)
- **Tape saturation** (tanh soft-clip)
- **Portamento** between chord changes
- 8-voice polyphony with voice stealing
- 48kHz / 256-sample buffer (~5ms latency)

## FX chain

```
Voices → Low-pass filter → Chorus → Tremolo → Delay → Reverb → Stereo widener → Limiter
```

## Drum machine

Three procedural patterns (no samples — pure synthesis):
- **Techno** — four-on-the-floor, offbeat hats
- **Lofi** — laid-back, sparse
- **Trap** — double-time hats, heavy kick

## License

MIT
