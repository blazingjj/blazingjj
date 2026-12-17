#!/usr/bin/env bash
# Creates the repo shown in the screenshots: demo-repo.sh <empty directory>
set -euo pipefail

root=$(realpath "$1")
export JJ_CONFIG="$root/config.toml"
cat > "$JJ_CONFIG" <<'TOML'
user.name = "Robin"
user.email = "robin@example.com"
blazingjj.styles.scheme = "catppuccin-mocha"
blazingjj.layout-percent = 48
operation.username = "robin"
operation.hostname = "cafe"
ui.quiet = true
TOML

# Pinned timestamps and seeds keep the ids stable between runs
clock=0
jjt() {
  clock=$((clock + 7))
  JJ_TIMESTAMP=$(date -u -d "2026-01-05 09:00:00 UTC + $clock minutes" +%Y-%m-%dT%H:%M:%S+00:00)
  export JJ_TIMESTAMP JJ_OP_TIMESTAMP=$JJ_TIMESTAMP JJ_RANDOMNESS_SEED=$clock
  jj "$@"
}

jjt git init --no-colocate "$root/origin"
jjt git init --no-colocate "$root/espresso"
cd "$root/espresso"
jjt git remote add origin "$root/origin/.jj/repo/store/git"

mkdir src
cat > README.md <<'TXT'
# espresso

Pulls the perfect shot, from your terminal.
TXT
cat > src/main.rs <<'RS'
mod brew;

fn main() {
    let shot = brew::pull(18.0);
    println!("{shot:?}");
}
RS
cat > src/brew.rs <<'RS'
#[derive(Debug)]
pub struct Shot {
    pub dose: f32,
    pub yield_grams: f32,
}

pub fn pull(dose: f32) -> Shot {
    Shot {
        dose,
        yield_grams: dose * 2.0,
    }
}
RS
jjt describe -m "Pull a first shot"

jjt new -m "brew: Measure the extraction time"
sed -i 's/    pub yield_grams: f32,/&\n    pub seconds: u32,/
  s/        yield_grams: dose \* 2.0,/&\n        seconds: 27,/' src/brew.rs

jjt new -m "grinder: Add grind settings"
sed -i 's/^mod brew;/&\nmod grinder;/' src/main.rs
cat > src/grinder.rs <<'RS'
/// Burr distance in microns.
pub struct Grind(pub u16);

impl Grind {
    pub const ESPRESSO: Self = Self(250);
    pub const FILTER: Self = Self(700);
}
RS
jjt bookmark create main -r @
jjt bookmark track main --remote origin
jjt git push -b main

jjt new main -m "milk: Steam milk for a cappuccino"
cat > src/milk.rs <<'RS'
pub struct Milk {
    pub celsius: f32,
}

pub fn steam(mut milk: Milk) -> Milk {
    milk.celsius = 62.0;
    milk
}
RS

jjt new -m "milk: Add latte art"
cat >> src/milk.rs <<'RS'

pub enum Art {
    Heart,
    Rosetta,
    Tulip,
}
RS
jjt bookmark create latte-art -r @
jjt bookmark track latte-art --remote origin
jjt git push -b latte-art

jjt new main -m "grinder: Dial in by taste"
cat >> src/grinder.rs <<'RS'

pub enum Taste {
    Sour,
    Balanced,
    Bitter,
}
RS

jjt new -m "grinder: Grind finer when the shot is sour"
cat >> src/grinder.rs <<'RS'

impl Grind {
    pub fn adjust(self, taste: Taste) -> Self {
        match taste {
            Taste::Sour => Self(self.0 - 10),
            Taste::Balanced => self,
            Taste::Bitter => Self(self.0 + 10),
        }
    }
}
RS
jjt bookmark create dial-in -r @

jjt new dial-in latte-art -m "Merge dial-in and latte-art"

jjt new -m "brew: Support ristretto"
cat > src/brew.rs <<'RS'
use crate::grinder::Grind;

#[derive(Debug)]
pub struct Shot {
    pub dose: f32,
    pub yield_grams: f32,
    pub seconds: u32,
}

pub enum Style {
    Ristretto,
    Normale,
}

impl Style {
    fn ratio(&self) -> f32 {
        match self {
            Self::Ristretto => 1.5,
            Self::Normale => 2.0,
        }
    }
}

pub fn pull(dose: f32, style: Style, _grind: Grind) -> Shot {
    Shot {
        dose,
        yield_grams: dose * style.ratio(),
        seconds: 27,
    }
}
RS
jjt status > /dev/null
sed -i 's/    Normale,/&\n    Lungo,/
  s/            Self::Normale => 2.0,/&\n            Self::Lungo => 3.0,/' src/brew.rs
jjt describe -m "brew: Support ristretto and lungo"
sed -i 's/brew::pull(18.0)/brew::pull(18.0, brew::Style::Normale, grinder::Grind::ESPRESSO)/' src/main.rs
echo 'Knows ristretto, normale and lungo.' >> README.md
jjt status > /dev/null
