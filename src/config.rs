use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

pub fn config_home() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg);
    }
    if cfg!(windows)
        && let Ok(app) = std::env::var("APPDATA")
        && !app.is_empty()
    {
        return PathBuf::from(app);
    }
    dirs_home().join(".config")
}

pub fn dirs_home() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_path(override_path: Option<&str>) -> PathBuf {
    if let Some(p) = override_path {
        return expand_path(p);
    }
    if let Ok(p) = std::env::var("NULLFETCH_CONFIG")
        && !p.is_empty()
    {
        return expand_path(&p);
    }
    config_home().join("nullfetch").join("config.json")
}

pub fn legacy_config_path(override_path: Option<&str>) -> Option<PathBuf> {
    if override_path.is_some() {
        return None;
    }
    let p = config_home().join("nullfetch").join("config.json");
    if p.exists() { Some(p) } else { None }
}

pub fn cache_dir() -> PathBuf {
    if let Ok(xdg) = std::env::var("XDG_CACHE_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("nullfetch");
    }
    if cfg!(windows)
        && let Ok(local) = std::env::var("LOCALAPPDATA")
        && !local.is_empty()
    {
        return PathBuf::from(local).join("nullfetch").join("cache");
    }
    dirs_home().join(".cache").join("nullfetch")
}

pub fn expand_path(p: &str) -> PathBuf {
    if p == "~" {
        return dirs_home();
    }
    if let Some(rest) = p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
        return dirs_home().join(rest);
    }
    PathBuf::from(p)
}

pub fn strip_jsonc(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_str = false;
    let mut esc = false;
    let mut line_comment = false;
    let mut block_comment = false;
    while let Some(c) = chars.next() {
        if line_comment {
            if c == '\n' {
                line_comment = false;
                out.push(c);
            }
            continue;
        }
        if block_comment {
            if c == '*' && chars.peek() == Some(&'/') {
                chars.next();
                block_comment = false;
            }
            continue;
        }
        if in_str {
            out.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        if c == '"' {
            in_str = true;
            out.push(c);
            continue;
        }
        if c == '/' {
            match chars.peek() {
                Some('/') => {
                    chars.next();
                    line_comment = true;
                    continue;
                }
                Some('*') => {
                    chars.next();
                    block_comment = true;
                    continue;
                }
                _ => {}
            }
        }
        out.push(c);
    }
    // remove trailing commas before } or ]
    let mut cleaned = String::with_capacity(out.len());
    let chars: Vec<char> = out.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            cleaned.push(c);
            i += 1;
            let mut esc = false;
            while i < chars.len() {
                let x = chars[i];
                cleaned.push(x);
                i += 1;
                if esc {
                    esc = false;
                    continue;
                }
                if x == '\\' {
                    esc = true;
                    continue;
                }
                if x == '"' {
                    break;
                }
            }
            continue;
        }
        if c == ',' {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && (chars[j] == '}' || chars[j] == ']') {
                i += 1;
                continue;
            }
        }
        cleaned.push(c);
        i += 1;
    }
    cleaned
}

/// Recursively merge `over` into `base`. Objects are merged key by key;
/// everything else (including arrays) is replaced by the newer value.
pub fn deep_merge(base: &mut Value, over: Value) {
    match (base, over) {
        (Value::Object(base_map), Value::Object(over_map)) => {
            for (k, v) in over_map {
                match base_map.get_mut(&k) {
                    Some(slot) => deep_merge(slot, v),
                    None => {
                        base_map.insert(k, v);
                    }
                }
            }
        }
        (base, over) => *base = over,
    }
}

pub fn resolved_path(path: &Path) -> PathBuf {
    resolve_existing(path)
}

fn resolve_existing(path: &Path) -> PathBuf {
    if path.exists() {
        return path.to_path_buf();
    }
    // A path without an extension may refer to either JSONC or JSON.
    if path.extension().is_none() {
        let jsonc = path.with_extension("jsonc");
        if jsonc.exists() {
            return jsonc;
        }
        let json = path.with_extension("json");
        if json.exists() {
            return json;
        }
    }
    if path.extension().and_then(|e| e.to_str()) == Some("json") {
        let jsonc = path.with_extension("jsonc");
        if jsonc.exists() {
            return jsonc;
        }
    }
    path.to_path_buf()
}

fn includes_of(v: &Value) -> Result<Vec<String>, String> {
    let raw = v.get("include").or_else(|| v.get("extends"));
    let Some(raw) = raw else {
        return Ok(vec![]);
    };
    let items = match raw {
        Value::String(s) => vec![s.clone()],
        Value::Array(a) => {
            let mut out = vec![];
            for item in a {
                let Some(s) = item.as_str() else {
                    return Err("config 'include' entries must be strings".into());
                };
                out.push(s.to_string());
            }
            out
        }
        _ => return Err("config 'include' must be a string or an array of strings".into()),
    };
    Ok(items)
}

fn expand_include(raw: &str, parent: &Path) -> PathBuf {
    let p = expand_path(raw);
    if p.is_absolute() {
        p
    } else {
        parent.parent().unwrap_or_else(|| Path::new(".")).join(p)
    }
}

fn load_inner(
    path: &Path,
    visited: &mut Vec<PathBuf>,
    allow_missing: bool,
) -> Result<Value, String> {
    let resolved = resolve_existing(path);
    if !resolved.exists() {
        if allow_missing {
            return Ok(json!({}));
        }
        return Err(format!("included config not found: {}", resolved.display()));
    }
    let canonical = fs::canonicalize(&resolved).unwrap_or_else(|_| resolved.clone());
    if visited.contains(&canonical) {
        return Err(format!(
            "config include cycle detected at {}",
            resolved.display()
        ));
    }
    if visited.len() >= 16 {
        return Err("config include depth exceeds 16 levels".into());
    }
    let text = fs::read_to_string(&resolved).map_err(|e| {
        format!(
            "cannot load config {}: {}; use --reset-config",
            resolved.display(),
            e
        )
    })?;
    let current: Value = if text.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(&strip_jsonc(&text)).map_err(|e| {
            format!(
                "cannot load config {}: {}; use --reset-config",
                resolved.display(),
                e
            )
        })?
    };
    let includes = includes_of(&current)?;

    visited.push(canonical);
    let mut merged = json!({});
    for inc in includes {
        let inc_path = expand_include(&inc, &resolved);
        let inc_value = load_inner(&inc_path, visited, false)?;
        deep_merge(&mut merged, inc_value);
    }
    deep_merge(&mut merged, current);
    visited.pop();
    Ok(merged)
}

pub fn load_config(path: &Path) -> Result<Value, String> {
    let mut visited = Vec::new();
    let mut value = load_inner(path, &mut visited, true)?;
    if let Some(legacy) = legacy_config_path(None)
        && value.as_object().is_some_and(|o| o.is_empty())
        && legacy != path
    {
        value = load_inner(&legacy, &mut visited, true)?;
    }
    Ok(value)
}

fn write_text(path: &Path, body: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, body).map_err(|e| e.to_string())?;
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn write_config(path: &Path, data: &Value) -> Result<(), String> {
    let body = serde_json::to_string_pretty(data).map_err(|e| e.to_string())? + "\n";
    write_text(path, &body)
}

pub fn write_example(path: &Path) -> Result<(), String> {
    write_text(path, EXAMPLE_CONFIG)
}

pub const EXAMPLE_CONFIG: &str = r##"{
  // nullfetch configuration (JSON with comments).
  // Docs: https://github.com/pybindi/nullfetch#config
  "$schema": "https://raw.githubusercontent.com/pybindi/nullfetch/main/schema.json",

  // Inherit settings from other files. Later files win; this file wins over all.
  // Relative paths are resolved from this file. `~` is expanded.
  // "include": ["~/.config/nullfetch/base.jsonc", "themes/nord"],

  "logo": {
    "type": "auto",        // logo name, "auto" or "none"
    "position": "left",    // left right top bottom none
    "colors": ["#7aa2f7", "#c0caf5"] // palette cycles per logo line
  },
  "theme": {
    "base": "default",     // default mono light neon dark nord gruvbox dracula tokyo solarized matrix
    // Optional color slots override the theme: accent, key, value, logo,
    // separator, title, footer, good, warn, bad. Values may be arrays.
    "key": "#7aa2f7",
    "separator": "#4c566a"
  },
  "color": "auto",         // auto always never
  "accent": "#7aa2f7",     // optional accent (hex or named color)
  "separator": ": ",
  "compact": false,
  "ascii": false,
  "bar": { "style": "blocks", "width": 12 },

  // Layout: spacing, label alignment, padding, and optional templated title/footer.
  "layout": {
    "gap": 2,
    "logoPosition": "left",
    "keyWidth": "auto",
    "keyAlign": "right",
    "padding": { "left": 0, "top": 0, "bottom": 0 },
    // "title": "{user}@{host}",
    // "footer": "{os} · {kernel}"
  },

  // Visible modules, in order. Strings are shortcuts for {"type": "..."}.
  // Module objects can add format, colorBy, style, transform, join, map,
  // when, default, keyColor, valueColor, prefix, suffix, separator,
  // align, maxWidth, and hide. Examples:
  //   { "type": "cpu", "transform": ["upper"], "style": ["bold"] }
  //   { "type": "ram", "colorBy": [
  //       { "gte": 90, "color": "bad" },
  //       { "gte": 60, "color": "warn" },
  //       { "default": true, "color": "good" } ] }
  //   { "type": "os", "map": { "Arch Linux": "Arch" } }
  //   { "type": "battery", "when": "{battery.percent} >= 20" }
  //   { "type": "display", "format": "{resolution} @ {refresh_hz} Hz" }
  "modules": [
    "user",
    "host",
    "os",
    "kernel",
    "cpu",
    "gpu",
    "ram",
    "disk"
  ],

  // Reusable presets: use with --preset NAME or NULLFETCH_PRESET=NAME.
  // A preset is merged over this file before command-line arguments are applied.
  // Presets can compose config or built-in presets with "extends".
  "presets": {
    "quick": {
      "logo": "none",
      "modules": ["os", "kernel", "cpu", "ram"]
    },
    "work": {
      "extends": "quick",
      "layout": { "gap": 1 }
    },
    "laptop": {
      "extends": "minimal",
      "modules": ["user", "host", "os", "kernel", "cpu", "gpu", "ram", "battery", "network", "display"]
    }
  }
}
"##;
