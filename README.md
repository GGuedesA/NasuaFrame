# NasuaFrame

A lightweight, open-source desktop companion for Warframe players, for Windows and Linux.

**Status:** early development, usable on Windows. Linux builds exist but are less tested.

## Install

Download the latest installer from the
[Releases page](https://github.com/GGuedesA/NasuaFrame/releases/latest):
`-setup.exe` for Windows, `.AppImage` or `.deb` for Linux. The app updates itself after that.

The installer isn't code-signed, so Windows SmartScreen may warn you. Click
**More info**, then **Run anyway**.

## Why this project exists

NasuaFrame is first of all a learning project. I'm using it to learn Rust and to practise
the fundamentals of building real software end to end: a clean project structure, tests,
linting, CI/CD, signed releases with automatic updates, cross-platform support and
translations.

The goal is to do these things properly, even where a quick hack would work, and to
end up with a tool that I and others actually use. Expect the code to
change as I learn. Feedback, suggestions and pull requests are welcome.

## Features

- **Market alerts:** filters per item, with buy or sell, price limit, rank, subtype,
  platform and trader status. Each filter shows the best 5 orders on warframe.market
  right now, and a desktop notification pops up when a new order makes that list.
- **Copy the whisper:** one click copies the in-game message for an order.
- **Price check:** search an item to see its best 5 sell and buy orders and what it
  traded for in the last 48 hours.
- **Relic reward prices (Windows):** on the relic reward screen, each card shows its
  platinum price and ducats, and the most valuable one is marked. Turn it on in settings.
- The app is in English and Portuguese, with item names in the chosen language. Other
  languages still need translating.
- Runs in the tray, updates itself.

### Relic reward prices

- Run the game in borderless window mode, on your primary monitor, with the default
  interface scale.
- The app reads the game's debug output to know when the reward screen opens, then
  reads the item names from a screenshot of that part of the screen with the Windows
  text recognition. Screenshots are never saved. It doesn't read game memory or
  touch the game's input.
- The game can be in any language that has a Windows text recognition pack installed.
  English and the Windows language usually are. Others can be added in Windows
  Settings, under Time & language, Language & region.

## Planned

- Relic reward prices on Linux
- Active void fissures and relics
- More app languages

## Known issues

- Switching the app language can break the layout around the decorations, because
  words in the other language are longer or shorter.
- Updates are too quiet: a new version only shows up as a small line in the app,
  which is easy to miss.

## Development

Requirements: [Rust](https://rustup.rs) (stable), Node LTS, pnpm, and the
[Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS.

```sh
pnpm install
pnpm tauri dev
```

Release installers are built and signed by GitHub Actions. To build an installer locally
without the updater signing key, turn off the updater artifacts for that build:

```sh
pnpm tauri build -c '{"bundle":{"createUpdaterArtifacts":false}}'
```

## License

[Apache-2.0](LICENSE)

## Disclaimer

NasuaFrame is not affiliated with or endorsed by Digital Extremes or warframe.market.
Warframe is a trademark of Digital Extremes.
