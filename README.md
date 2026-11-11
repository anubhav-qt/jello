# Jello

A music studio you play with your computer keyboard. No MIDI needed.
macOS and Windows.

![Jello playing jellybean](docs/media/jello.png)

## Listen

**jellybean**, made fully in Jello: [play it](docs/media/jellybean.mp4) (4:26)

## What's inside

- Chords on the left hand, melody on the right
- Synth, sampled piano and drums, and a plucked guitar
- Loops, tracks and sections that build a whole song
- Mixer with effects, and Render WAV
- Jello AI, a helper in the side rail

## Run it

Needs [Rust](https://rustup.rs), Node (see `.nvmrc`) and the
[Tauri prerequisites](https://tauri.app/start/prerequisites/).

```bash
nvm use
npm install
npm run tauri dev
```

## Docs

[Design and roadmap](docs/design.md) · [Decisions](docs/adr/README.md)

## License

[GPL-3.0](LICENSE)
