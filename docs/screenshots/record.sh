#!/usr/bin/env bash
# Records the screenshots of the README: record.sh
# Needs vhs, ffmpeg and ImageMagick. Records target/release/blazingjj, or $BLAZINGJJ.
set -euo pipefail

here=$(dirname "$(realpath "$0")")
blazingjj=$(realpath "${BLAZINGJJ:-$here/../../target/release/blazingjj}")

home=$(mktemp -d)
trap 'rm -rf "$home"' EXIT
mkdir "$home/bin" "$home/out"
ln -s "$blazingjj" "$home/bin/blazingjj"
cp "$here"/*.tape "$home/out"

# record <tape> [<color scheme>], from a repo nothing has been done to yet
record() {
  rm -rf "$home/src"
  mkdir "$home/src"
  "$here/demo-repo.sh" "$home/src"
  if [[ -n ${2:-} ]]; then
    sed -i "s/^blazingjj.styles.scheme = .*/blazingjj.styles.scheme = \"$2\"/" \
      "$home/src/config.toml"
  fi
  (
    cd "$home/out"
    HOME=$home JJ_CONFIG=$home/src/config.toml PATH=$home/bin:$PATH \
      vhs --quiet "$1"
  )
}

record demo.tape
record stills.tape

# scheme <color scheme> <vhs theme with the same background>
scheme() {
  cat > "$home/out/scheme.tape" <<TAPE
Set Theme "$2"
Output discard.gif
Source common.tape
Show
Down 2
Sleep 1s
Screenshot scheme-$1.png
Sleep 300ms
TAPE
  record scheme.tape "$1"
}
scheme tokyo-night tokyonight
scheme catppuccin-latte "Catppuccin Latte"
scheme solarized-dark "Builtin Solarized Dark"
scheme solarized-light "Builtin Solarized Light"

cd "$home/out"
magick montage scheme-*.png -tile 2x -geometry 1000x+8+8 -background none schemes.png
rm discard.gif scheme-*.png
for image in *.png; do
  magick "$image" -strip -colors 256 "PNG8:$here/$image"
done
# Dithering costs size and gains nothing on flat colors
ffmpeg -loglevel error -y -i demo.gif -filter_complex \
  "split[a][b];[a]palettegen=max_colors=64[p];[b][p]paletteuse=dither=none:diff_mode=rectangle" \
  "$here/demo.gif"
