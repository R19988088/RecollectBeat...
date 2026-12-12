# RecollectBeat

**[English](README.md) · [简体中文](README.zh-CN.md)**

An open-source rhythm gameplay simulator for ReflecBeat : import your
own chart packs and play on your phone or in your browser.

## What it does

- **Faithful gameplay** — judgement, scoring, object motion and the versus CPU are
  reimplemented as a deterministic fixed-step core, verified with synthetic charts and
  frame-step tests.
- **Your charts, everywhere** — charts use the community JSON format. Import song folders or
  zip packs on the device (or in the browser) and play immediately.
- **Touch-native on Android** — nanosecond-resolution touch timing straight into the judgement
  engine, plus optional dual mode for the two-halves feel.
- **Web chart previewer** — drop a chart into the browser to inspect its motion and rendering
  with autoplay, scrubbing, A–B looping and speed control. The viewer is a static build:
  build it yourself (see `viewer/README.md`) and serve `viewer/www` from any static host;
  chart packs, skins and sound packs are imported locally in the page, nothing is uploaded.
- **Skinnable** — the visual layout ships with self-drawn assets; drop in your own skin zip
  and the game re-skins on the spot, no restart required.
- **Fine-tuned feel** — HI-SPEED in 0.1 steps, judgement-caption size and position sliders,
  hit-sound families and judgement vocals, per-device audio offset calibration.

## For developers

The same Rust core (`rbsim` simulation core + `rbrender` wgpu pipeline) drives both the
Android client and the browser previewer, so behaviour is bit-identical across platforms.
Build instructions, the asset contract and the animation format live in the docs:

| Doc                                        | Contents                                               |
| ------------------------------------------ | ------------------------------------------------------ |
| [AGENTS.md](AGENTS.md)                     | Repo layout, build & test commands, contribution rules |
| [docs/assets.md](docs/assets.md)           | Asset inventory, specs and fallback contract           |
| [docs/anim-format.md](docs/anim-format.md) | Imported animation archive format                      |
| [docs/ui-design.md](docs/ui-design.md)     | Player UI design decisions                             |
| [viewer/README.md](viewer/README.md)       | Web previewer: build, serve, deploy                    |

## License

Code is released under the [MIT license](LICENSE). Bundled third-party assets keep their own
licenses (CC0 sound effects under `assets/sfx/`; the IPA-licensed font subset under
`player/app/src/main/assets/fonts/`). This is an unofficial fan project with no affiliation
to KONAMI, and no Konami assets are distributed with it.
