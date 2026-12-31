# Configuration reference

English · [Русский](CONFIG.ru.md)

Everything the settings window changes is a key in a plain JSON file; editing the file by hand
works the same and is picked up live. A key with a bad value falls back to its default (the rest
of the file is kept), unknown keys are ignored: `yami-shell config check` lists both.

| File | Owner | Edit by hand |
|---|---|---|
| `~/.config/yami/shell.json` | the shell; yami-files, yami-view and `yami recolor` read the look from it (supports JSONC `//`, `/* */` comments and trailing commas) | yes, live |
| `~/.config/yami/conf.d/*.json`, `*.jsonc` | **you**: modular drop-in overrides layered alphabetically on top of `shell.json` (`yami config split` / `merge` / `files`) | yes, live |
| `~/.config/yami/files.json` | yami-files | yes (read at start) |
| `~/.config/yami/style.json`, `style.<module>.json` | the look of every module (the shell writes it from settings → style) | yes |
| `~/.config/yami/scripts/` | **you**: bar modules and widgets from scripts | yes |
| `~/.config/yami/themes/`, `templates/` | **you**: saved themes, recolouring templates | yes |
| `~/.config/niri/config.kdl` | **you**: yami only adds one include line at its top (`yami niri connect`), what you write below it wins | yes |
| `~/.config/yami/niri/yami.kdl` | the shell: what that line brings, the parts below that are on in settings → system → niri | no, rewritten |
| `~/.config/yami/niri/base.kdl` | the shell: yami's niri look (input, layout, animations, window rules, environment) | no, rewritten |
| `~/.config/yami/niri/binds.kdl` | the shell (settings → keys) | no, rewritten |
| `~/.config/yami/niri/rules.kdl` | the shell (windows, look, games) | no, rewritten |
| `~/.config/yami/niri/colors.kdl`, `cursor.kdl` | `yami recolor` | no, rewritten |
| `~/.config/yami/niri/outputs.kdl` | the shell (settings → screens) | no, rewritten |
| `~/.config/hypr/hyprland.lua` | **you**: under Hyprland yami adds one line at its top (`yami hypr connect`), what you write below it wins | yes |
| `~/.config/yami/hypr/` | the shell: `yami.lua` (that line runs it: the parts that are on and the autostart), `look`, `rules`, `binds`, `monitors`; `colors`, `cursor` from `yami recolor`. Each as `.lua` and as `.conf` for Hyprland before the Lua config | no, rewritten |
| `/var/lib/yami-greet/look/` | the shell: what the login screen is drawn from (`look.json`: palette, language, monitors, layouts; `wall.png`: the wallpaper), yours since the install | no, rewritten |
| `/var/lib/yami-greet/log/` | the login screen: `greet.log` (its starts, niri's messages), `last` (how the last start went) | no, read with `yami login status` / `log` |
| `~/.local/state/yami/palette.json` | the shell: the derived palette other apps are coloured from | no |
| `~/.config/xdg-desktop-portal/niri-portals.conf` | the shell (settings → services); kept as is once it no longer starts with `# yami:`; `hyprland-portals.conf` and `sway-portals.conf` the same when those are installed | through the settings |
| `~/.local/state/yami/install.json` | the installer and `tools/deploy.sh`: version, commit, source, components | no |
| `~/.local/state/yami/update.json` | the last update check | no |

## The terminal

`yami` is the same binary as `yami-shell` (a link in `~/.local/bin`): without a command it
prints the help instead of starting the shell. `yami help <command>` explains one command.

```sh
yami open settings:updates                # a panel: launcher clipboard emoji settings[:tab] power lock walls screenshot cal sound media net bt sys profile tray weather privacy
yami palette | yami palette ash | yami palette '#3a9fd0' | yami palette wallpaper
yami palette show | yami palette export NAME   # every colour with its hex (the {{names}} of templates); the palette as a saved theme
yami wallpaper ~/Pictures/x.png           # no path: the palette's pixel wallpaper
yami wallpaper --output DP-2 ~/y.png      # one monitor only; no path: the common wallpaper again
yami msg fireworks                        # the New Year show, any time
yami restart                              # restart the shell (refuses while a game has focus; --force)
yami status                               # shell, portal, the compositor, last update check
yami doctor                               # programs, D-Bus services, config: what is missing and what it costs
yami doctor games                         # ntsync, gamemode, MangoHud: what is there, one command for the rest
yami log [-f] [-n N] [--source X] [--level L]  # the common log by time: shell, agents, modules, compositor, portals, updates (L: error, warn, info, debug); files in ~/.local/state/yami/log, 1 MB each and one older
yami log ... [--since 30m|2h|3d] [--grep TEXT] [--copy | -o FILE]  # for a time, by words; to the clipboard or a file, without secrets
yami log debug [on|off] | clear | path    # write every step down (off by default); empty yami's logs (older lines of the system journal are not shown any more); where they are
yami report [-o FILE]                     # versions, doctor, the common log, this boot's journal, configs in a tar.gz for an issue (secrets scrubbed)
yami setup [STEP]                         # the first-run setup again: language, look, bar, keys, niri, modules (STEP: niri, modules…)
yami ocr FILE [--lang eng+rus] | --setup  # text from an image, the same recognition as «text» in the screenshot overlay (needs tesseract); --setup downloads the languages of the shell and the system into ~/.local/share/yami/tessdata
yami theme export FILE | import FILE|URL  # the look as one file: palette, effects, fonts, bar, widgets, wallpaper (never commands); an imported theme is kept in your themes, a URL must be https
yami theme save [NAME] | list | apply NAME | remove NAME   # your themes in ~/.config/yami/themes (settings → colours → themes); save with no name names it after the palette
yami templates [force NAME]                # render your templates and print what came out of each (force overwrites one changed by hand)
yami backup [save [LABEL] | restore FILE] # backups of every setting in ~/.local/share/yami/backups (one a day by itself; settings → backups)
yami icons [NAME | auto | add PATH | remove NAME]   # icon sets: list them, switch (auto: the system's), install your own from an archive or a folder into ~/.local/share/icons, or remove one of your own (to the trash)
yami cursor [NAME | yami | system | size N | add PATH | remove NAME]   # cursors: the yami pixel one, any installed set, system (leave alone); the size; your own set
yami export FILE | import FILE [--yes]    # every setting as one file; niri/user.kdl, custom keys and bar scripts only with --yes; before an import the current state goes to ~/.local/state/yami/before-import-*.json (undo: yami import that file --yes)
yami login sync                           # give the login screen the shell's look now (the shell does it on every change)
yami login status | log | preview         # the login screen: installed, greetd enabled, its last start; its log; it over the desktop (password yami or Esc)
yami clean [--dry-run] [--all]            # remove the build cache (yami-niri sources, the shell's target, prebuilt downloads: gigabytes); --all also drops thumbnails and caches; --force also drops a tree with your patch work
yami version                              # every part with the installed commit
yami update [check|apply|list|to X.Y.Z|rollback|status|log|need]
yami msg <command>                        # raw shell command (yami help msg)
yami msg launcher TEXT                    # the launcher with the text typed in: ?setting, /file, >command (for a key)
yami msg bright up|down|+N|-N|N           # brightness: the laptop screen, else the monitor in focus over DDC/CI (the brightness keys)
yami msg control                          # the control center (Mod+A)
yami msg timer 10m tea                    # a timer (10m, 1h30m, 1:30); off drops them all. The same by typing «10m tea» in the launcher
yami msg pick-color                       # colour picker: the hex of a point on the screen goes to the clipboard
yami msg emoji                            # pixel emoji picker (Mod+Period)
yami msg autorotate                       # toggle auto-rotation via iio-sensor-proxy
yami msg touchpad on|off                  # show touchpad status OSD
yami-shell config list                    # every key = value; * marks what differs from the default
yami-shell config files | split | merge   # inspect conf.d/ drop-ins, split shell.json into clean files, or merge back
yami-shell config get dockPins
yami-shell config set dockSide '"left"'   # VALUE is JSON; a bare word is taken as a string
yami-shell config set animSpeed 0.7
yami-shell config reset dockSide          # one key back to its default
yami-shell config reset                   # the whole file (the old one is kept as .json.bak)
yami-shell config check                   # bad values and unknown keys
yami-shell config kdl                     # what the shell writes to ~/.config/yami/niri/rules.kdl
yami-shell config lite-auto               # lite mode on if this machine is weak or virtual (the installer runs it)
yami-shell binds list | print | write     # keybindings
yami outside [off [--all]]                # what yami writes outside its own folders, one line each; off takes a backup and lets go of all of it (--all: the compositor line too)
yami niri status | connect [--replace] | disconnect | write    # yami's line in niri's config.kdl
yami hypr status | connect [--replace] | disconnect | write    # the same for Hyprland's hyprland.lua
```

## Hyprland, sway and other compositors

The shell speaks niri's words inside; for the others it translates. It finds out from the session which
compositor it runs in.

| Compositor | Windows and workspaces in the bar and dock | Keys, window rules, look | Screens tab |
|---|---|---|---|
| niri | its IPC | `~/.config/yami/niri` | yes |
| Hyprland | its sockets (`hyprctl`); minimized windows wait on the hidden workspace `special:yami` | `~/.config/yami/hypr`, one line in `hyprland.lua` | yes |
| sway | its IPC; minimized windows go to the scratchpad | your sway config | no |
| others on wlroots (labwc, Wayfire, river, umbriel…) | the `wlr-foreign-toplevel` protocol: one workspace per screen, real minimizing | your config | no |

Under Hyprland the parts of settings → system follow the same switches (`niriLook`, `niriKeys`,
`niriRules`, `niriColors`, `niriScreens`) and the same key table as niri: what Hyprland has no
counterpart for (the overview, niri's columns) is left out. A part that Hyprland rejects shows in its
notification and leaves the rest of your config running. Hyprland 0.55 and newer read `hyprland.lua`;
0.54 and older read `hyprland.conf`, and yami writes every part for it too; 0.57 no longer reads it at all, so yami joins `hyprland.lua` there even when an old `hyprland.conf` is left. The screen share picker,
the privacy curtain over a frozen screen and desk-mode title bars need niri; under Hyprland the curtain
hides every window from the stream instead (`no_screen_share`), and screen sharing goes through
xdg-desktop-portal-hyprland.

The look part brings yami's animations too: windows move and resize on springs like niri's, pop in
quickly, workspaces slide vertically, and the shell's own panels are left to the shell. Until
settings → screens writes Hyprland's own screens part, the screens come from niri's
(`~/.config/yami/niri/outputs.kdl`): the same mode and scale, so pixels stay as sharp as under niri.
Settings → keys marks the keys Hyprland has no action for. Picking a window to hide from streams with a
click needs niri too: under Hyprland type its class (`hyprctl clients`) into settings → windows.
Hyprland drops an app's own minimize button (the request reaches no one), so minimize from the dock or
with the key. yami's part also sets `misc:allow_session_lock_restore`: a shell restarted under the lock screen
takes the lock back, as under niri, instead of Hyprland's «lockscreen app died» screen.

The installer joins Hyprland when it runs inside it, or from a console when Hyprland is installed and
niri is not: it puts in the Hyprland portal instead of niri, skips yami-niri, and adds the one line to
`hyprland.lua`. The login screen still runs inside niri of its own.

**umbriel** keeps its own keys and look; screen sharing goes through its own portal. The starting config calls
another shell, so give yami its start and keys in `~/.config/umbriel/config.toml` (replace the lines with the
same keys; `umbriel config validate` checks the file):

```toml
[general]
autostart = ["yami-shell"]

[keybinds]
"Mod+Space" = { action = "spawn yami-shell msg launcher", repeat = false }
"Mod+Comma" = { action = "spawn yami-shell msg settings", repeat = false }
"Mod+Escape" = { action = "spawn yami-shell msg power", repeat = false }
"Mod+Ctrl+L" = { action = "spawn yami-shell msg lock", repeat = false }
```

## The look of every module

Every module reads `~/.config/yami/style.json`; the yami shell writes that file from its settings
(settings → style), without the shell it is yours. `~/.config/yami/style.<module>.json` (`files`
`view` `play` `shot` `agents` `setup`) holds only what one module does differently. Without any of
them a module is neutral and follows the system's light or dark theme. `YAMI_STYLE` names another
file for one run. The files are reread when they change.

| Key | Values | Meaning |
|---|---|---|
| `preset` | `plain`, `yami` | the base: the smooth or the pixel look; everything below overrides it |
| `accent`, `palette` | `#rrggbb`, a preset id | the colour every tone is derived from |
| `light` | `true`, `false` | absent: as the system |
| `corners` | `notch`, `round`, `square` | panel and button corners |
| `radius` | pixels | panel corner radius with `round` |
| `shadow` | `hard`, `soft`, `none` | shadow under panels |
| `smooth`, `cells`, `bevel` | `true`, `false` | smooth icons and switches; gauges in cells; the light edge on buttons |
| `stroke` | `6`–`24` | line weight of the smooth icons, tenths of a cell; 13 is usual |
| `reveal` | `fade`, `none`, `dither`, `scan`, `noise`, `wipe`, `blocks`, `iris`, `split`, `rain`, `diamond`, `spiral` | how panels appear |
| `font` | a font family | empty: `sans` with `plain`, Tiny5 with `yami` |
| `iconPixel`, `iconTheme` | `true`, `false`; a theme name | app icons |
| `animations`, `animSpeed` | `true`, `false`; a number | on or off, speed |
| `wallpaperCmd` | a command with `{}` | «set as wallpaper» outside the yami shell, e.g. `swww img {}` |
| `lang` | `ru`, `en`, `pt-BR`, `es`, `de`, `fr`, `uk`, `pl` | empty: as the system |
| `colors` | an object of `#rrggbb` | any of `bg` `panel` `surface` `surfaceHi` `codeBg` `border` `dim` `accent` `deep` `glow` `bright` `selection` `text` `textDim` `textFaint` `onAccent` `textHi` `ok` `warn` |

## shell.json

### Colour and look

| Key | Default | Meaning |
|---|---|---|
| `palette` | `"blood"` | preset: `blood` `ash` `sakura` `amber` `venom` `ice` `dusk` `pine` `frost` |
| `accent` | `""` | own accent `#rrggbb`; empty: the preset's |
| `preset` | `"yami"` | the style of every module: `yami` (pixel) or `plain` (smooth), [details](#the-look-of-every-module) |
| `corners`, `shadow` | `""` | `notch` `round` `square`; `hard` `soft` `none`; empty: from the style |
| `styleIcons` | `""` | icons, switches, bullets and snow: `pixel`, `line` (smooth lines); empty: from the style |
| `styleStroke` | `""` | line weight of the smooth icons: `thin`, `bold`; empty: usual |
| `styleGauges` | `""` | gauges and sliders: `cells`, `solid`; empty: from the style |
| `styleBevel` | `""` | the light edge on buttons: `on`, `off`; empty: from the style |
| `radius` | `-1` | corner radius in pixels; `-1`: from the style |
| `colors` | `{}` | your colours over those derived from the accent |
| `tint` | `1.0` | how strongly the graphite takes the accent's hue |
| `glass` | `0.78` | panel opacity, 0.15 (glass) … 1 (solid); lower values are raised to 0.15, where panels would be all but invisible |
| `lift` | `0.0` | panel brightness: 0 near-black graphite, 1 noticeably lighter |
| `inner` | `1.0` | opacity of cards, graphs and fields inside panels |
| `dim` | `0.5` | dim behind menus and settings |
| `blurShell`, `blurTerm` | `true` | niri blur under the shell's panels / terminals |
| `animations` | `true` | Bayer dissolve, panel motion; off everywhere when false |
| `lite` | `false` | lite mode for weak and virtual machines (old laptops, VMs, software rendering): no blur, no shell or niri animations, opaque inactive windows; the settings above stay as they are and come back when it is off. A fresh install turns it on by itself on a VM, without GPU acceleration, on pre-2011 Intel graphics or with ≤ 4 GB and ≤ 4 threads (`config lite-auto`); `yami doctor` says why |
| `animSpeed` | `1.0` | duration multiplier: 0.5 faster, 2 slower |
| `light` | `false` | light theme: paper instead of graphite, the accent deepened until it reads; `yami recolor` switches GTK (adw-gtk3, `prefer-light`), Qt, KDE, kitty, btop, the cursor and the light icon variant with it |
| `reveal` | `"dither"` | how panels appear: `dither` (Bayer 4×4), `scan` (interlaced lines), `noise`, `wipe` (diagonal with a dithered edge), `blocks` (Bayer, double cells), `iris` (a circle from the middle), `split` (doors from the middle), `rain` (columns from the top), `diamond` (growing diamonds), `spiral`, `fade` (no pixels), `none`. On niri the windows of programs open and close with it too |
| `revealGrain` | `1` | cell size of the reveal, 1–4 |
| `animClose` | `true` | panels close with the reveal backwards; off: they vanish at once |
| `themeWave` | `false` | a new palette or wallpaper eats into the old look like corrosion: it breaks out at the pointer and in a few more places, crawls along the bar, the dock and the panels, and spreads pixel by pixel over the whole screen. Needs `grim`; never over a game or a locked screen |
| `anims` | `{}` | each group of panels its own animation (settings → animations): keys `windows`, `apps` (windows of programs, niri), `popups`, `menus`, `notifs`, `widgets`, `dock`, each `{"open": "", "close": "", "speed": 1.0, "motion": true}`; `open`/`close` = a `reveal` pattern or `none`, empty = as everywhere |
| `scanlines` | `false` | every second line of the shell's panels a little darker, like an old monitor |
| `wallpaper` | `""` | path to your own image (PNG, JPEG, WebP); empty: the generated pixel wallpaper |
| `wallDir` | `""` | the folder the wallpaper picker shows as a grid (settings → wallpaper → pick, `yami open walls`; set by settings → wallpaper → folder, by a folder typed into the path field or by the picker's «folder…» button); empty: `~/Pictures/Wallpapers` (or `wallpapers`), else the folder of the current wallpaper, else `~/Pictures`. Thumbnails share yami-files' cache `~/.cache/yami/thumbs` |
| `wallOutputs` | `{}` | a picture of its own for a monitor: `{"DP-2": "~/Pictures/b.png"}`; `"pixel"` is the palette's pixel art; a monitor not listed shows the common wallpaper. Also in settings → wallpaper when there are two or more monitors. Every monitor gets the picture cut to its own physical pixels |
| `wallFx` | `"off"` | what falls over the wallpaper: `snow` (with drifts), `rain`, `leaves`, `sakura`, `fireflies`, `season`, `weather` (by the weather module). Stops in games, on the lock screen, in lite mode and below 30% battery |
| `wallFxDensity` | `2` | how thick, 1–3 |
| `wallFxFps` | `20` | frames per second, 5–20 in steps of 5; on battery at most 10 |
| `festive` | `"auto"` | lights on the bar, snow on the dock and widgets, fireworks at midnight on 1 January: `auto` from 15 December to 14 January, `on`, `off` |
| `wallFit` | `"fill"` | `fill`: cover the screen, crop the rest; `fit`: the whole image, margins in the background colour |
| `wallPixel` | `1` | pixel cells of your image: 1 as is, 2…8 → cells of 2, 3, 4, 6, 8, 12, 16 px |
| `wallTone` | `""` | colouring of your image: `""` as is, `tint` the accent's shades, `palette` palette tones with Bayer dithering |
| `cutOn` | `false` | enable ONNX neural wallpaper object cutout (BiRefNet / U²-Net + Depth Anything via dynamic system `libonnxruntime.so`) for clock-behind-subject (`depthBehind`); cache in `~/.cache/yami/walls/`, models in `~/.local/share/yami/models/` |
| `cutTier` | `"normal"` | ONNX model tier: `potato` (U²-Net-p + DA2 small), `normal` (BiRefNet-lite fp16 + DA2 small), `quality` (BiRefNet-general + DA3 small) |
| `cutAuto` | `true` | automatically disable cutouts that fail depth/edge quality checks (patterns, empty or blurry masks) |
| `cutOver` | `{}` | per-wallpaper manual override map (cache hash → `true`/`false`) for keeping or skipping a cutout |
| `cutEdge` | `0.0` | expand or shrink the cutout mask edge in pixels (`-6`…`6`) |
| `cutSoft` | `0.0` | soften the cutout mask edge in pixels (`0`…`6`) |
| `wallDim` | `0.0` | darken the wallpaper towards the background colour, 0…0.8 |
| `wallAccent` | `false` | take the accent from your image, again with every new one; the whole palette follows it (background, panels, borders, the 16 terminal colours, every recoloured program and template). Settings → color → «palette from the wallpaper» or `yami palette wallpaper`; picking a colour by hand (also `yami config set accent`) turns it off |
| `wallScheme` | `tonal` | how the wallpaper's colour becomes the accent: `tonal`, `vibrant` (the most saturated hue), `content` (as in the picture), `muted`, `mono` |
| `templatesOff` | `[]` | your templates that are switched off (file names in `~/.config/yami/templates`) |
| `themeGtk4` | `true` | GTK 4 / libadwaita apps (Nautilus, GNOME apps) in the palette too; off: their own look, the rest of GTK still recoloured |
| `wallKanji` | `true` | the 闇 glyph in the wallpaper corner |
| `wallSkwd` | `false` | the wallpaper comes from [skwd-wall](https://github.com/liixini/skwd-wall): the shell reads what it writes (`~/.cache/skwd-wall-v2/last-wallpaper.json`, `colors.json`; `SKWD_WALL_V2_CACHE` and `paths.cache` respected) and changes nothing in its config. On a monitor where skwd-wall draws (pictures by skwd-paper, videos and scenes by skwd-wall-vk, transitions; seen from its niri layer) the shell hides its own wallpaper; otherwise (skwd-wall's pick-only mode) the shell draws the picked image itself in its cells and tones, a video or scene by its preview frame. The lock and login screens show the same picture. `rules.kdl` gets the layer rule that puts skwd-paper's overview backdrop behind the workspaces |
| `wallSkwdColors` | `true` | with `wallSkwd`: the accent is skwd-wall's `primary` and the theme follows its background (light or dark), so a palette made in its theme designer recolours the whole rice |
| `iconTheme` | `""` | the icon set (settings → style → icons, `yami icons`): the shell and yami's apps use it, and so do GTK and Qt when they are restyled; empty: the one the system already uses |
| `iconPixel` | `true` | app icons as pixel art: the icon is redrawn on a grid that fits its size, in a small palette of its own colours; a set drawn in pixels already keeps its own grid |
| `iconTone` | `""` | the colours of pixel icons: empty: their own, or tones of the palette with `iconTint`; `duo`: two tones, `mono`: greys, `#rrggbb`: tones of that colour |
| `iconMix` | `1.0` | how strongly `iconTone` colours, 0–1: below 1 the icon's own colours show through |
| `iconVivid` | `1.1` | vividness of the icon's own colours, 0–2 (1: as drawn) |
| `iconEdge` | `"soft"` | outline: `soft` (a darker tone of the icon's edge), `dark` or `none` |
| `iconShade` | `true` | a little light on top and shadow below |
| `iconCell` | `0` | the size of a cell in pixels, 1–6; 0: chosen by the size of the icon |
| `iconTint` | `false` | pixel icons in four tones of the palette instead of their own colours |
| `fetchFull` | `true` | fastfetch with the hardware (kernel, packages, CPU, GPU, memory, disk, display); off: who, OS, wm, shell, terminal, uptime |
| `fetchSpin` | `true` | the fastfetch logo turns in kitty; off: it stands still |
| `lang` | `""` | `ru`, `en`, `pt-BR`, `es`, `de`, `fr`, `uk`, `pl`, or empty to follow `LC_ALL`, `LC_MESSAGES`, then `$LANG`; locale names such as `pt_BR.UTF-8`, `pt` or `de_AT` are also accepted; a line not translated yet shows in English |
| `themeApps` | `[]` (opt-in) | other programs and compositor borders `yami recolor` styles (settings → colours → apps, `--restyle`): `gtk`, `qt`, `niri`, `hyprland` (live IPC borders, no config edits, cleanly restored on disable/exit), `kitty`, `ghostty`, `foot`, `alacritty`, `fuzzel`, `tmux`, `fastfetch`, `btop`, `firefox`, `mangohud`, `cava`, `starship`, `nvim`, `zed`, `vscode`, `yazi`, `bat`, `discord`, `telegram`, `spicetify`. Empty by default: yami leaves every external app untouched until enabled. |

### Apps in the palette colours

niri's borders, the login screen and your templates always follow the palette; GTK, Qt and KDE,
kitty, fastfetch, btop, Firefox-family menus, MangoHud, foot, cava and starship do when they are
in `themeApps` (all of them unless you untick some). For any other
app write a template: a file in `~/.config/yami/templates` that is the app's colour config with
`{{accent}}`, `{{bg}}`, `{{text}}`, `{{color0}}`…`{{color15}}` and the other palette names
(`.strip` drops the `#`, `.rgb` gives `r, g, b`), plus a line saying where it goes and, if the app
can reload, whom to signal. Every palette change renders it again, and so does any change in the
templates folder (the shell looks every 5 s). It is written only under `~/.config`,
`~/.local/share` or `~/.cache`, never over a file you changed by hand, and not at all while it
names a colour the palette does not have (a typo would break the app's config); files ending in
`.md` are skipped.

Ready templates come with the shell for Ghostty, Alacritty, WezTerm, Helix, Neovim, zathura, tmux,
fuzzel, Vesktop and Equibop (settings → colours → apps → «ready templates»): «add» puts a copy among
your templates, and the app needs one line of its own config that the list shows (`theme = yami`,
`include yami`…). Each writes only its own file next to the app's config.

Where yami writes into a file you share with a program, it changes only its own part:

- kitty: a palette change rewrites only `~/.config/kitty/yami-colors.conf` and leaves an existing `~/.config/kitty/yami.conf` alone; `yami.conf` is written again only when you pick a Kitty profile (settings → colours → apps → terminal, `--kitty`), which replaces a copy yami owns and reports an error for a `yami.conf` of yours (its first line is not yami's), or when it is missing. Turning Kitty off takes out only the `# YAMI: ...` marker and the `include yami.conf` line next to it (plus a bare `include yami.conf` anywhere when the profile is yami's) and leaves the files; `revert` keeps a copy of an edited yami `yami.conf` as `yami.conf.bak-yami-*` before deleting it, and the uninstaller copies `yami.conf` to `yami.conf.bak-yami-*` before removing it.

Settings → color → apps lists what came out of each template: written, changed by hand (an
«overwrite» button renders it over your edit and keeps that as `*.bak-yami`), an unknown colour, no
`yami-output` line or a target outside those folders. In a terminal, `yami templates` renders them
and prints the same, `yami templates force NAME` overwrites one; the record is
`~/.local/state/yami/restyle.json`.

```ini
# yami-output: ~/.config/mako/config
# yami-reload: USR1 mako
background-color={{bg}}
border-color={{accent}}
text-color={{text}}
```

### Fonts

Settings → style → «pixel look» moves these keys, `iconPixel` and `cursor` (unless it names a cursor set of your own) together in four steps: smooth (the system sans and cursor everywhere), softer (pixel shell panels only), yami only (GTK and Qt apps smooth, the installer's default) and all pixel.

| Key | Default | Meaning |
|---|---|---|
| `fontShell` | `""` | the shell's font (any fontconfig family); empty: Tiny5. A font taller or wider than Tiny5 (monospaced ones, Monocraft) is fitted to its cap height and squeezed towards its width so layouts hold, and drawn by the system's FreeType with its auto-hinter (stems and heights on whole pixels, as crisp as GTK); letters the font lacks come from the system sans, not from Tiny5. Settings → style → fonts lists every installed font that has the letters of your language, with a live sample, search and weights (`"Family:style=SemiBold"`); pixel fonts other than Tiny5 come last, as the shell has to refit them. «Add a file…» there puts a font of your own (ttf, otf, ttc, pcf, bdf or an archive of them) into `~/.local/share/fonts/yami-own` for the shell and all apps; the ✕ on its card moves it to the trash |
| `fontFiles`, `fontView` | `""` | yami-files / yami-view; empty: as the shell |
| `fontUi` | `""` | GTK/Qt apps: empty Tiny5 on its grid, `"sans"` the system sans, or a family (the installer's default is `"sans"`) |
| `fontLock` | `""` | the clock on the lock screen: any installed font, `"Family"` or `"Family:style=Bold"`; empty: as the shell |
| `fontPt` | `0` | size of a non-pixel `fontUi`, pt; 0: 11 |
| `fontSize` | `0` | size of the pixel `fontUi`: 16, 24, 32 px, or 0 by screen height |
| `fontMono` | `""` | terminal (kitty) and Qt fixed font; empty: Monocraft, else Terminess. The list has a button that downloads Monocraft (the Minecraft font, 31 MB, pinned by checksum) when it is missing |
| `fontMonoPt` | `0` | terminal size, pt; 0: Monocraft and Terminess on their pixel grid, others as the apps, 11 at least |
| `browserMenus` | `true` | Firefox-family browsers: right-click menus, dropdowns and tooltips in the palette (nothing else of the browser is touched) |
| `browserFont` | `false` | and the pixel font in the browser's menus and toolbars (never on web pages) |

### Terminal

Settings → colours → apps → terminal offers three Kitty profiles and two Yami Fastfetch layouts. Kitty’s palette-only profile preserves your font, opacity and tab layout. A palette change rewrites only `~/.config/kitty/yami-colors.conf`; `~/.config/kitty/yami.conf` is written again only when you pick a profile (or run `yami recolor --kitty`) or when it is missing: picking a profile replaces a copy yami owns (edits you made to it included) and reports an error for a `yami.conf` of yours. Fastfetch keeps your existing `config.jsonc` and opens a temporary snapshot of the Yami profile with the preview button; «make it the main one» puts the Yami profile in its place and keeps yours as `config.before-yami.jsonc` (it comes back when you choose «own»). When Yami owns the default Fastfetch config, selecting «own config» removes the generated default.

| Key | Default | Meaning |
|---|---|---|
| `kittyPixel` | `true` | Include the pixel font and layout when Kitty is in `themeApps`. Turn off for palette colours only. |

### Bar

| Key | Default | Meaning |
|---|---|---|
| `barLeft`, `barCenter`, `barRight` | see `config list` | module ids in order: `launcher` `workspaces` `mode` `tasks` `media` `tray` `net` `netspeed` `bt` `kb` `cpu` `ram` `swap` `temp` `gpu` `disk` `weather` `bat` `vol` `bright` `profile` `night` `caffeine` `newyear` `privacy` `clock` `notif` `control` `settings` `power` `sep` (`bat`: laptop battery, hidden without one; `vpn`: a shield, lit while a tunnel is up, a click opens NetworkManager's VPN profiles; `newyear`: time left until New Year, shown in December and the first week of January, a click sets off fireworks; `bright`: the brightness of the laptop screen, else of the monitor under the bar over DDC/CI (ddcutil), the wheel changes it, a click opens a slider per screen; hidden when nothing can be dimmed; `control`: a button for the control center; `gpu`: graphics load from amdgpu or `nvidia-smi` every 3 s, hidden without either, «sleep» while a laptop's discrete card sleeps; `disk`: how full `/` is; `swap`: zram or swap usage, hidden when the system has no swap; `privacy`: lights up while a program records the microphone, holds the camera or shares the screen, and is hidden otherwise; a click says who and can mute the microphone or stop the sharing) |
| `cpuStyle` | `"gauge"` | `gauge` `graph` `number`, for `cpu` `ram` `swap` `gpu` `disk` (`disk` has no history: `graph` draws a gauge) |
| `tempStyle` | `"full"` | the `temp` module: `full` like `cpu` and `ram` (label and `cpuStyle`), `compact` a small thermometer column and the number |
| `trayMode` | `"icons"` | `icons`: every tray icon on the bar; `arrow`: one arrow that opens them as a list (clicks work as on the bar; a dot when an app asks for attention). A network applet (`nm-applet` and the like) is left out while the bar has `net` |
| `trayPixel` | `false` | tray icons (on the bar and in the arrow's list) redrawn in pixel cells like the dock and the launcher with `iconPixel`: own colours, or palette tones with `iconTint` (#19) |
| `batHideFull` | `false` | the `bat` module hides while the laptop is on power and not charging: full, or held at a charge limit (#21) |
| `controlTiles` | `["wifi", "bt", "dnd", "night", "mic", "theme"]` | the tiles of the control center (`Mod+A`, the `control` bar module, a right click on an empty spot of the bar, `yami msg control`), in order, up to 6: `wifi` `bt` `dnd` `night` `mic` `mute` `theme` `curtain` `settings` `lock` `power`. The arrow in the corner of `wifi`, `bt`, `mic` and `mute`, and the bottom of the two sliders, open the network, Bluetooth, sound and brightness popups in its place (an arrow or `Esc` goes back). It also has the clock on the wallpaper (click: the wallpaper picker), upright volume and brightness sliders, what is playing (with back, play and next) and a bar row: the screen edge in one click and «bar settings» |
| `workspaces` | `{}` | the `workspaces` cubes, a set for each compositor (keys `niri`, `hyprland`, `sway`, `wlr`; settings → bar → workspaces): `show` (`busy`: the active one, those with windows and named ones; `all`: every one the compositor reports, niri only; `fixed`: always `count` cubes, 1–20), `label` (`number` `name` `roman` `kanji` `custom` with `labels` by number, `none`), `icons` (the icons of a workspace's windows in its cube), `style` (`box` `flat` `dot` `line`), `color` of the active one (`accent` `ember` `text`), `size` (14–32), `gap` (0–16), `outputs` (`own`: this monitor's workspaces, `all`: every monitor's), `scroll` (the wheel switches workspaces), `clickActive` (a click on the active one: `none`, `back` to the previous workspace, `overview`, niri only), `rmbMove` (right click moves the focused window there), `blink` (an urgent workspace blinks). Missing keys keep their defaults: the look of the cubes before 3.1 |
| `recBar` | `true` | while the screen is being recorded the bar shows a dot and the time: click stops, right click pauses |
| `privacyMic`, `privacyCam`, `privacyScreen` | `true` | what the `privacy` module watches: the microphone (PulseAudio/PipeWire recordings that are not of a sound output), the camera (who holds `/dev/video*`), screen sharing (niri's casts; the shell's own screenshots do not count); watched only while the module is on the bar |
| `mediaViz` | `"bars"` | the visualizer of the `media` module and the music popups: `bars` `blocks` `wave` `line` `dots` `scope` `flame` `fall` `ring` `stars` `city` `rain`, or `off` (no visualizer, and no audio capture for it) |
| `mediaView` | `"cover"` | what the music window shows (the button in its header switches it): `cover` (cover, buttons, visualizer), `both` (cover and lyrics), `lyrics`, `minimal` (title and buttons) |
| `music` | `{}` | everything else about music (settings → music); missing keys keep their defaults. Visualizer: `color` (`cover` `theme` `hue` `mono`), `cell` (1–4 px), `gain`, `smooth` (0–1), `fps` (`30` or `60`), `peaks`, `reflect`, `beat` (flashes on a bass hit), `sparks`. Cover: `cover` (`sharp` `vinyl` `disc` `cubes`), `tint` (windows in its colours), `glow`, `seek` (the position bar: `wave` `line` `dots`). The `media` module: `barCover`, `barWidth` (100–480), `barText` (`title` `lyrics` `none`), `barScroll`, `barSeek`. The popup on hover: `hover`, `hoverMs`, `hoverView` (`card` `cover` `viz`), `hoverLyrics`. Lyrics: `lyrFont` (any installed font, empty: the shell's), `lyrSize` (`16` `24` `32`), `lyrAlign` (`left` `center`), `lyrAnim` (`sweep` `type` `beat` `line`), `lyrColor` (`bright` `accent` `text`), `lyrShift` (±5000 ms, plus is earlier), `lyrMatch` (`strict` `normal` `loose`) |
| `clockSeconds`, `clockDate`, `clock12` | `false`, `true`, `false` | show seconds, date and 12-hour AM/PM clock |
| `volBoost` | `false` | allow output volume sliders up to 150% (levels above 100% are highlighted) |
| `taskWidth` | `190` | width of a task button, px (60–400); `tasks` works in any group and is the one module that narrows when the bar runs out of room |
| `barTaskGap` | `4` | gap between task buttons, px (0–16) |
| `barSep` | `"dots"` | separator look: `dots` `line` `blocks` `gap` |
| `barSepW`, `barSepColor` | `10`, `"border"` | separator width, px (2–32); colour `border` `accent` `dim` |
| `barGap` | `8` | gap between modules, px (0–32) |
| `barPadL`, `barPadR` | `6`, `6` | from the left and right edge of the bar to the outermost modules, px (0–64); on a side bar, from the top and the bottom |
| `barMid` | `12` | from the side modules to the window list (and the centre modules), px (0–64) |
| `barFloat` | `false` | the bar as a separate panel: `barMargin` from the screen edges, a border all round, a hard shadow; windows keep clear of it |
| `barIslands` | `false` | render each bar module as its own floating island pill with `barMargin`, `barGap`, corners, blur and shadow (works on all four edges) |
| `barDrawerClosed` | `false` | whether the `drawer` bar module starts collapsed |
| `barWidthPc` | `100` | bar length, % of the monitor (30–100): its width, or its height on a side bar; below 100 the panel is centred (`barFloat` off: it hangs from its edge) |
| `barMargin` | `6` | gap between a floating bar and the screen edges, px (0–32) |
| `barOutputs` | `[]` | the screens with a bar, by niri name (`["eDP-1"]`; `niri msg outputs`); empty: every screen. When none of them is connected (a laptop away from its monitor) every screen gets one. Settings → screens → «bar on this screen» |
| `barCenterAlign` | `"center"` | `barCenter` modules: `center` at the middle of the bar (a long left group only pushes them as far as needed), `after-left` right after the left group (the windows of `tasks` sat there before 2.7) |
| `barPos` | `"top"` | screen edge with the bar: `top`, `bottom`, `left` or `right` (settings → bar → look: click an edge on the screen map). A side bar is a column: the left modules on top, the centre ones in the middle, the right ones at the bottom, each drawn narrow (the clock as hours over minutes, numbers without units, icons instead of labels, windows as icons). Popups, tray and window menus, the OSD, the dock and widgets keep clear of the bar at any edge |

### File shelf

A file dropped on the bar (settings → file shelf; `yami msg shelf FILE…`). Needs ffmpeg for pictures, video and
sound, bsdtar for archives. The original is never changed: a new file appears next to it, under a free name.

Besides the formats the shelf offers what else fits the files on it:

- **clean**: a copy without the place, the camera, the author, the dates, the thumbnails and whatever is hidden after the
  end of the file. Nothing is compressed again: the picture and the sound stay as they were, and so do the turn of a
  photo and its colour profile. `jpg` `png` `webp` `gif` `avif` `heic` `jxl`, video and sound. The shelf says at once
  what a file would tell about you.
- **unpack**: archives, each into a folder of its own; an archive with a single thing in it gives just that thing.
- **pdf**: all the pictures into one document, a page each.
- **join**: up to 40 videos, or up to 40 sounds, into one file in the order they lie on the shelf; a video takes the size
  of the first one.

| key | default | what |
|---|---|---|
| `shelfOn` | `true` | the bar takes files; off: a file dragged onto it is not accepted |
| `shelfImage`, `shelfVideo`, `shelfAudio`, `shelfPack` | `webp`, `mp4`, `opus`, `zip` | the format offered first: `webp` `jpg` `png` `avif` `jxl`; `mp4` `webm` `gif` `mp3`; `mp3` `opus` `m4a` `flac` `wav`; `zip` `7z` `tar.zst` `tar.xz`. `clean` for the first three: clean, keep the format |
| `shelfQuality` | `normal` | `small`, `normal`, `high` |
| `shelfPower` | `normal` | how much of the processor the work may take: `quiet` (a quarter of the cores), `normal`, `full` |
| `shelfSide`, `shelfHeight`, `shelfGifW` | `0`, `0`, `640` | the long side of a picture, the height of a video, the width of a GIF, pixels; `0`: as it is. Nothing is ever enlarged |
| `shelfGifFps` | `15` | frames a second of a GIF |
| `shelfFit` | `0` | fit an mp4 into this many megabytes; `0`: any size |
| `shelfStrip` | `true` | throw away the place, the camera and the author |
| `shelfMute` | `false` | video without sound |
| `shelfAnon` | `false` | a cleaned file gets a random name: the old one often holds the date and the number of the shot |
| `shelfDir` | `""` | folder of the new files; empty: next to the original |
| `shelfTrash` | `false` | the original goes to the trash once the new file is ready |
| `shelfCopy` | `false` | the new file goes to the clipboard |
| `shelfNow` | `false` | no questions: the work starts as soon as the file is dropped |
| `shelfKeep` | `false` | what is chosen on the shelf becomes the default |
| `shelfHold` | `60` | seconds the files wait in the bar after the shelf is hidden; `0`: until you remove them |
| `shelfNotify` | `true` | a notification when the files are ready and the shelf is hidden |

### Windows, dock, screenshots, system

| Key | Default | Meaning |
|---|---|---|
| `stacking` | `false` | «desk» mode: every window floats, the shell draws title bars |
| `focusFollowsMouse` | `true` | the window under the pointer gets the keyboard (settings → mouse and touchpad): niri's `focus-follows-mouse` in tiling (never in desk mode), Hyprland's `follow_mouse`. A flag set in yami's niri part cannot be switched off in your own config.kdl, so it is a setting |
| `edgeScroll` | `false` | with focus follows mouse, the pointer at the screen edge scrolls the strip to the neighbouring column (niri `focus-follows-mouse` without `max-scroll-amount`; off writes `max-scroll-amount="0%"`) |
| `touchpadTap` | `true` | a light touch on the touchpad clicks (settings → mouse and touchpad): niri's `tap`, Hyprland's `tap-to-click` |
| `touchpadNatural` | `true` | natural scrolling on the touchpad: niri's `natural-scroll`, Hyprland's `natural_scroll` |
| `touchpadDwt`, `touchpadDrag`, `touchpadMiddle` | `false`, `true`, `false` | disable touchpad while typing, tap-and-drag, three-finger middle click (niri and Hyprland) |
| `touchpadClickMethod`, `touchpadScrollMethod` | `"clickfinger"`, `"two-finger"` | touchpad click (`clickfinger` or `button-areas`, niri and Hyprland) and scroll (`two-finger`, `edge`, `on-button-down`, niri) |
| `touchpadAccel`, `pointerAccel` | `0.0`, `0.0` | touchpad and mouse acceleration speed (`-1.0` to `1.0`, niri) |
| `pointerNatural`, `pointerLeft` | `false`, `false` | natural wheel scrolling and left-handed buttons on the mouse (niri) |
| `titlebars` | `true` | title bars and the resize corner in desk mode. Desk mode focuses a window on click (and raises it); focus follows the mouse only in tiling |
| `titleStyle`, `titleLeft` | `"classic"`, `false` | desk-mode titlebar look (`classic`, `compact`, `accent`) and left-side window buttons |
| `titleSnap` | `true` | desk mode: a window dragged to a screen edge takes a half (sides), a quarter (corners) or the whole work area (top) |
| `titleOff` | Discord, Steam, Spotify, GNOME apps, Electron editors | app-ids that draw a header themselves and get no yami title bar, comma separated (`org.gnome.*` takes every id with that start); the window menu switches it for one app |
| `deskIcons`, `deskDir` | `false`, `""` | show real desktop icons (`~/Desktop` or custom folder) on `Layer::Bottom` with `inotify` watching, multi-selection, keyboard, drag-and-drop between the desktop, dock and windows, file clipboard, undo and RMB menus |
| `deskIconSize`, `deskGrid` | `44`, `96` | desktop icon size (28–72 px) and grid cell size (76–148 px) |
| `deskAlign`, `deskSort` | `"left"`, `"name"` | desktop icon flow (`left`, `right`, `top`) and sort order (`kind`, `name`, `mtime`, `size`) |
| `deskLabelBg`, `deskHidden`, `deskSingleClick` | `false`, `false`, `false` | a plate under icon labels (without it the text has an outline), show hidden dotfiles, open items with a single click |
| `deskHome`, `deskTrash` | `true`, `true` | show Home and Trash system icons on the desktop |
| `floatMedia`, `floatPip` | `true` | photo/video viewers and picture-in-picture open floating |
| `floatApps` | `""` | more app-ids to open floating, comma separated |
| `castHide` | `""` | app-ids that viewers of a screen share never see: niri paints them black in the stream (`block-out-from "screencast"`), on your screen they stay as they are; screenshots still show them. Settings → windows, or `yami msg cast-hide` and a click on the window |
| `floatW`, `floatH` | `0.62`, `0.78` | their size, share of the screen |
| `winGap` | `8` | gap between tiled windows, px (0–64): niri `gaps` in `rules.kdl` |
| `winLeft`, `winRight`, `winTop`, `winBottom` | `8` each | from the screen edge to the windows, px (0–128; the top one from the bar): niri `struts` = edge − gap. Struts in your niri `config.kdl` replace these whole |
| `winRadius` | `0` | window corner radius, px (0–24; 0 square, like pixels): niri `geometry-corner-radius` with `clip-to-geometry`, the border follows it. Games stay square; fullscreen and maximized windows are square anyway; in desk mode with title bars only the bottom corners of floating windows round, so the shell's title bar joins without a gap |
| `winBorder` | `2` | window border width, px (0–8; 0: none) |
| `winFrame` | `"border"` | which windows have a border: `border` — all of them, `ring` — only the focused one, outside it (`focus-ring` in niri), `off` |
| `winFrameColor` | `"accent"` | border of the focused window: `accent`, `bright`, `deep`, `text`, `line` (all from the palette) or your own `"#rrggbb"` |
| `winFrameFade` | `false` | the border goes from its colour to a dark one, corner to corner (niri, Hyprland) |
| `winFrameIdle` | `"line"` | border of the other windows: `line`, `deep` (dark accent), `none` |
| `winShadow` | `"off"` | shadow of a window: `off`, `pixel` (hard, shifted, no blur), `soft` (niri, Hyprland) |
| `winIdleOpacity` | `97` | opacity of windows without the focus, % (40–100; niri, Hyprland); 100 in the lite mode |
| `solidApps` | `"yami-play, yami-view, mpv, vlc, org.gnome.Showtime, imv, swayimg"` | app-ids that stay solid without the focus too: video and pictures |
| `winCenter` | `"never"` | niri strip: centre the focused column — `never`, `overflow` (when it does not fit next to the previous one), `always` |
| `winColumn` | `50` | width of a new niri column, % of the screen: `33`, `50`, `67`, `100`; `0` — as the program asks |
| `swayLook` | `false` | sway: gaps, borders and their colours from these settings, sent over its IPC; off — from your sway config, untouched. sway has no shadows and no transparency of its own |
| `settingsW`, `settingsH` | `0`, `0` | size of the settings window, px (860–2400, 400–1600): drag its edge or corner; `0`: the usual size. No window of the shell is larger than the screen |
| `launcherW`, `launcherRows` | `648`, `11` | the programs and clipboard window: width, px (648–1408), and rows (5–24); the grid fits as many columns as the width allows |
| `launcherSize` | `"normal"` | rows of the launcher: `small`, `normal`, `large` (a big icon, the description under the name); the tiles of the grid follow it |
| `launcherPlace`, `launcherPick` | `"center"`, `"fade"` | where the window opens: `center`, `top`, `bottom`; how the chosen row looks: `fade` (dissolves in dots), `box`, `line` |
| `launcherTop` | `7` | a row of big icons above the list while nothing is typed: pinned programs, then the most used; 0–12, `0`: no row, a narrow window shows fewer |
| `launcherPins`, `launcherHidden` | `[]`, `[]` | ids of `.desktop` files: pinned first, in this order (`Ctrl+P` or a right click), and not shown at all (`Ctrl+H`; settings → bar and dock → launcher brings them back) |
| `launcherOrder` | `"often"` | the list while nothing is typed: `often` (most used first) or `name` |
| `launcherSkip` | `[]` | what the search leaves out: `windows`, `settings`, `calc`, `timer`, `system` |
| `launcherSub`, `launcherMatch`, `launcherMarks`, `launcherNums`, `launcherHint` | `true`, `true`, `true`, `false`, `true` | descriptions of programs, typed letters in colour, dots of open windows, numbers of rows (`Alt+1`…`Alt+9` works without them too), the hint line below |
| `launcherFocus` | `false` | a program that is already open: show its window instead of starting it again; `Enter` with `Shift` does the opposite |
| `launcherGrid` | `false` | programs as a grid of icons (`Ctrl+G` in the launcher) |
| `wallCols`, `wallRows` | `4`, `4` | the wallpaper picker: pictures in a row (3–8) and rows (2–8) |
| `cursor`, `cursorSize` | `"system"`, `24` | `system` (default: yami leaves the cursor alone), `yami` (pixel, in the palette), or the name of any installed cursor set (settings → style → icons, `yami cursor`) |
| `dock` | `true` | show the dock |
| `dockSide` | `"bottom"` | `bottom` `top` `left` `right` |
| `dockOutput` | `""` | monitor name for the dock (niri output: `eDP-1`, `DP-2`); empty: follows focus, missing: falls back to focus. Settings → screens → «dock on this screen» when there are two or more monitors |
| `dockHide` | `"smart"` | `never` `smart` (hides only under a window: any tiled one, or a floating one that really covers it) `always` |
| `dockSize`, `dockAnim`, `dockZoom` | `40`, `"wave"`, `64` | icon size; hover: `wave` (neighbours grow too) `grow` `lift` `none`; size of the icon under the pointer, px |
| `dockShape`, `dockRadius` | `"auto"`, `12` | corners: `auto` (from the theme) `notch` `steps` (pixel stairs) `round` `square`; their radius, px |
| `dockBg`, `dockOpacity` | `"glass"`, `1.0` | background: `glass` `solid` `none`; its opacity |
| `dockBlur`, `dockBorder`, `dockShadow` | `true` | blur behind the dock, its outline and shadow |
| `dockGap`, `dockPad`, `dockMargin` | `12`, `12`, `6` | between icons, around them, from the screen edge, px |
| `dockFill` | `false` | stretch along the whole edge, like a taskbar |
| `dockMarks`, `dockLabelStyle` | `"squares"`, `"box"` | window marks: `squares` `dot` `line` `none`; name under the pointer: `box` `round` `plain` |
| `dockSep`, `dockBadges`, `dockUrgent` | `true` | divider after the pins; unread counts and progress from apps (Unity LauncherEntry); a bounce when an app wants attention |
| `dockBounce`, `dockLabels`, `dockRunning`, `dockLauncher`, `dockTrash` | `true` | |
| `dockPins` | | app ids (desktop file names) pinned to the dock |
| `curtainStyle` | `"blur"` | what stream viewers see while the screen is hidden (Mod+Shift+H), no labels: `blur` the frozen screen blurred, `pixels` in big pixels, `wall` the wallpaper |
| `curtainCell` | `24` | pixel size of `pixels` |
| `lockAfter`, `screenOffAfter` | `10`, `15` | idle minutes; 0: never |
| `lockSleep` | `true` | lock the screen before any sleep: the lid, `systemctl suspend`, the system's own timer; the shell holds a logind delay lock and lets the sleep go on once niri confirms the lock (at most 3 s) |
| `fingerLock`, `fingerTries` | `true`, `5` | unlock the lock screen with a fingerprint via `fprintd` (settings → fingerprint; password keeps working) and how many failed touches are allowed before password-only (1–10) |
| `sessionRestore` | `false` | at login, start the programs that were open last time and put their first window back on its monitor and workspace (snapshot in `~/.local/state/yami/session.json`; games stay out) |
| `night` | `false` | night light through wlsunset |
| `nightTemp` | `4000` | evening colour temperature, K (2500–6000) |
| `nightGeo` | `""` | `"lat, lon"`: from sunset to sunrise there; empty: by the clock |
| `nightOnH`, `nightOffH` | `20`, `7` | the clock: warm from / until this hour |
| `dnd`, `notifTimeout` | `false`, `7` | do not disturb; seconds a notification stays |

### Login screen

Settings → system → login screen. The shell publishes these keys with its palette, language and
monitors to `/var/lib/yami-greet/look`; the login screen reads them at its next start.

| Key | Default | Meaning |
|---|---|---|
| `greetWall` | `"desktop"` | its wallpaper: `desktop` the same picture as the desktop, `pixel` the palette's pixel wallpaper, `plain` none (the theme colour) |
| `greetDim` | `0.55` | the veil over the wallpaper (0.2–0.9) |
| `greetClock`, `greetHost` | `true` | the big clock and date; the machine name in the corner |
| `greetUsers` | `"list"` | `list`: the users to pick from with arrows (and «another user»); `name`: no list, the name is typed |
| `greetPower` | `true` | sleep, reboot and power off buttons (where logind or elogind allows them) |
| `greetOff` | `2` | minutes before the screens go off; 0: never |
| `greetNumlock` | `true` | numlock on |

### Games

| Key | Default | Meaning |
|---|---|---|
| `gameFullscreen` | `true` | game windows (Steam/Proton `steam_app_*`, `gamescope`, `gameApps`) open fullscreen |
| `gameVrr` | `true` | VRR while a game is on screen (the output's VRR set to «in games», settings → screens) |
| `gameTearing` | `false` | tearing: frames shown at once, not at vblank (yami-niri only) |
| `gameCache` | `true` | big NVIDIA/Mesa shader caches without cleanup (from the next login) |
| `gameDnd` | `true` | notifications wait in the history while a game or any fullscreen window has focus |
| `gameProfile` | `true` | «performance» power profile while a game has focus, the previous one after |
| `gameApps` | `""` | your games' app-ids, comma separated; `name*` matches the start |
| `gameNtsync` | `true` | `PROTON_USE_NTSYNC=1` for Proton when the kernel has `/dev/ntsync` (from the next login) |
| `gameGamemode` | `true` | the focused game is registered with gamemoded (no `gamemoderun %command%` needed) |

MangoHud gets a config in the palette and the pixel font (`~/.config/MangoHud/MangoHud.conf`) as
long as its first line is yami's; delete that line and `yami recolor` never touches it again.

### Services

What on D-Bus and in the portals yami does itself. Turned off, it is left to another program
(mako or dunst, waybar's tray, polkit-gnome, the GTK/GNOME portals). Notifications and the
tray change after a shell restart (`yami restart`), portals from the next login. The polkit window,
the screen-share picker and automount belong to [yami-agents](#yami-agents).

| Key | Default | Meaning |
|---|---|---|
| `agentNotif` | `true` | the notification server (`org.freedesktop.Notifications`) |
| `agentTray` | `true` | the tray (`org.kde.StatusNotifierWatcher`, at most 64 items) |
| `notifMax`, `notifHistory` | `4`, `50` | cards on screen at once; how many the history keeps |
| `notifPos` | `"top-right"` | where the cards appear: `top-right`, `top-left`, `top`, `bottom-right`, `bottom-left`, `bottom` (settings → notifications: click a spot on the screen map, a sample card shows there); they keep clear of the bar and the dock |
| `osdPos` | `"bottom"` | the volume and brightness OSD: `bottom`, `top`, `center`, `left`, `right` or a corner (`top-left`, `top-right`, `bottom-left`, `bottom-right`); it keeps clear of the bar |
| `osdBright` | `true` | show the OSD when the brightness changes: the laptop backlight (keys, `brightnessctl`, the firmware) or a monitor over DDC/CI from the keys. A desktop monitor's brightness goes through `ddcutil` (its package brings the udev rule for `/dev/i2c-*`; the `i2c-dev` kernel module must be loaded): it is looked for once, when something needs it (the `bright` module, the control center, a brightness key), and again when a screen comes or goes |
| `osdVolume`, `osdLayout`, `osdCurtain` | `true`, `true`, `true` | toggle the volume, keyboard layout and stream curtain OSD popups individually (settings → notifications) |
| `notifOffset`, `osdOffset` | `10`, `64` | distance of the notification cards and of the OSD from their screen edge, px (0–400); next to the bar it is counted from the bar |
| `notifImages` | `true` | pictures in cards (icons and previews; at most 1024², files ≤ 16 MB) |
| `notifCast` | `false` | notifications show in recordings and streams; off: viewers never see them (yami-niri ≥ `.5` simply leaves them out, other niri blacks them out) |
| `audioNames` | `{}` | your names for sound devices (outputs and microphones): PipeWire name (`pactl list short sinks`, `pactl list short sources`) → label, e.g. `{"alsa_output.usb-…-00.analog-stereo": "Headphones"}` |
| `mediaArtNet` | `true` | album covers from the player's web links, or the picture of a YouTube video whose player gives none (`curl`, https after redirects, ≤ 16 MB); off: only local files |
| `lyricsNet` | `true` | lyrics from lrclib.net (artist, title and length are sent) when the player has none and there is no `.lrc` or `.txt` file next to the track; asked only while something shows lyrics (the music window or popup, the bar, the scene) or settings → music is open, answers cached in `~/.cache/yami/lyrics` |
| `btReconnect` | `true` | when Bluetooth turns on (and once per login), connect the paired and trusted headphones, speakers, keyboards and mice that are not connected yet; phones and computers connect by themselves. Settings → bluetooth |
| `backupDaily`, `backupKeep` | `true`, `7` | a backup of every setting once a day while the shell runs, and how many daily ones to keep (manual ones stay until you remove them). Settings → backups |
| `weatherCity`, `weatherUnits` | `""`, `"c"` | the `weather` bar module, popup and widget: a city (`Berlin`), coordinate-pinned `City @ lat, lon` (from live search or 1-click IP locate) or `latitude, longitude`, asked from open-meteo.com every 20 minutes with hourly + 5-day forecast, precipitation % and pressure; `f` gives °F and mph |
| `managePortals` | `false` | let yami write `*-portals.conf` for the running desktop; off removes only the files marked `# yami:` |
| `portalFiles` | `true` | with `managePortals`: file dialogs from yami-files (else GTK). `xdg-desktop-portal` is restarted by itself when the file changes, after a running screen share ends |

### Updates

`yami update` and settings → updates work on their own clone, `~/.local/share/yami/src` (your
working copy is never touched). A release is the newest `vX.Y.Z` tag; with `updateChannel`
`main` every commit of the branch is offered. Installing runs `install.sh --update` from the
new tree: it rebuilds from source, keeps every setting and needs no sudo. Nothing is replaced until every part has
built, and a module whose source did not change is not rebuilt. Before it starts, a rollback point goes to
`~/.local/state/yami/snapshots` (the last three are kept, `yami update snapshots` lists them): the programs and every
file the installer rewrites. A run that fails after it began changing things puts it all back by itself;
`yami update rollback` goes back to the newest point (your settings, screens and niri config are left as they are now). `yami update list` shows the last
eight releases with their signatures, `yami update to X.Y.Z` builds and installs one of them (only
what passes `updateVerify`). Before switching to an older version the settings are copied to
`~/.local/state/yami/settings-newer.json`; keys the older version dropped come back from it on the
next switch to a version at least as new. A switch to a whole version also rebuilds yami-niri at
that version's level (from the next login).

An update runs without sudo. When the components chosen at install time (`shot`, `games`, …)
want packages the system lacks — a new version brought a feature with a helper program — the
installer writes them to `~/.local/state/yami/packages-needed`; `yami update need` prints one
`sudo` command (`--run` runs it), `yami doctor` and settings → updates show it too, the tab with an
**install** button that opens it in a terminal. Only package names the repositories have go there.

| Key | Default | Meaning |
|---|---|---|
| `updateCheck`, `updateEvery` | `true`, `6` | check by itself at login and every N hours (only a check and a card: installing is your click) |
| `updateChannel` | `"release"` | `release` (stable SemVer tags only), `beta` (includes `-rc`/`-beta` prereleases) or `main` (every commit) |
| `updateMode` | `"auto"` | `auto` (signed ready binaries when available, else build from source), `prebuilt` (ready binaries only) or `source` (always compile from source) |
| `updatePower` | `"all"` | how much of the processor a build from source takes: `all`, `half` or `one` core; little memory lowers it by itself |
| `updateVerify` | `"auto"` | `auto`: once the installed version has keys in `keys/allowed_signers`, only tags signed by them install; `require`: never unsigned; `off`: no check |
| `updateAutoRollback` | `true` | automatically roll back to the fresh snapshot if the new `yami-shell` fails its startup health check |
| `updateSkip` | `""` | version string whose update notification is silenced (`yami update skip [VER\|clear]`) |
| `updateRepo` | `""` | another repository URL; empty: where the install came from |

### Keys

| Key | Default | Meaning |
|---|---|---|
| `binds` | `{}` | binding id → keys, e.g. `{"terminal": "Mod+Return", "launcher-2": ""}` (`""` turns it off). Ids: `yami-shell binds list` |
| `customBinds` | `[]` | your commands: `[{"key": "Mod+Shift+B", "cmd": "kitty -e btop"}]` (run with `sh -c`) |
| `flows` | `[]` | automation (settings → automation): `[{"when": "time", "arg": "22:00-07:00", "do": "dnd", "days": "all"}]`. `when`: `time` `app` (app-ids, `obs*`) `game` `cast` `battery` (percent) `unplugged` `power` `login`; `do`: `dnd` `night` `caffeine` `light` `dark` `saver` `performance` `wallpaper` `notify` `run` (the last three take `val`; `run` goes through `sh -c`); `days`: `all` `work` `weekend`. While the condition holds the action does too, then the previous state comes back; `notify` and `run` fire once. A theme or a file from elsewhere never brings rules in |
| `kbLayout` | `""` | keyboard layouts, xkb codes separated by commas (`"us,ru"`, `"de"`); empty: the system's layout with its variant (`localectl`, `/etc/default/keyboard`, `XKB_DEFAULT_LAYOUT`: a Dvorak or AZERTY keyboard stays one), and when that is plain `us` or nothing, from the system languages too (LANG and LC_*: English gives `us`, every other language adds its layout, non-Latin ones after `us`) |
| `kbSwitch` | `"grp:alt_shift_toggle"` | the xkb option that switches layouts (`grp:ctrl_shift_toggle`, `grp:caps_toggle`, `grp:alt_space_toggle`); empty: no switch |

Keys are written as niri does: `Mod` (Super), `Ctrl`, `Alt`, `Shift`, then a key name (`Q`,
`Slash`, `Page_Up`, `Print`, `XF86AudioMute`, `WheelScrollDown`). Anything the table cannot
express goes into your `~/.config/niri/config.kdl` below yami's line, in plain niri syntax, and wins.

### Bar modules from scripts

An executable file in `~/.config/yami/scripts/<name>` becomes the bar module `x:<name>` (settings
→ bar lists it with the built-in ones). The script prints a line on every update, plain text or
JSON; a script that keeps running streams lines, one that exits is run again after `interval`
seconds (10 by default). The same script can also be a desktop widget (settings → widgets →
script), where `\n` in the JSON `text` starts a new line; the bar shows the first line.

```sh
#!/bin/sh
# ~/.config/yami/scripts/weather: a 7×7 icon, the text, a theme colour, a click, every 10 minutes
t=$(curl -fs 'https://wttr.in/?format=%t' || echo '?')
printf '{"text":"%s","icon":"temp","color":"accent","click":"xdg-open https://wttr.in","interval":600}\n' "$t"
```

`color` is a theme role: `accent` `bright` `ok` `warn` `text` `dim`. `icon` is one of the shell's
7×7 icons, e.g. `cpu` `ram` `temp` `net` `wifi` `bt` `bell` `clock` `cal` `music` `play` `power`
`bolt` `leaf` `moon` `sun` `gauge` `chart` `drop` `folder` `image` `camera` `lock` `user` `gear`.

### Widgets

`widgetContrast` (default `true`): widgets without a frame follow the wallpaper under them: on a light
spot they are drawn with the light variant of the theme (dark text, a deeper accent), on a dark one
with the dark variant, and every letter gets a hard one-font-pixel shadow in the opposite tone, so a
clock stays readable on bright or busy wallpapers. Measured on the prepared wallpaper image after a
new wallpaper, a move, or a settings change.

`widgets` is a list of `{"id", "kind", "on", "x", "y", "w", "h", "source", "style", "anim", "size",
"color", "frame", "label", "seconds", "date", "align", "clockStyle", "clockFont", "plateShape", "plateTone",
"plateShadow", "opacity", "depthBehind", "text", "layout", "cover"}`: `kind` is `clock` `graph` `net` `media` `scene` `viz`
`cal` `weather` `bt` `script` `note` (`bt`: the connected Bluetooth devices with their battery, a click opens settings → bluetooth); graphs take `source` `cpu` `ram` `temp` `gpu` `swap` and
`style` `bars` `line` `blocks` `wave` `dots`; `media`, `scene` and `viz` take a `style` from `mediaViz`, and the first two a `layout` (`media`: `card` `poster` `strip`; `scene`: `stage` `vinyl` `lyrics` `city`) and their own `cover` (as in `music`, empty: the common one); clocks take `clockStyle` `digits` `stack` `outline` `day` `analog` `arc`, `clockFont` (any installed font, `"Family"` or `"Family:style=Bold"`; settings → windows, desktop → widgets → font shows them all) and `depthBehind` (places the clock behind the wallpaper subject); `w`/`h` of `0` uses the `size` preset, otherwise sets custom pixel dimensions (also resizable by dragging the bottom-right corner in edit mode); a `script` widget takes the script's file name as
`source`. `x`/`y` of -1 means the default place. Easier to arrange with the
mouse: settings → widgets, edit mode.

## files.json

| Key | Default | Meaning |
|---|---|---|
| `view` | `"grid"` | `grid` or `list` |
| `zoom` | `2` | icon size in the grid, 0…4 |
| `hidden`, `foldersFirst` | `false`, `true` | |
| `sort`, `desc` | `"name"`, `false` | `name` `size` `time` `type` |
| `thumbs`, `thumbMaxMb` | `true`, `40` | thumbnails, and the largest image to thumbnail, MB. The cache `~/.cache/yami/thumbs` (shared with the wallpaper picker) tidies itself once a day: thumbnails not opened for 120 days go, and it stays under 512 MB |
| `sidebar`, `info` | `true`, `false` | places on the left, details on the right |
| `devices` | `true` | drives, USB sticks, phones and cameras in the sidebar |
| `network` | `true` | the «network» section: mounted shares and «connect…» |
| `servers` | `[]` | addresses you connected to (`smb://nas/media`, `sftp://me@host/`), never with a password; one click mounts them again |
| `placesOrder` | `[]` | your order of the places: `home`, `desktop`, `documents`, `downloads`, `music`, `pictures`, `videos`, `trash` and bookmark paths; drag a place along the sidebar to set it |
| `placesHidden`, `devsHidden` | `[]`, `[]` | places and devices you hid (right click → hide; right click → show hidden brings them back) |
| `collapsed` | `[]` | folded sidebar sections: `places`, `devices`, `network` (a click on the section title) |
| `terminal` | `"kitty"` | «open terminal here» |
| `confirmTrash`, `singleClick`, `split` | `false` | |
| `width`, `height` | `1060`, `660` | window size at start |

Phones, cameras and network shares go through gvfs (`gio mount`): the packages `gvfs-mtp`
(Android), `gvfs-gphoto2` (cameras), `gvfs-afc` (iPhone) and `gvfs-smb` (Windows shares) add the
backends; sftp, ftp and WebDAV are in gvfs itself. A password is asked in the window and handed
to `gio` over a pipe; it is not stored. Kernel mounts (cifs, nfs, sshfs, rclone) show up too.
A phone shows in the sidebar as soon as file transfer is on (yami-agents mounts it by
itself). An encrypted drive (LUKS, BitLocker) asks for its password on a click (`yami-files
--unlock /dev/…` opens that window); udisks opens it, and «eject» locks it again before the
drive is powered off. A right click on a place or a drive opens it in a new tab or the other pane.

Its shortcuts are the usual ones (Ctrl+C/X/V, F2, Delete, Ctrl+T, Ctrl+L, Ctrl+H …) and match by
key position, so they work in any keyboard layout.

## yami-play

`yami-play [FILE|DIR|URL…]` plays every format ffmpeg knows through libmpv (the `mpv` package,
loaded at run time). One file opens its folder as a playlist in natural order. The position is
remembered in `~/.local/state/yami/play/` and frames are saved to the Pictures folder.
Keys: space pause, ←/→ 5 s (Shift 1 s, Ctrl 30 s), ↑/↓ or the wheel volume, F fullscreen, M mute,
N/P next/previous, [ ] speed, A audio track, S subtitles, L repeat, X pixel scaling, C save a
frame, `,` `.` frame step, 1…9 jump to 10…90 %, I details, Q quit. `YAMI_PLAY_OPTS="hwdec=no,…"`
passes extra mpv options. The look (palette, language, font) is the viewer's (`fontView`).

## yami-shot

`~/.config/yami/shot.json`, also edited by settings → screenshots and → recording.

| Key | Default | Meaning |
|---|---|---|
| `dir` | `""` | screenshot folder; empty: Pictures/Screenshots |
| `copy`, `save`, `loupe`, `notify` | `true` | copy, save, magnifier, notification |
| `delay` | `3` | timer, seconds |
| `confirm` | `space` | `space`: select, then Space or Enter takes the shot; `instant`: the shot is taken as soon as the mouse is released (area, window), and a full-screen shot at once, without the overlay |
| `prefix` | `yami` | the start of the file name |
| `hide` | `[]` | items off the panel under the selection: `pen`, `rect`, `arrow`, `marker`, `mosaic`, `count`, `pick`, `colors`, `sizes`, `undo`, `ocr`, `qr`, `copy`, `save`, `saveas`, `close` |
| `colors` | `[]` | your quick colours by place, `#rrggbb`; an empty string keeps the usual one |
| `recFormat` | `mp4` | recording: `mp4`, `webm`, `gif` |
| `recFps`, `gifFps` | `30`, `15` | frames a second of a video (5 to 60) and of a GIF |
| `recQuality` | `normal` | `small`, `normal`, `high` |
| `recSound` | `off` | `off`, `system`, `mic`, `both`; a GIF has no sound |
| `recCursor`, `recFrame` | `true` | the cursor in the recording; a frame around the area while it records (the frame itself is never recorded) |
| `recCount` | `3` | countdown, seconds; `0`: at once |
| `recNow` | `false` | the recording starts as soon as the area is selected, without the panel |
| `recEncoder` | `auto` | `auto`: the graphics card when it can, `gpu`, `cpu` |
| `recLimit` | `0` | stop after so many minutes; `0`: never |
| `gifWidth` | `800` | a wider GIF is scaled down to this; `0`: as on the screen |
| `gifDither` | `pixel` | halftones of a GIF: `pixel`, `soft`, `off` |
| `recDir` | `""` | folder of the recordings; empty: Videos/Recordings |

## yami-agents

`~/.config/yami/agents.json`, also edited by settings → services and by `yami-agents enable|disable PART`.
`yami-agents status` says what is on and who does the job.

| Key | Default | Meaning |
|---|---|---|
| `polkit` | `true` | the polkit password window; off: another agent |
| `screencast` | `true` | the screen-share picker and portal backend (niri); off: GNOME's window |
| `shortcuts` | `true` | apps' global keys (the GlobalShortcuts portal): a key an app sets in its own settings, such as Discord's push-to-talk, works in every window under niri and Hyprland; off: the compositor's portal |
| `automount` | `true` | drives, memory cards, discs, phones (Android file transfer), cameras and iPhones mount by themselves when plugged in |
| `automountOpen` | `false` | open what was mounted at once; off: a notification with «open» |

Global keys: the key is the one the app asks for (change it in the app's settings, Discord: «Push to
Talk»). The first time an app asks, a notification waits for «allow»; the apps you allowed and their
keys are kept in `~/.config/yami/shortcuts.json`, and a new key of an allowed app needs no new
question. Settings → services lists them, «forget» takes an app's keys away at once. The key still
reaches the window in focus, works in any keyboard layout and does nothing while the screen is locked.
An update of yami-agents keeps the keys working: the app needs no restart.

## yami-connect

The phone and this computer on one network, through the protocol of KDE Connect: on the phone the
KDE Connect app (F-Droid, Google Play), here the `yami-connect` service (the shell starts it when it
is installed; the bar module `phone`, the popup, the `phone` widget and settings → phone show it).
Pairing shows the same code on both screens. Files go to Downloads, the phone's notifications show
here with a reply field and their buttons, the clipboard follows, the music works both ways, the
battery and the signal show, calls show who is calling, «find the phone» rings it, the phone's files
open through `sshfs`. The phone reaches UDP 1716 and TCP 1716–1764: a firewall must let them in
(settings → phone shows the command for ufw and firewalld). `yami-connect help` lists the commands.

`~/.config/yami/connect.json`, also edited by settings → phone (`yami-connect reload` applies it):

| Key | Default | Meaning |
|---|---|---|
| `enabled` | `true` | the service runs; off: it stops and does not start |
| `name` | `""` | how this computer shows on the phone; empty: the host name |
| `downloadDir` | `""` | where received files go; empty: Downloads |
| `openReceived` | `false` | open a received file when the phone asks to (pictures, video, music and PDF only) |
| `notifications`, `muteApps` | `true`, `[]` | the phone's notifications here, except these apps |
| `clipIn`, `clipOut` | `true`, `false` | the clipboard from the phone; to the phone on every copy (`wl-paste --watch`, only while a paired phone is online) |
| `calls`, `pauseOnCall` | `true`, `true` | who is calling; the music pauses and resumes |
| `mediaRemote`, `volumeRemote` | `true`, `true` | the phone controls this computer's players (`playerctl`) and volume (`pactl`) |
| `findMe` | `true` | «find my device» on the phone plays a loud sound here until you press «found it» |
| `sendBattery`, `lowBattery` | `true`, `15` | this laptop's battery to the phone; a warning when the phone's battery falls to this (0: never) |
| `commands` | lock, suspend | commands the phone may run: `{"name": …, "command": …}` (`sh -c`) |

The buttons of the popup and the widget are the shell's settings (shell.json, settings → phone):

| Key | Default | Meaning |
|---|---|---|
| `phoneButtons` | `["send", "clip", "ring", "browse"]` | the popup's buttons in order, up to 6: `send` `clip` `ring` `browse` `link` (the clipboard's first line, a link opens on the phone) `ping` `play-pause` `previous` `next-track` `notes-clear` `settings`, or `c:N` for your own button N |
| `phoneWidget` | the same | the widget's buttons: a medium widget shows the first three, a large one four |
| `phoneCustom` | `[]` | your own buttons, up to 8: `{"name": …, "icon": …, "cmd": …}`; `cmd` runs through `sh -c` with `YAMI_PHONE` (the id of the phone shown) and `YAMI_PHONE_NAME`, e.g. `yami-connect send ~/file --to "$YAMI_PHONE"`. They run commands, so a theme never carries them and a backup or file from elsewhere comes back without them (`yami import --yes` brings them) |

The keys and the paired devices are data, not settings: `~/.local/share/yami/connect` (0700),
never in backups or themes.
