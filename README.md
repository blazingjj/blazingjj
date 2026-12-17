<div class="title-block" style="text-align: center;" align="center">

# blazingjj - A TUI for [Jujutsu/jj](https://github.com/jj-vcs/jj)

<p><img title="blazingjj logo" src="docs/logo.png" width="320" height="320"></p>

Built in Rust with Ratatui. Interacts with `jj` CLI.

</div>

## Features

- Log
  - Scroll through the jj log and view change details in side panel
  - Create new changes from selected change with `n`, as its child or spliced
    in before or after it
  - Mark several changes with `Space` to make them the parents of a new change
  - Go to a change's parent with `-` or its child with `+`
  - Edit changes with `e`/`E`
  - Describe changes with `d`
  - Commit the working copy with `c`
  - Abandon changes with `a`
  - Duplicate a change with `D`
  - Rebase a change with `Ctrl+r`, picking what moves and where it lands
  - Absorb a change's diff into its mutable ancestors with `A`
  - See different revset with `r`
  - Set a bookmark to selected change with `b`
  - Fetch/push with `f`/`p`
  - Squash current changes to selected change with `s`/`S`
  - Yank change ID/revision to the system clipboard with `y`/`Y`
  - See how a change evolved with `v`
- Files
  - View files in current change and diff in side panel
  - See a change's files from the log tab with `Enter`
  - View conflicts list in current change
  - Untrack a file with `x`, restore it with `r`
- Bookmarks
  - View list of bookmarks, including from all remotes with `a`
  - Create with `c`, rename with `r`, delete with `d`, forget with `f`
  - Track bookmarks with `t`, untrack bookmarks with `T`
  - Point a bookmark at the selected line's change with `b`
  - View a bookmark's change in the log with `Enter`
  - Create new change with `n`, edit change with `e`/`E`
- Evolog
  - View the versions a change has had and what the rewrite that produced the
    selected one changed
  - See a change's evolog from the log tab with `v`
  - View a version's files with `Enter`
  - Duplicate a version as a new change with `D`, to recover what a rewrite
    folded away
  - Yank a version's revision to the system clipboard with `Y`
- Operation log
  - View what the repo has been through and what the selected operation did
    to it
  - Read further back with `m`
  - Restore the repo to the selected operation with `r`, or take that one
    operation back with `v`
  - Yank an operation's id to the system clipboard with `Y`
- Details panel: toggle between color words and git diff with `w`, wrapping
  with `W`
  - Render the git diff with [delta](https://github.com/dandavison/delta) by
    toggling on to it, for as long as delta is installed; it is run in the
    colors the app draws a diff in
  - Render the git diff with any other pager by configuring
    `blazingjj.diff-pager`
- Mouse: scroll the panels, click to select, double click a change in the log
  to mark it, drag the divider to resize, right click for the context menu,
  drag over the details panel (or double click a word, triple click a line) to
  copy its text
- Settings
  - Change any of the options below from within blazingjj, without leaving for
    an editor
  - Change the selected setting with `Enter`, take it back out of your config
    with `x` or by clearing the field the value is typed in
  - Rebind any key from the `blazingjj.keybinds` row: `Enter` on an action
    takes the next key you press for it, `a` takes one more key beside the
    keys it has, `X` leaves it bound to nothing
  - Recolor any element from the `blazingjj.styles` row: `Enter` on an element
    asks what it is drawn in, `b` what it is drawn on, `x` takes both back out;
    clearing either field takes just that one out
- Config: Configure blazingjj with your jj config
- Command box: Run jj commands directly in blazingjj with `:`
- Help: See all key mappings with `?`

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

## Release process

Create a release commit using [cargo
release](https://github.com/crate-ci/cargo-release), e.g. `cargo release
minor`, then open a PR and after it has been merged, create a GitHub release
