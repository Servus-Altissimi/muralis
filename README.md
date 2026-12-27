# muralis

Rolls new wallpapers from 4chan and reddit and matches them in colour across your monitors, landscape and portrait.

A roll collects thousands of images that fit your screens, looks at the thumbnails, picks a vivid one for the landscape monitors and then portrait ones with the same colours. It also takes an accent colour from the result, so your bar or terminal can follow along.

## Install

You need Rust, `xrandr`, and [xwallpaper](https://github.com/stoeckmann/xwallpaper) or any other command that sets a wallpaper.

```sh
cargo install --git https://github.com/Servus-Altissimi/muralis
```

The first run writes `~/.config/muralis/config.toml`, with every option explained in it.

## Usage

| Command | |
|---|---|
| `muralis` | Roll a new wallpaper for every monitor |
| `muralis --output DP-1` | Only for this one |
| `muralis --profile sky` | From one category of your config |
| `muralis apply photo.jpg` | Set an image of your own |
| `muralis fav FILE`, `unfav FILE` | Keep an image for good, or drop it again |
| `muralis local` | Roll from the ones you kept |
| `muralis block FILE` | Never show this image again |
| `muralis block thread wg/1234567` | Or anything from this thread |
| `muralis block keyword phone` | Or from threads that say this |
| `muralis blocked` | List what you blocked |
| `muralis profiles` | List your categories |
| `muralis shader [NAME]` | A live shader by [wgsl-saver](https://github.com/Servus-Altissimi/wgsl-saver), `off` to stop |

Applied wallpapers stay in `~/.local/share/muralis/wallpapers`, the last 80 by default. Kept ones are next to it in `saved`.

## Categories

Without categories, every roll draws from all your boards and subreddits. With them, each roll picks one, so anime and landscapes never end up side by side:

```toml
[[category]]
name = "scenery"
weight = 2.0
reddit_subs = ["EarthPorn", "SkyPorn"]

[[category]]
name = "night"
hours = [22, 6]
chan_boards = ["w"]
```

`weight` makes one come up more often and `hours` limits it to a part of the day.

## Colours

After every change, `~/.cache/muralis/colors.json` and `colors.lua` hold an accent, a brighter and a dimmer one, a tinted background and foreground, and the six main colours of the picture. The accent is always readable on a dark background.

Hooks in the config run after that, with the image and the output filled in. `MURALIS_SKIP_HOOK=name` leaves one out for a single run.

## Good to know

- Images come straight from the boards you list. `allow_nsfw` filters reddit posts marked over 18; 4chan has no such mark.
- Reddit often sends its login page instead of a listing. That roll then only uses 4chan.
- A config with several machines in it picks the right one by hostname, or by `MURALIS_DEVICE`.
