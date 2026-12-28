<div align="center">

<img src="assets/banner.png" alt="nullfetch banner" width="100%">

# nullfetch

**Fast system fetch, written in Rust.**  
Linux, macOS, Windows. Zero runtime dependencies. Logos, images, presets, command modules, script-friendly output.

<p>
  <a href="https://github.com/pybindi/nullfetch/releases"><img src="https://img.shields.io/github/v/release/pybindi/nullfetch?style=for-the-badge&color=478061&label=release" alt="Release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-2ea44f?style=for-the-badge" alt="MIT License"></a>
  <a href="#"><img src="https://img.shields.io/badge/runtime_deps-zero-brightgreen?style=for-the-badge" alt="Zero runtime deps"></a>
</p>

</div>

---

## What it is

`nullfetch` prints system info in your terminal, fast.  
v3 is Rust-native and aimed at quick startup with practical modules.

## Benchmarks (Linux reference machine, warmup, `NO_COLOR=1`)

| Command | Median | Min |
|---|---:|---:|
| `nullfetch --no-color --logo none` (8 default fields) | 1.3 ms | 1.1 ms |
| `nullfetch --no-color --logo none --json` | 1.3 ms | 1.1 ms |
| `nullfetch --only os,kernel,cpu,ram --no-color --logo none` | 1.2 ms | 1.0 ms |
| `nullfetch --all --no-network --no-color --logo none` (warm cache) | 3.1 ms | 2.7 ms |
| `fastfetch --logo none` | 8.3 ms | 7.6 ms |

Results depend on hardware, OS, cache, and selected modules. v3.2 avoids spawning `stty`, reads `/proc` instead of spawning `uname`, and skips hardware probes that only feed optional fields (such as the ACPI thermal zone) for plain text output.

## Install

### Cargo (all platforms with Rust)

```bash
cargo install --git https://github.com/pybindi/nullfetch.git
```

### From source

```bash
git clone https://github.com/pybindi/nullfetch.git
cd nullfetch
cargo build --release
```

Linux/macOS:

```bash
install -Dm755 target/release/nullfetch ~/.local/bin/nullfetch
# or
./install.sh
```

Windows (PowerShell):

```powershell
cargo build --release
Copy-Item .\target\release\nullfetch.exe $env:USERPROFILE\.local\bin\nullfetch.exe
```

Or run `nullfetch.bat` after build.

### Arch Linux (PKGBUILD)

```bash
git clone https://github.com/pybindi/nullfetch.git
cd nullfetch
makepkg -si
```

### Debian/Ubuntu (.deb)

```bash
./scripts/build-deb.sh
sudo dpkg -i dist/nullfetch_*_*.deb
```

### Void Linux (XBPS template)

Template is in `packaging/xbps/template`. Copy it into your `void-packages/srcpkgs/nullfetch/template`, set checksum, then:

```bash
./xbps-src pkg nullfetch
sudo xbps-install -R hostdir/binpkgs nullfetch
```

### Homebrew (formula template)

Template: `packaging/homebrew/nullfetch.rb`.

```bash
brew install --build-from-source ./packaging/homebrew/nullfetch.rb
```

### Scoop (Windows, template)

Template: `packaging/scoop/nullfetch.json`.

```powershell
scoop install ./packaging/scoop/nullfetch.json
```

### Winget / Chocolatey

Submission templates are in `packaging/winget/` and `packaging/chocolatey/`. Replace version/checksum before publishing.

### Prebuilt binaries

Release workflow builds archives for:
- Linux x86_64/aarch64
- macOS x86_64/aarch64
- Windows x86_64

Download from GitHub Releases.

## Usage

```bash
nullfetch
nullfetch --all
nullfetch --only cpu,ram,temperature
nullfetch --preset dev
nullfetch --explain
nullfetch --format json
nullfetch --json=compact
nullfetch --format markdown --only os,cpu,ram
nullfetch --oneline
nullfetch --title "{user}@{host}" --footer "{os}"
nullfetch --color-slot key="#7aa2f7" --color-slot value="#c0caf5"
nullfetch --export-config > ~/.config/nullfetch/exported.json
nullfetch --doctor
nullfetch --timing
```

### Command modules

```bash
nullfetch --only os,command:git:git\ branch\ --show-current
```

## Modules

**Default:** `user host os kernel cpu gpu ram disk`

**Extra:** `arch uptime boot_time loadavg cpu_cores swap disks network local_ip public_ip battery temperature resolution shell terminal de wm wm_theme theme icons font cursor packages processes init locale timezone date motherboard bios display audio bluetooth power`

Modules with rich structured data expose extra fields in `--format json` and in `format` templates. Availability depends on the OS and hardware; unsupported values are omitted rather than guessed.

| Module | Notable fields |
| --- | --- |
| `cpu` | `vendor`, `family`, `model`, `stepping`, `cache`, `cores`, `physical_cores`, `freq_ghz`, `freq_max_ghz`, `load`, `temp_c` |
| `gpu` | `count`, `vendor_id`, `device_id`, `driver`, `type`, `vram_mb`, `primary` |
| `ram` | `used`, `total`, `percent`, `free`, `buffers`, `cached`, `reclaimable`, `swap_total`, `swap_free`, `committed` |
| `disk` / `disks` | `mount`, `source`, `fs`, `options`, `read_only`, `count`, `mounts` |
| `display` | `resolution`, `count`, `refresh_hz`, `scale`, `primary` |
| `network` | `interface`, `ip`, `mac`, `speed_mbps`, `rx_bytes`, `tx_bytes`, `gateway`, `dns` |
| `battery` | `percent`, `status`, `health`, `cycles`, `energy_full_wh`, `energy_now_wh`, `time_to_empty_min`, `voltage` |
| `de` / `wm` | `session`, `version`, `protocol`, `detected` |
| `theme` / `icons` / `font` / `cursor` / `wm_theme` | `gtk`, `variant`, `name` |

Example:

```jsonc
{
  "modules": [
    { "type": "cpu", "key": "CPU", "format": "{name} [{vendor}, {physical_cores}c/{cores}t, {freq_ghz} GHz]" },
    { "type": "display", "format": "{resolution} @ {refresh_hz} Hz (scale {scale})" },
    { "type": "battery", "format": "{percent}% · health {health}% · {cycles} cycles" }
  ]
}
```

`{value}`/`{text}` always expand to the module's display text; any named field above can be used as a placeholder.

## Config

Config path: `~/.config/nullfetch/config.json` / `config.jsonc` (or `$XDG_CONFIG_HOME/...` on Unix; `%APPDATA%\nullfetch\...` on Windows). Set `NULLFETCH_CONFIG` or `--config FILE` to use another file.

```bash
nullfetch --gen-config            # write a commented example
nullfetch --show-config           # show the merged config
nullfetch --explain               # show effective settings + where they came from
nullfetch --set theme=gruvbox
nullfetch --set bar.width=18
nullfetch --set presets.tiny.logo=none
nullfetch --reset-config
```

JSONC is supported (comments and trailing commas). Settings can be top-level or grouped under `settings`; top-level keys win. Unknown keys are ignored so newer configs do not break older binaries. Modules can be strings or objects:

```jsonc
{
  // Inherit a base file first; this file wins.
  "include": ["./base.jsonc", "~/themes/nord"],

  "logo": {
    "type": "auto",
    "position": "left",
    "colors": ["#7aa2f7", "#c0caf5"]
  },
  "theme": {
    "base": "nord",
    "key": "#88c0d0",
    "separator": "#4c566a"
  },
  "layout": {
    "gap": 3,
    "keyAlign": "left",
    "keyWidth": 10,
    "padding": { "left": 1, "top": 1, "bottom": 1 },
    "title": "{user}@{host}",
    "footer": "{os} · {kernel}"
  },

  "modules": [
    "os",
    {
      "type": "cpu",
      "key": "CPU",
      "format": "{vendor} {model} · {physical_cores}c/{cores}t",
      "prefix": "  ",
      "keyColor": "#7aa2f7",
      "valueColor": "#c0caf5",
      "align": "right",
      "maxWidth": 90,
      "when": "{cpu.cores} >= 2",
      "transform": ["trim"],
      "style": ["bold"]
    },
    {
      "type": "ram",
      "colorBy": [
        { "gte": 90, "color": "bad" },
        { "gte": 60, "color": "warn" },
        { "default": true, "color": "good" }
      ]
    },
    { "type": "os", "map": { "Arch Linux": "Arch" } },
    { "type": "battery", "default": "n/a" },
    { "type": "command:git:git branch --show-current", "key": "Git", "hide": true }
  ]
}
```

### Layout, colors and module behavior

- **Layout:** `layout.gap`, `layout.logoPosition` (`left`/`right`/`top`/`bottom`/`none`), `layout.keyWidth` (number or `"auto"`), `layout.keyAlign` (`left`/`right`), `layout.padding` (number or `{left,right,top,bottom}`), `layout.title`, `layout.footer`. The same options are available as `--gap`, `--logo-position`, `--key-width`, `--key-align`, `--padding-left/-top/-bottom`, `--title`, and `--footer`.
- **Colors:** `theme` can be a built-in name or an object with `base` plus slots (`accent`, `key`, `value`, `logo`, `separator`, `title`, `footer`, `good`, `warn`, `bad`). The top-level `colors` object sets slots directly, and `--color-slot SLOT=COLOR[;COLOR...]` is repeatable. A slot may contain an array of colors; logo lines and values cycle through them.
- **Logo palette:** `logo.colors` (or `--logo-colors r,g,b` / `--logo-color`) cycles colors line by line. `logo.position` or `--logo-position` places the logo.
- **Module behavior:** `style` (`bold`, `dim`, `italic`, `underline`), `transform` (`upper`, `lower`, `trim`, `replace:from:to`, `prefix:text`, `suffix:text`, `truncate:N`), `join` (separator for multiline/field values), `map` (literal replacements applied to the rendered value and template output), `when` (conditional display such as `{cpu.cores} >= 4`, `not {battery.percent} < 20`, or `{battery.status} == Charging`), `default` (fallback when a value is missing), and `colorBy`/`valueColorBy` (first matching rule picks the value color; supports numeric `lt/lte/gt/gte/eq`, string `equals/notEquals/contains/notContains/startsWith/endsWith`, and a `default` fallback). Colors in rules can be hex, named colors, or slots such as `good`, `warn`, and `bad`.
- **Titles, footers and templates** can reference modules and fields with `{module}` / `{module.field}` (for example `{ram.percent}` or `{cpu.cores}`). Modules referenced only by a template are collected automatically.

### Module options

| Key | Meaning |
| --- | --- |
| `type` | Module name, layout item, or `command:<name>:<command>` |
| `key` / `label` | Label shown before the value |
| `format` / `template` | Template using `{value}`/`{text}` and rich fields |
| `prefix`, `suffix` | Literal text around the whole line |
| `separator` | Per-module key/value separator |
| `keyColor`, `valueColor` | Hex or named colors or color slots |
| `colorBy` / `valueColorBy` | Rules that color the value by its numeric or string fields |
| `style` | `bold`, `dim`, `italic`, `underline` |
| `transform` | `upper`, `lower`, `trim`, `replace:from:to`, `prefix:text`, `suffix:text`, `truncate:N` |
| `join` | Separator for multiline values and field values |
| `map` | Literal substring replacements (`{"old": "new"}`) |
| `when` | Condition for showing the module |
| `default` | Fallback text when the value is missing |
| `align` | `left`, `right` (default) or `auto` |
| `maxWidth` | Truncate the rendered line |
| `hide` / `hidden` / `enabled: false` | Temporarily skip a module |

### Includes, presets and environment

`include`/`extends` accepts a string or an array. Relative paths resolve from the including file; objects are deep-merged and later files win.

Presets are named config overlays. A preset may compose another config preset or a built-in preset with `extends` (or `include`), and `--preset` accepts a comma-separated list to layer presets in order:

```jsonc
{
  "presets": {
    "base": { "theme": "nord", "modules": ["os", "kernel", "cpu", "ram"] },
    "laptop": {
      "extends": "base",
      "modules": ["user", "os", "cpu", "ram", "battery", "network"]
    },
    "compact": { "extends": "minimal", "layout": { "gap": 1 } }
  }
}
```

```bash
nullfetch --preset laptop        # built-in presets still work
nullfetch --preset base,laptop   # later presets win
NULLFETCH_PRESET=laptop nullfetch
nullfetch --export-config        # print the effective config as JSON
nullfetch --export-config out.json
```

Cycles in preset composition and unknown names are reported as errors. Explicit CLI flags win over preset and config values.

Environment overrides sit between the config file and CLI flags, so CLI always wins:

```bash
NULLFETCH_THEME=matrix NULLFETCH_LOGO=none nullfetch
NULLFETCH_NO_COLOR=1 NULLFETCH_FORMAT=oneline nullfetch
NULLFETCH_NO_NETWORK=1 nullfetch --all
```

Supported: `NULLFETCH_CONFIG`, `NULLFETCH_THEME`, `NULLFETCH_LOGO`, `NULLFETCH_COLOR`, `NULLFETCH_ACCENT`, `NULLFETCH_SEPARATOR`, `NULLFETCH_FORMAT`, `NULLFETCH_PRESET`, `NULLFETCH_IMAGE`, `NULLFETCH_IMAGE_MODE`, `NULLFETCH_IMAGE_POSITION`, `NULLFETCH_GAP`, `NULLFETCH_LOGO_POSITION`, `NULLFETCH_LOGO_COLORS`, `NULLFETCH_KEY_ALIGN`, `NULLFETCH_KEY_WIDTH`, `NULLFETCH_TITLE`, `NULLFETCH_FOOTER`, `NULLFETCH_BAR_STYLE`, `NULLFETCH_BAR_WIDTH`, `NULLFETCH_CACHE_TTL`, `NULLFETCH_NO_COLOR`, `NULLFETCH_NO_LOGO`, `NULLFETCH_NO_CACHE`, `NULLFETCH_NO_NETWORK`, `NULLFETCH_COMPACT`, `NULLFETCH_ASCII`, `NULLFETCH_ONELINE`, `NULLFETCH_ALL`, `NULLFETCH_TIMING`.

## Output formats

`text`, `json`, `csv`, `markdown`, `oneline`.

`--json` keeps the practical v1.9 shape. Additional modes:

```bash
nullfetch --json=compact     # one line, script friendly
nullfetch --json=detailed    # all rich fields + "schemaVersion": 1
nullfetch --json-pretty      # same as --json
```

## Images / logos

```bash
nullfetch --logo arch
nullfetch --image ~/wallpaper.png --image-mode blocks
nullfetch --list-image-modes
```

Modes: `auto blocks ascii kitty iterm chafa viu jp2 img2txt timg sixel` (external modes use installed tools when available).

## Development

```bash
cargo build --release
cargo test
python3 -m pytest -q --ignore=nullfetch --ignore=target
python3 scripts/bench.py --runs 15
```

`scripts/bench.py` reports median/min startup time for the default view, JSON, minimal fields, and the full warm-cache view. Use `--fastfetch` to include a local `fastfetch` comparison when it is installed.

## License

MIT. See [LICENSE](LICENSE).
