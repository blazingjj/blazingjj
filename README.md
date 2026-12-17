<div align="center">

<img alt="blazingjj logo" src="docs/logo.png" width="200" height="200">

# blazingjj

**A TUI for [Jujutsu/jj](https://github.com/jj-vcs/jj)**

[![crates.io](https://img.shields.io/crates/v/blazingjj)](https://crates.io/crates/blazingjj)
[![License](https://img.shields.io/crates/l/blazingjj)](LICENSE)

[Setup](#setup) · [Keys](docs/usage.md) · [Configuration](docs/configuration.md) · [Changelog](CHANGELOG.md)

<img alt="Creating, describing and rebasing a change, then undoing the rebase from the operation log" src="docs/screenshots/demo.gif">

</div>

## Features

### Reshape your history

Create, describe, squash, rebase, absorb or abandon changes with a key each.
Mark several with `Space` and prefix a key with `;` to act on all of them.

<img alt="Rebasing two marked changes in the log tab" src="docs/screenshots/rebase.png">

### See everything jj knows

<table>
<tr>
<td width="50%"><b>Files</b>: what a change touches, conflicts included<br><br><img alt="Files tab" src="docs/screenshots/files.png"></td>
<td width="50%"><b>Bookmarks</b>: local and remote, tracked or not<br><br><img alt="Bookmarks tab" src="docs/screenshots/bookmarks.png"></td>
</tr>
<tr>
<td><b>Evolog</b>: how a change came to be, version by version<br><br><img alt="Evolog tab" src="docs/screenshots/evolog.png"></td>
<td><b>Operation log</b>: restore the repo to any point, or revert one operation<br><br><img alt="Operation log tab" src="docs/screenshots/op-log.png"></td>
</tr>
</table>

### Make it yours

Pick one of ten color schemes or style every element yourself, rebind any key,
and render diffs with [delta](https://github.com/dandavison/delta) or another
pager. All of it can be changed from the settings tab, without a restart.

<img alt="The log tab in Catppuccin Latte, Solarized Dark, Solarized Light and Tokyo Night" src="docs/screenshots/schemes.png">

<details>
<summary>The settings tab</summary>
<br>
<img alt="Settings tab" src="docs/screenshots/settings.png">
</details>

### And also

- **Mouse support**: click, scroll, resize, right click for a context menu
- **Any jj command**: run it with `:`, or with `!` if it needs the terminal
- **Help** for the current tab, always a `?` away

## Setup

Make sure you have [`jj`](https://martinvonz.github.io/jj/latest/install-and-setup) 0.42.0 or newer installed first.

- With [`cargo binstall`](https://github.com/cargo-bins/cargo-binstall): `cargo binstall blazingjj`
- With `cargo install`: `cargo install blazingjj --locked` (may take a few moments to compile)
- With pre-built binaries: [View releases](https://github.com/blazingjj/blazingjj/releases)

To build and install a pre-release version: `cargo install --git https://github.com/blazingjj/blazingjj.git --locked`

> [!NOTE]
> Want to try unreleased changes without compiling them yourself? We have
> a nightly build of the main branch along with a dev preview branch that
> contains features that are still rough around the edges, waiting for review or
> might even get dropped in the future. The prereleases carry pre-built
> binaries for the same platforms as a real release, rebuilt and replaced in
> place and they are not published to crates.io.
>
> - [`nightly`](https://github.com/blazingjj/blazingjj/releases/tag/nightly):
>   `main`, rebuilt every night.
> - [`dev-preview`](https://github.com/blazingjj/blazingjj/releases/tag/dev-preview): the `dev`
>   branch, rebuilt on every push.
>
> These are previews for testing only, their tags move and carry no source, so
> don't pin anything to them.

## Configuration

All options are set through your jj config, like `jj config set --user blazingjj.diff-format "color-words"`,
or from the settings tab (`0`). See [configuration.md](docs/configuration.md) for what there is to set
and [keybindings.md](docs/keybindings.md) for changing the keys.

## Usage

To start blazingjj for the repository in the current directory: `blazingjj`

To use a different repository: `blazingjj --path ~/path/to/repo`

To start with a different default revset: `blazingjj -r '::@'`

To use a different `jj` binary: `blazingjj --jj-bin ~/bin/jj` (or set `JJ_BIN`)

To start even though the `jj` version check fails: `blazingjj --ignore-jj-version`

## Key mappings

See all key mappings for the current tab with `?`, or in [usage.md](docs/usage.md).

## Related Projects

 * [blazingjj.nvim](https://opencommit.eu/sejo/blazingjj.nvim) -- A Neovim plugin that provides a floating window interface for blazingjj

## Development

### Setup

1. Install Rust and [`jj`](https://martinvonz.github.io/jj/latest/install-and-setup)
2. Clone repository
3. Run with `cargo run`
4. Build with `cargo build --release` (output in `target/release`)
5. You can point it to another jj repo with `--path`: `cargo run -- --path ~/other-repo`

### Logging/Tracing

blazingjj has 2 debugging tools:

1. Logging: Enabled by setting `BLAZINGJJ_LOG=1` when running. Produces a `blazingjj.log` log file
2. Tracing: Enabled by setting `BLAZINGJJ_TRACE=1` when running. Produces `trace-*.json` Chrome trace file, for `chrome://tracing` or [ui.perfetto.dev](https://ui.perfetto.dev)

### Screenshots

Record the screenshots in this README anew with `docs/screenshots/record.sh`, which needs
[vhs](https://github.com/charmbracelet/vhs), ffmpeg and ImageMagick.

## Release process

Create a release commit using [cargo
release](https://github.com/crate-ci/cargo-release), e.g. `cargo release
minor`, then open a PR and after it has been merged, create a GitHub release
