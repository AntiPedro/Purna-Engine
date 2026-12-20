<p align="center"><img src="assets/brand/logo.svg" width="96" alt="Purna logo"></p>

# Purna Engine

A Bevy-based 3D game editor and game framework with a Roblox Studio–style workflow
(Instance tree, Explorer/Properties panels, Luau scripting), aimed at both Roblox-like
games and more serious indie 3D games. Project extension: `.purna`.

> **Status: early scaffolding.** The workspace builds, but the Bevy window, editor UI and
> most systems are not implemented yet. See [PROGRESS.md](PROGRESS.md) for the honest state.

## Built on Bevy

Purna Engine is built on top of the [Bevy](https://bevy.org) game engine (MIT / Apache-2.0) and uses
`bevy_egui` and `egui_dock` for the editor UI. Thanks to the Bevy community. See
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

## Build

```
cargo run -p purna_editor
```

## Docs
- [ROADMAP.md](ROADMAP.md) · [CONTRIBUTING.md](CONTRIBUTING.md) · [docs/architecture.md](docs/architecture.md)

## License
MIT
