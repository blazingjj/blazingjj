# Usage

The default keys, by where they work. `?` shows them for the current tab, and
[keybindings.md](keybindings.md) tells how to change them.

## Basic navigation

- Quit with `q` or `Ctrl+c`
- Change tab with `1` to `5` or with `h`/`l`
- Go to the current change with `@`
- Refresh the current tab with `R` or `F5`
- Scrolling in main panel
  - Scroll down/up by one line with `j`/`k` or down/up arrow
  - Scroll down/up by half page with `J`/`K`
- Scrolling in details panel
  - Scroll down/up by one line with `Ctrl+e`/`Ctrl+y`
  - Scroll down/up by a half page with `Ctrl+d`/`Ctrl+u`
  - Scroll down/up by a full page with `Ctrl+f`/`Ctrl+b`
- Change details panel diff format between color words (default) and Git (and a diff pager and diff tool if set) with `w`
- Toggle details panel wrapping with `W`
- Toggle between horizontal and vertical split with whatever key you bind
  `toggle-layout` to, which comes unbound
- Open the context menu for what the tab has selected with `Menu` or a right click
- Open a command popup to run jj commands using `:` (jj prefix not required, e.g. write `new main` instead of `jj new main`)
- A command can name what the tab has selected by a placeholder, so `:new $s` creates a change from the highlighted one and `; :abandon $s` abandons the marked ones:
  - `$selected`, or `$s`: what the tab is about, which is the file in the files tab, the bookmark in the bookmarks tab, the operation in the operation log and the revision everywhere else. In the log it is the marked changes, as the one revset naming them all, whenever the command is prefixed with `;`, the way the built-in operations take them. Several of them are parenthesised, so that a revset written around the placeholder takes the whole set
  - `$revision`: the revision the tab is on, whichever kind of thing it is about, and whatever is marked
  - `$file`, `$bookmark`, `$operation`: the selection of that kind, for a command that only makes sense against one
  - A placeholder is replaced inside the argument holding it, so `-r$s` names the selection as much as `$s` does, and what it stands for is one argument however it reads. A revset can be written around one, as in `$s-`; `$$` is a `$` of its own
  - A command naming something the tab has nothing of is refused rather than run without it

## Log tab

- View change files in files tab with `Enter`
- View how the change evolved in the evolog tab with `v`
- Go to the top/bottom of the visible log with `Ctrl+Home`/`Ctrl+End`
- Read further back in the log with `m`
- Go to the highlighted change's parent with `-` or to its child with `+`,
  choosing which one when there is more than one in view
- Mark the highlighted change with `Space`, and prefix an operation with `;`
  to have it act on the marked changes rather than on the highlighted one
- Display different revset with `r` (`jj log -r`)
- Create new change with `n`, choosing whether it becomes a child of the
  highlighted change or is spliced in before or after it
  (`jj new [--insert-before|--insert-after]`)
  - Create new change and describe with `N` (`jj new -m`)
- Edit highlighted change with `e` (`jj edit`)
  - Edit highlighted change ignoring immutability with `E` (`jj edit --ignore-immutable`)
- Abandon a change with `a` (`jj abandon`)
- Duplicate the marked changes, or the highlighted one, with `D`
  (`jj duplicate`)
- Parallelize the marked changes with `|` (`jj parallelize`), making changes
  that follow each other siblings under the first one's parents
- Rebase with `Ctrl+r` (`jj rebase`), moving the marked changes or `@`, and
  choosing whether the change moves alone, with its descendants or as a whole
  branch, and whether it lands on the selected change or before or after it
- Absorb the highlighted change's diff into its mutable ancestors with `A` (`jj absorb --from`)
- Describe the highlighted change with `d` (`jj describe`)
  - Save with `Ctrl+s`
  - Cancel with `Esc`
- Describe `@` and start a new change on top of it with `c` (`jj commit`),
  whichever change is highlighted
- Set a bookmark to the highlighted change with `b` (`jj bookmark set`)
  - Scroll in bookmark list with `j`/`k`
  - Create a new bookmark with `c`
  - Use auto-generated name with `g`
- Squash the marked changes, or the ones in `@`, into the selected change with
  `s` (`jj squash`)
  - Squash the same way, ignoring immutability, with `S`
    (`jj squash --ignore-immutable`)
- Yank the change ID with `y` and the revision with `Y`
- Git fetch with `f` (`jj git fetch`)
  - Git fetch all remotes with `F` (`jj git fetch --all-remotes`)
- Open the push menu with `p` (`jj git push`), then pick what to push:
  - `r`: the tracked bookmarks on the highlighted change
  - `b`: the same, along with its bookmarks the remote does not have yet
  - `t`: all tracked bookmarks
  - `a`: all bookmarks, new ones included
  - `c`: the highlighted change, under an auto-generated bookmark
  - `n`: the highlighted change, under a bookmark you name

## Files tab

- Open the highlighted file in an editor with `o`
- Untrack the highlighted file with `x` (`jj file untrack`)
- Restore the highlighted file with `r` (`jj restore`)

## Bookmarks tab

- Show bookmarks with all remotes with `a` (`jj bookmark list --all`)
- Create a bookmark with `c` (`jj bookmark create`)
- Rename a bookmark with `r` (`jj bookmark rename`)
- Delete a bookmark with `d` (`jj bookmark delete`)
- Forget a bookmark with `f` (`jj bookmark forget`)
- Track a bookmark with `t` (only works for bookmarks with remotes) (`jj bookmark track`)
- Untrack a bookmark with `T` (only works for bookmarks with remotes) (`jj bookmark untrack`)
- Point the bookmark at the change the selected line stands for with `b`
  (`jj bookmark set`), which settles a conflicted bookmark on that change
- View the highlighted bookmark's change in the log tab with `Enter`
- Create a new change from the highlighted bookmark's change with `n`, choosing
  where it goes (`jj new`)
  - Create a new change and describe with `N` (`jj new -m`)
- Edit the highlighted bookmark's change with `e` (`jj edit`)
  - Edit the highlighted bookmark's change ignoring immutability with `E` (`jj edit --ignore-immutable`)

## Operation log tab

- Select the operation the repo is at with `@`
- Read further back in the operation log with `m` (`jj op log -n`)
- Restore the repo to the highlighted operation with `r` (`jj op restore`)
- Revert the highlighted operation, leaving what came after it in place, with `v` (`jj op revert`)
- Yank the highlighted operation's id to the clipboard with `Y`

## Evolog tab

- View the highlighted version's files in the files tab with `Enter`
- Duplicate the highlighted version as a new change with `D` (`jj duplicate`)
- Yank the highlighted version's revision with `Y`

## Settings tab

- Change the selected setting with `Enter`
- Take it back out of your config with `x`, or by clearing the field the value
  is typed in
- Rebind any key from the `blazingjj.keybinds` row: `Enter` on an action takes
  the next key you press for it, `a` takes one more key beside the keys it has,
  `X` leaves it bound to nothing
- Restyle any element from the `blazingjj.styles` row: `Enter` on an element
  asks what it is drawn in, `b` what it is drawn on, `B`, `D`, `I` and `U`
  toggle bold, dim, italic and underline, `x` takes all of it back out

## Mouse

- Scroll the panels with the wheel
- Click to select, double click a change in the log to mark it
- Right click for the context menu
- Drag the divider to resize the panels
- Drag over the details panel, double click a word or triple click a line to
  copy its text
