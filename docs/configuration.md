# Configuration

You can optionally configure the following options through your jj config:

- `blazingjj.styles.scheme`: The colors the app is drawn in. One of `catppuccin-mocha`, `catppuccin-macchiato`, `catppuccin-frappe`, `catppuccin-latte`, `solarized-dark`, `solarized-light`, `tokyo-night`, `tokyo-night-storm`, `tokyo-night-moon` or `tokyo-night-day`. Without one, the terminal's own colors are used
  - A scheme says what the sixteen colors of the terminal palette look like, and the app draws almost everything in one of the sixteen, so picking one recolors all of it — including the dim text that is otherwise your terminal's `bright black`, which some palettes put too close to the background to read
  - Individual elements can still be given colors of their own under `blazingjj.styles`, which win over the scheme
- `blazingjj.styles.apply-to-jj`: Whether jj is told what to write its own output in, so the log, diffs and operation log match the frame around them. A scheme is, and so are `change-id` and `bookmark`, which jj draws rather than blazingjj and which are drawn in nothing else. Without either, jj is left entirely alone
  - jj names colors rather than giving them — all but a handful of its own `colors` settings name one of the sixteen — so what is handed over is jj's own settings with each name replaced by what the palette makes of it. jj goes on deciding which label is which color
  - It overrides whatever you have set under `colors` yourself, on the grounds that you set that for using jj on the command line. It only reaches the runs blazingjj renders itself: `jj describe` in your editor, a diff tool or a pager handed the terminal stays as you configured it
- `blazingjj.styles.<element>`: How an element of the interface is drawn, as either the foreground color or a table of `fg`, `bg`, `bold`, `dim`, `italic` and `underline`: `jj config set --user blazingjj.styles.hint '{ fg = "#7aa2f7" }'`
  - The elements are `default`, `highlight`, `hint`, `value`, `separator`, `border`, `tab`, `tab-active`, `panel-title`, `heading`, `workspace`, `popup-border`, `popup-title`, `button`, `button-active`, `error`, `warning`, `success`, `change-id`, `bookmark`, `file-added`, `file-modified`, `file-renamed`, `file-copied`, `file-deleted`, `conflict`, `diff-header`, `diff-file-header`, `diff-hunk-header`, `diff-added`, `diff-added-word`, `diff-removed` and `diff-removed-word`
  - `change-id`, `bookmark` and the `diff-*` elements are jj's output rather than blazingjj's, so they reach the screen by being handed to jj, which `blazingjj.styles.apply-to-jj = false` turns off along with the scheme. A channel you say nothing about stays as jj draws it, so the working copy's own change id keeps the brighter tone jj tells it apart by
  - An element that is a kind of another falls back to that one before `default`, unless given its own: `button-active`, the button Enter presses, takes the `highlight`'s colors, `separator` takes the `hint`'s, and `diff-added-word` and `diff-removed-word` take the colors of the line they sit in
  - `default` is what the rest fall back to: an element that says nothing about a color takes `default`'s, and where that says nothing either the terminal's own shows through. So setting `blazingjj.styles.default.bg` gives the whole interface a background, while leaving it unset keeps your terminal's
  - A color is one of the sixteen names (`red`, `bright black`, ...), an `#rrggbb` code, `ansi-color-0` through `ansi-color-255`, or `default` for the terminal's own. Names are read as jj reads them, so `white` is the dim one and `bright white` the bright one
  - The `blazingjj.styles` row of the settings tab opens the list of elements, showing each drawn in its own colors, and changes them one at a time
- `blazingjj.diff-format`: Change the default diff format. Can be `color-words`, `git`, `pager`, `delta`, `summary` or `stat`. Defaults to `color-words`
  - If `blazingjj.diff-format` is not set but `ui.diff.format` is, the latter will be used
  - `delta` needs [delta](https://github.com/dandavison/delta) installed, and falls back to `color-words` without it
- `blazingjj.diff-tool`: Specify which diff tool to use by default
  - If `blazingjj.diff-tool` is not set but `ui.diff.tool` is, the latter will be used
- `blazingjj.diff-pager`: Specify a pager rendering the Git format diff, like [delta](https://github.com/dandavison/delta): `jj config set --user blazingjj.diff-pager '["delta", "--width=$width", "--line-numbers"]'`
  - The pager reads the diff on standard input and writes its rendering to standard output; it must not page, since blazingjj shows the output itself
  - `$width` in an argument stands for the columns the details panel has, which a pager that cannot find out for itself needs to be told
  - Setting it makes `pager` the default format, unless `blazingjj.diff-format` says otherwise, and adds it to what `w` toggles through
  - A delta named here is run as you spelled it out, which is not the `delta` format the app runs itself; both are toggled through where both are there
- `blazingjj.delta.side-by-side`: Whether delta renders a diff in two columns rather than one. Defaults to `false`
- `blazingjj.delta.line-numbers`: Whether delta numbers the lines of a diff it renders. Defaults to `false`
- `blazingjj.styles.apply-to-delta`: Whether delta is run with the colors a diff is drawn in, so that what it renders into the panel matches the rest. Defaults to `true`
  - A syntax theme is the whole of what delta draws a diff in, the tints under the changed lines as much as the highlighting of the text, and it cannot be handed over color by color. So where delta has a theme named after your scheme — `Catppuccin Mocha` for `catppuccin-mocha`, `Solarized (dark)` for `solarized-dark`, and whatever else you have installed for `bat` — it draws the diff by that theme, and only what you set for a `diff-*` element yourself is handed over on top of it
  - Where it has none, it highlights nothing at all, a diff drawn in colors of delta's own choosing sitting in the panel worse than one drawn the way jj's does. What draws it then is `diff-added`, `diff-added-word`, `diff-removed`, `diff-removed-word`, `diff-file-header` and `diff-hunk-header`, in the colors they come to whether you set them or not
  - Turned on, delta is run without reading your git config at all, that being how you have it on the command line; turned off, delta is left entirely to it. Either way this reaches only the `delta` format, not a delta you named as the diff pager yourself
- `blazingjj.editor`: The editor `o` in the files tab opens the working copy's version of the selected file in, like `jj config set --user blazingjj.editor '["code", "--wait", "$file"]'`
  - `$file` in an argument stands for the file to open; an editor whose arguments say nothing about it is given it as the last one
  - Without it, `$VISUAL` and then `$EDITOR` are used
- `blazingjj.editor-mode`: How the editor is run. Can be `terminal` (default), which hands the terminal over to it, or `detached`, which leaves it running on its own, as an editor with a window of its own is
- `blazingjj.editor-url`: What names a file at a revision to an editor that reads revisions itself, like neovim with jj.nvim: `jj config set --user blazingjj.editor-url 'jj://$revision/$file'`
  - Setting it offers opening a file at the revision the files tab shows, with nothing checked out; the URL goes to the editor in place of the file to open
  - `$revision` is the change id, except that a version out of the evolog and a divergent change are named by their commit id, those being what they are found by
- `blazingjj.bookmark-template`: Change the bookmark name template for generated bookmark names. Defaults to `'push-' ++ change_id.short()`
  - If `blazingjj.bookmark-template` is not set but `templates.git_push_bookmark` is, the latter will be used
- `blazingjj.describe-mode`: What describing a change puts up. Can be `popup` (default) for the built-in editor, or `jj` to hand the terminal to `jj describe` and your own editor. Committing goes by it as well, with `jj commit`
- `blazingjj.confirm-push`: Whether a push is shown and asked about before it is sent. Defaults to `true`
  - What is shown is what `jj git push --dry-run` says the push would do, which is worked out from the repo's own record of the remote, without asking it
- `blazingjj.layout`: Changes the layout of the main and details panel. Can be `horizontal` (default) or `vertical`
- `blazingjj.layout-percent`: Changes the layout split of the main page. Should be number between 0 and 100. Defaults to `50`
- `blazingjj.layout-preserve-ratio`: Whether a resized terminal keeps the ratio the tab is split in, so that both panels grow and shrink, rather than the size of the main panel. Defaults to `true`
- `blazingjj.poll-interval`: Seconds between checks for work done outside the app. Set to `0` to only check when asked. Defaults to `1`
  - What is found is picked up while the terminal window has no focus; while it has focus, the status bar's `R: refresh` hint turns red instead, as refreshing what is being read moves it
  - A terminal that does not report focus changes counts as always focused, so there the hint is all you get

Example: `jj config set --user blazingjj.diff-format "color-words"` (for storing in [user config file](https://martinvonz.github.io/jj/latest/config/#user-config-file), repo config is also supported)

The settings tab (`0`) does the same from within blazingjj. It shows what your
configuration says now, whichever file it comes from, and writes to the user
config file; a setting that comes from anywhere else has to be changed there.
Its `blazingjj.keybinds` row opens the keybindings, which are changed there one
action at a time; [keybindings.md](keybindings.md) says what they are
and how to write them out yourself.
