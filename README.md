<p align="center">
  <a href="https://tryfis.pages.dev"><img src="docs/images/banner.png" width="880" alt="fis, a browser that keeps to itself"></a>
</p>

<p align="center">
  The privacy-focused, lightest memory-efficient Mac browser.
</p>

<p align="center">
  <a href="https://tryfis.pages.dev"><b>tryfis.pages.dev</b></a> ·
  <a href="https://github.com/heilcheng/fis/releases/latest">Download</a> ·
  <a href="docs/features.md">Features</a>
</p>

<p align="center">
  <a href="https://tryfis.pages.dev/film/fis-demo.mp4"><img src="docs/images/demo.jpg" width="720" alt="Watch fis in 36 seconds"></a>
  <br><sub>Watch fis in 36 seconds</sub>
</p>

## Download

macOS 26 on Apple silicon.

**Homebrew**

```sh
brew install --cask heilcheng/fis/fis
```

**Or by hand**

1. Download the zip from [Releases](https://github.com/heilcheng/fis/releases/latest) and move fis to Applications.
2. Open it once. macOS asks, because fis is free and not notarized: click Done.
3. System Settings, Privacy & Security, Open Anyway. You only do this once.

## Why fis

- **Every site sees a different you.** Fingerprints change per site and per launch. Trackers and ads are blocked. No account, no telemetry.
- **Light.** Under 5 MB. Fastest to open, least memory and idle CPU of the browsers we measured.
- **Reads with you.** Reading mode, PDF mark up, split view. Highlights, notes and books go to your Obsidian vault.
- **Agents, on a leash.** Hand a task to Claude Code, Codex or a local model. It works in its own profile while you watch.

## Build

```sh
git clone https://github.com/heilcheng/fis && cd fis
scripts/build.sh && open target/fis.app
```

Rust and Xcode's command line tools. [How it works](docs/features.md) · [Agents](docs/agents.md) · [Security](docs/security.md) · [Benchmarks](docs/research/browser-benchmarks.md)

MIT licence.
