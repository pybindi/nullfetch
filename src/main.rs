mod cache;
mod config;
mod image;
mod logos;
mod modules;
mod render;

use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::process::ExitCode;
use std::thread;
use std::time::Instant;

const VERSION: &str = "3.3.0";
const FIELDS: &[&str] = &["user", "host", "os", "kernel", "cpu", "gpu", "ram", "disk"];
const ALL_FIELDS: &[&str] = &[
    "user",
    "host",
    "os",
    "kernel",
    "arch",
    "uptime",
    "boot_time",
    "loadavg",
    "cpu",
    "cpu_cores",
    "gpu",
    "ram",
    "swap",
    "disk",
    "disks",
    "network",
    "local_ip",
    "public_ip",
    "battery",
    "temperature",
    "resolution",
    "shell",
    "terminal",
    "de",
    "wm",
    "wm_theme",
    "theme",
    "icons",
    "font",
    "cursor",
    "packages",
    "processes",
    "init",
    "locale",
    "timezone",
    "date",
    "motherboard",
    "bios",
    "display",
    "audio",
    "bluetooth",
    "power",
];
const EXTRA_FIELDS: &[&str] = &[
    "arch",
    "uptime",
    "boot_time",
    "loadavg",
    "cpu_cores",
    "swap",
    "disks",
    "network",
    "local_ip",
    "public_ip",
    "battery",
    "temperature",
    "resolution",
    "shell",
    "terminal",
    "de",
    "wm",
    "wm_theme",
    "theme",
    "icons",
    "font",
    "cursor",
    "packages",
    "processes",
    "init",
    "locale",
    "timezone",
    "date",
    "motherboard",
    "bios",
    "display",
    "audio",
    "bluetooth",
    "power",
];
const IMAGE_MODES: &[&str] = &[
    "auto", "blocks", "ascii", "kitty", "iterm", "chafa", "viu", "jp2", "img2txt", "timg", "sixel",
];
const THEMES: &[&str] = &[
    "default",
    "mono",
    "light",
    "neon",
    "dark",
    "nord",
    "gruvbox",
    "dracula",
    "tokyo",
    "solarized",
    "matrix",
];
const SLOW_FIELDS: &[&str] = &[
    "public_ip",
    "packages",
    "resolution",
    "temperature",
    "battery",
    "audio",
    "bluetooth",
    "display",
    "theme",
    "icons",
    "font",
    "cursor",
    "wm_theme",
    "wm",
    "de",
    "terminal",
    "gpu",
];

#[derive(Clone, Debug)]
pub(crate) struct ModuleSpec {
    pub(crate) kind: String,
    pub(crate) key: Option<String>,
    pub(crate) format: Option<String>,
    pub(crate) key_color: Option<String>,
    pub(crate) value_color: Option<String>,
    pub(crate) color_by: Vec<ColorRule>,
    pub(crate) style: Vec<String>,
    pub(crate) transform: Vec<String>,
    pub(crate) join: Option<String>,
    pub(crate) map: BTreeMap<String, String>,
    pub(crate) prefix: String,
    pub(crate) suffix: String,
    pub(crate) separator: Option<String>,
    pub(crate) align: Option<String>,
    pub(crate) max_width: Option<usize>,
    pub(crate) hide: bool,
    pub(crate) when: Option<String>,
    pub(crate) default: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct ColorRule {
    pub(crate) field: String,
    pub(crate) op: String,
    pub(crate) value: f64,
    pub(crate) text: Option<String>,
    pub(crate) color: String,
}

impl ModuleSpec {
    fn simple(kind: String) -> Self {
        Self {
            kind,
            key: None,
            format: None,
            key_color: None,
            value_color: None,
            color_by: vec![],
            style: vec![],
            transform: vec![],
            join: None,
            map: BTreeMap::new(),
            prefix: String::new(),
            suffix: String::new(),
            separator: None,
            align: None,
            max_width: None,
            hide: false,
            when: None,
            default: None,
        }
    }
    fn display_key(&self) -> String {
        self.key.clone().unwrap_or_else(|| label(&self.kind))
    }
    fn is_builtin(&self) -> bool {
        !matches!(
            self.kind.as_str(),
            "break" | "separator" | "title" | "custom"
        )
    }
}

fn is_slow(field: &str) -> bool {
    field.starts_with("command:") || SLOW_FIELDS.contains(&field)
}

fn label(key: &str) -> String {
    if key.starts_with("command:") {
        let parts: Vec<&str> = key.splitn(3, ':').collect();
        if parts.len() == 3 {
            return parts[1].to_string();
        }
    }
    match key {
        "user" => "USER",
        "host" => "HOST",
        "os" => "OS",
        "kernel" => "kernel",
        "arch" => "arch",
        "uptime" => "uptime",
        "boot_time" => "boot",
        "loadavg" => "load",
        "cpu" => "CPU",
        "cpu_cores" => "cores",
        "gpu" => "GPU",
        "ram" => "RAM",
        "swap" => "swap",
        "disk" => "disk",
        "disks" => "disks",
        "network" => "network",
        "local_ip" => "local ip",
        "public_ip" => "public ip",
        "battery" => "battery",
        "temperature" => "temp",
        "resolution" => "resolution",
        "shell" => "shell",
        "terminal" => "terminal",
        "de" => "DE",
        "wm" => "WM",
        "packages" => "packages",
        "processes" => "processes",
        "init" => "init",
        "locale" => "locale",
        "timezone" => "timezone",
        "date" => "date",
        "motherboard" => "board",
        "bios" => "bios",
        "display" => "display",
        "audio" => "audio",
        "bluetooth" => "bt",
        "power" => "power",
        "wm_theme" => "WM theme",
        "theme" => "theme",
        "icons" => "icons",
        "font" => "font",
        "cursor" => "cursor",
        _ => key,
    }
    .to_string()
}

#[derive(Clone, Debug)]
pub(crate) struct Opts {
    help: bool,
    version: bool,
    logo: bool,
    logo_name: String,
    logo_file: Option<String>,
    logo_color1: Option<String>,
    logo_color2: Option<String>,
    logo_colors: Vec<String>,
    accent: Option<String>,
    color: bool,
    color_mode: String,
    theme: String,
    preset: Option<String>,
    compact: bool,
    ascii: bool,
    width: Option<usize>,
    oneline: bool,
    list_logos: bool,
    list_fields: bool,
    list_image_modes: bool,
    list_presets: bool,
    doctor: bool,
    explain: bool,
    json: bool,
    json_mode: String,
    only: Option<String>,
    all: bool,
    image: Option<String>,
    image_mode: String,
    image_width: Option<usize>,
    image_height: Option<usize>,
    image_position: String,
    image_bg: Option<String>,
    separator: String,
    bar_style: String,
    bar_width: usize,
    format: String,
    cache_ttl: i64,
    no_cache: bool,
    no_network: bool,
    timing: bool,
    save_config: bool,
    show_config: bool,
    reset_config: bool,
    init_config: bool,
    gen_config: bool,
    set_value: Option<String>,
    config_file: Option<String>,
    gap: usize,
    logo_position: String,
    key_width: Option<usize>,
    key_align: String,
    padding_left: usize,
    padding_top: usize,
    padding_bottom: usize,
    title: Option<String>,
    footer: Option<String>,
    colors: BTreeMap<String, Vec<String>>,
    export_config: Option<Option<String>>,
}

impl Default for Opts {
    fn default() -> Self {
        Self {
            help: false,
            version: false,
            logo: true,
            logo_name: "auto".into(),
            logo_file: None,
            logo_color1: None,
            logo_color2: None,
            logo_colors: vec![],
            accent: None,
            color: render::color_enabled(),
            color_mode: "auto".into(),
            theme: "default".into(),
            preset: None,
            compact: false,
            ascii: false,
            width: None,
            oneline: false,
            list_logos: false,
            list_fields: false,
            list_image_modes: false,
            list_presets: false,
            doctor: false,
            explain: false,
            json: false,
            json_mode: String::new(),
            only: None,
            all: false,
            image: None,
            image_mode: "auto".into(),
            image_width: None,
            image_height: None,
            image_position: "side".into(),
            image_bg: None,
            separator: ": ".into(),
            bar_style: "blocks".into(),
            bar_width: 12,
            format: "text".into(),
            cache_ttl: 300,
            no_cache: false,
            no_network: false,
            timing: false,
            save_config: false,
            show_config: false,
            reset_config: false,
            init_config: false,
            gen_config: false,
            set_value: None,
            config_file: None,
            gap: 2,
            logo_position: "left".into(),
            key_width: None,
            key_align: "right".into(),
            padding_left: 0,
            padding_top: 0,
            padding_bottom: 0,
            title: None,
            footer: None,
            colors: BTreeMap::new(),
            export_config: None,
        }
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("nullfetch: {msg}");
    eprintln!("try 'nullfetch --help'");
    std::process::exit(2);
}

fn parse_u(text: &str, name: &str, min: usize) -> usize {
    let n = text
        .parse::<usize>()
        .unwrap_or_else(|_| fail(&format!("invalid {name}: {text}")));
    if n < min {
        fail(&format!("{name} must be at least {min}: {text}"));
    }
    n
}

fn parse_args(args: &[String]) -> Opts {
    let mut o = Opts::default();
    let mut i = 0usize;
    while i < args.len() {
        let a = &args[i];
        let (key, val_inline) = if let Some((k, v)) = a.split_once('=') {
            (k.to_string(), Some(v.to_string()))
        } else {
            (a.to_string(), None)
        };
        let mut take_val = |name: &str| -> String {
            if let Some(v) = val_inline.clone() {
                return v;
            }
            i += 1;
            if i >= args.len() {
                fail(&format!("missing value for {name}"));
            }
            args[i].clone()
        };
        match key.as_str() {
            "-h" | "--help" => o.help = true,
            "--version" => o.version = true,
            "--no-logo" => {
                o.logo = false;
                o.logo_name = "none".into();
            }
            "--logo" => {
                let v = take_val("--logo");
                o.logo_name = v.clone();
                o.logo = v != "none";
                if v != "none" {
                    o.logo_file = None;
                }
            }
            "--logo-file" => {
                o.logo_file = Some(take_val("--logo-file"));
                o.logo = true;
            }
            "--logo-color-1" => o.logo_color1 = Some(take_val("--logo-color-1")),
            "--logo-color-2" => o.logo_color2 = Some(take_val("--logo-color-2")),
            "--logo-color" | "--logo-colors" => {
                let v = take_val(&key);
                o.logo_colors = v
                    .split(',')
                    .map(|x| x.trim().to_string())
                    .filter(|x| !x.is_empty())
                    .collect();
            }
            "--gap" => o.gap = parse_u(&take_val("--gap"), "gap", 0),
            "--logo-position" => {
                let v = take_val("--logo-position");
                if !["left", "right", "top", "bottom", "none"].contains(&v.as_str()) {
                    fail(&format!("unknown logo position: {v}"));
                }
                o.logo_position = v;
                if o.logo_position == "none" {
                    o.logo = false;
                    o.logo_name = "none".into();
                }
            }
            "--key-width" => {
                let v = take_val("--key-width");
                if v == "auto" {
                    o.key_width = None;
                } else {
                    o.key_width = Some(parse_u(&v, "key-width", 0));
                }
            }
            "--key-align" => {
                let v = take_val("--key-align");
                if !["left", "right"].contains(&v.as_str()) {
                    fail(&format!("unknown key align: {v}"));
                }
                o.key_align = v;
            }
            "--padding-left" => {
                o.padding_left = parse_u(&take_val("--padding-left"), "padding-left", 0)
            }
            "--padding-top" => {
                o.padding_top = parse_u(&take_val("--padding-top"), "padding-top", 0)
            }
            "--padding-bottom" => {
                o.padding_bottom = parse_u(&take_val("--padding-bottom"), "padding-bottom", 0)
            }
            "--title" => o.title = Some(take_val("--title")),
            "--footer" => o.footer = Some(take_val("--footer")),
            "--color-slot" => {
                let v = take_val("--color-slot");
                let Some((slot, colors)) = v.split_once('=') else {
                    fail("--color-slot expects SLOT=COLOR[;COLOR...]");
                };
                let list: Vec<String> = colors
                    .split(';')
                    .map(|x| x.trim().to_string())
                    .filter(|x| !x.is_empty())
                    .collect();
                if !list.is_empty() {
                    o.colors.insert(slot.trim().to_ascii_lowercase(), list);
                }
            }
            "--export-config" => {
                let next = args.get(i + 1).filter(|s| !s.starts_with('-')).cloned();
                let file = val_inline.clone().or(next);
                if file.is_some() {
                    i += 1;
                }
                o.export_config = Some(file);
            }
            "--accent" => o.accent = Some(take_val("--accent")),
            "--color" => {
                let v = take_val("--color");
                match v.as_str() {
                    "auto" => {
                        o.color = render::color_enabled();
                        o.color_mode = "auto".into();
                    }
                    "always" => {
                        o.color = true;
                        o.color_mode = "always".into();
                    }
                    "never" => {
                        o.color = false;
                        o.color_mode = "never".into();
                    }
                    _ => fail(&format!("invalid color mode: {v}")),
                }
            }
            "--no-color" => {
                o.color = false;
                o.color_mode = "never".into();
            }
            "--theme" => {
                let v = take_val("--theme");
                if !THEMES.contains(&v.as_str()) {
                    fail(&format!("unknown theme: {v}"));
                }
                o.theme = v;
            }
            "--preset" => o.preset = Some(take_val("--preset")),
            "--compact" => o.compact = true,
            "--ascii" => o.ascii = true,
            "--width" => {
                let v = take_val("--width");
                let n = v
                    .parse::<usize>()
                    .unwrap_or_else(|_| fail(&format!("invalid width: {v}")));
                if n < 20 {
                    fail(&format!("width must be at least 20: {v}"));
                }
                o.width = Some(n);
            }
            "--oneline" => o.oneline = true,
            "--list-logos" => o.list_logos = true,
            "--list-fields" => o.list_fields = true,
            "--list-image-modes" => o.list_image_modes = true,
            "--list-presets" => o.list_presets = true,
            "--doctor" => o.doctor = true,
            "--explain" => o.explain = true,
            "--json" => {
                o.json = true;
                o.format = "json".into();
                o.json_mode = match val_inline.as_deref() {
                    Some("compact") => "compact".into(),
                    Some("detailed") => "detailed".into(),
                    Some("pretty") | None => "pretty".into(),
                    Some(other) => fail(&format!(
                        "unknown json mode: {other} (use pretty, compact or detailed)"
                    )),
                };
            }
            "--json-compact" => {
                o.json = true;
                o.format = "json".into();
                o.json_mode = "compact".into();
            }
            "--json-detailed" => {
                o.json = true;
                o.format = "json".into();
                o.json_mode = "detailed".into();
            }
            "--json-pretty" => {
                o.json = true;
                o.format = "json".into();
                o.json_mode = "pretty".into();
            }
            "-o" | "--only" => o.only = Some(take_val(&key)),
            "--all" => o.all = true,
            "--image" | "--image-file" => o.image = Some(take_val("--image")),
            "--image-mode" => {
                let v = take_val("--image-mode");
                if !IMAGE_MODES.contains(&v.as_str()) {
                    fail(&format!("unknown image mode: {v}"));
                }
                o.image_mode = v;
            }
            "--image-width" => {
                o.image_width = Some(parse_u(&take_val("--image-width"), "image-width", 1))
            }
            "--image-height" => {
                o.image_height = Some(parse_u(&take_val("--image-height"), "image-height", 1))
            }
            "--image-position" => {
                let v = take_val("--image-position");
                if !["side", "top", "bottom"].contains(&v.as_str()) {
                    fail(&format!("unknown image position: {v}"));
                }
                o.image_position = v;
            }
            "--image-bg" => o.image_bg = Some(take_val("--image-bg")),
            "--separator" => o.separator = take_val("--separator"),
            "--bar-width" => o.bar_width = parse_u(&take_val("--bar-width"), "bar-width", 1),
            "--bar-style" => {
                let v = take_val("--bar-style");
                if !["blocks", "ascii", "arrows", "dots", "lines"].contains(&v.as_str()) {
                    fail(&format!("unknown bar style: {v}"));
                }
                o.bar_style = v;
            }
            "--format" => {
                let v = take_val("--format");
                if !["text", "json", "csv", "markdown", "oneline"].contains(&v.as_str()) {
                    fail(&format!("unknown format: {v}"));
                }
                o.format = v.clone();
                if v == "json" {
                    o.json = true;
                    if o.json_mode.is_empty() {
                        o.json_mode = "pretty".into();
                    }
                }
            }
            "--cache-ttl" => {
                let v = take_val("--cache-ttl");
                o.cache_ttl = v
                    .parse::<i64>()
                    .unwrap_or_else(|_| fail(&format!("invalid cache-ttl: {v}")));
                if o.cache_ttl < 0 {
                    fail(&format!("cache-ttl must be at least 0: {v}"));
                }
            }
            "--no-cache" => o.no_cache = true,
            "--no-network" => o.no_network = true,
            "--timing" => o.timing = true,
            "--save-config" => o.save_config = true,
            "--show-config" => o.show_config = true,
            "--reset-config" => o.reset_config = true,
            "--init-config" => o.init_config = true,
            "--gen-config" => {
                o.gen_config = true;
                if let Some(v) = val_inline.clone() {
                    o.config_file = Some(v);
                } else if i + 1 < args.len() && !args[i + 1].starts_with('-') {
                    i += 1;
                    o.config_file = Some(args[i].clone());
                }
            }
            "--set" => o.set_value = Some(take_val("--set")),
            "--config" => o.config_file = Some(take_val("--config")),
            _ => fail(&format!("unknown option: {a}")),
        }
        i += 1;
    }
    o
}

fn normalize_kind(kind: &str) -> Result<String, String> {
    if kind.starts_with("command:") {
        let parts: Vec<&str> = kind.splitn(3, ':').collect();
        if parts.len() != 3 || parts[1].trim().is_empty() || parts[2].trim().is_empty() {
            return Err(format!(
                "invalid command field: {kind} (use command:<name>:<cmd>)"
            ));
        }
        return Ok(kind.to_string());
    }
    if ALL_FIELDS.contains(&kind) || ["break", "separator", "title", "custom"].contains(&kind) {
        Ok(kind.to_string())
    } else {
        Err(format!("unknown field: {kind}"))
    }
}

fn normalize_modules(raw: &[String]) -> Vec<String> {
    raw.iter()
        .map(|item| normalize_kind(item).unwrap_or_else(|e| fail(&e)))
        .collect()
}

fn modules_from_config(obj: &serde_json::Map<String, Value>) -> Option<Vec<ModuleSpec>> {
    let arr = obj.get("modules")?.as_array()?;
    let mut out = vec![];
    for item in arr {
        if let Some(s) = item.as_str() {
            let kind = normalize_kind(s).unwrap_or_else(|e| fail(&e));
            out.push(ModuleSpec::simple(kind));
        } else if let Some(obj) = item.as_object() {
            let kind_raw = obj
                .get("type")
                .or_else(|| obj.get("field"))
                .or_else(|| obj.get("module"))
                .and_then(|v| v.as_str());
            let Some(kind_raw) = kind_raw else {
                fail("module object must have string 'type'");
            };
            let kind = normalize_kind(kind_raw).unwrap_or_else(|e| fail(&e));
            let text = |names: &[&str]| -> Option<String> {
                names
                    .iter()
                    .find_map(|n| obj.get(*n).and_then(|v| v.as_str()))
                    .map(|s| s.to_string())
            };
            let max_width = obj
                .get("maxWidth")
                .or_else(|| obj.get("max_width"))
                .and_then(|v| v.as_u64())
                .map(|n| n as usize)
                .or_else(|| text(&["maxWidth", "max_width"]).and_then(|s| s.parse::<usize>().ok()));
            if max_width == Some(0) {
                fail(&format!("module {kind}: maxWidth must be at least 1"));
            }
            let hide = obj
                .get("hide")
                .or_else(|| obj.get("hidden"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
                || obj.get("enabled").and_then(|v| v.as_bool()) == Some(false);
            out.push(ModuleSpec {
                kind,
                key: text(&["key", "label"]),
                format: text(&["format", "template"]),
                key_color: obj
                    .get("keyColor")
                    .or_else(|| obj.get("key_color"))
                    .and_then(|x| x.as_str())
                    .map(|x| x.to_string()),
                value_color: obj
                    .get("valueColor")
                    .or_else(|| obj.get("value_color"))
                    .and_then(|x| x.as_str())
                    .map(|x| x.to_string()),
                color_by: obj
                    .get("colorBy")
                    .or_else(|| obj.get("color_by"))
                    .or_else(|| obj.get("valueColorBy"))
                    .or_else(|| obj.get("value_color_by"))
                    .map(parse_color_rules)
                    .unwrap_or_default(),
                style: obj.get("style").map(parse_string_list).unwrap_or_default(),
                transform: obj
                    .get("transform")
                    .map(parse_string_list)
                    .unwrap_or_default(),
                join: obj
                    .get("join")
                    .and_then(|x| x.as_str())
                    .map(|x| x.to_string()),
                map: obj.get("map").map(parse_string_map).unwrap_or_default(),
                prefix: obj
                    .get("prefix")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                suffix: obj
                    .get("suffix")
                    .and_then(|x| x.as_str())
                    .unwrap_or("")
                    .to_string(),
                separator: obj
                    .get("separator")
                    .and_then(|x| x.as_str())
                    .map(|x| x.to_string()),
                align: obj
                    .get("align")
                    .and_then(|x| x.as_str())
                    .map(|x| x.to_string()),
                max_width,
                hide,
                when: obj
                    .get("when")
                    .and_then(|x| x.as_str())
                    .map(|x| x.to_string()),
                default: obj
                    .get("default")
                    .and_then(|x| x.as_str())
                    .map(|x| x.to_string()),
            });
        } else {
            fail("modules entries must be strings or objects");
        }
    }
    Some(out)
}

fn config_bool(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match s.to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Some(true),
            "0" | "false" | "no" | "off" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn config_number(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.parse::<i64>().ok(),
        _ => None,
    }
}

fn scalar_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn parse_color_rules(v: &Value) -> Vec<ColorRule> {
    let mut out = vec![];
    let items: Vec<Value> = match v {
        Value::Array(a) => a.clone(),
        Value::Object(_) => vec![v.clone()],
        _ => return out,
    };
    for it in items {
        let Some(o) = it.as_object() else {
            continue;
        };
        let color = o
            .get("color")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        if color.is_empty() {
            continue;
        }
        let (op, num, text): (String, f64, Option<String>) = if let Some(n) =
            o.get("lt").and_then(config_number_f)
        {
            ("lt".into(), n, None)
        } else if let Some(n) = o.get("lte").and_then(config_number_f) {
            ("lte".into(), n, None)
        } else if let Some(n) = o.get("gt").and_then(config_number_f) {
            ("gt".into(), n, None)
        } else if let Some(n) = o.get("gte").and_then(config_number_f) {
            ("gte".into(), n, None)
        } else if let Some(n) = o.get("eq").and_then(config_number_f) {
            ("eq".into(), n, None)
        } else if let Some(t) = o.get("equals").and_then(scalar_text) {
            ("equals".into(), 0.0, Some(t))
        } else if let Some(t) = o.get("eq").and_then(scalar_text) {
            ("equals".into(), 0.0, Some(t))
        } else if let Some(t) = o.get("notEquals").and_then(scalar_text) {
            ("notEquals".into(), 0.0, Some(t))
        } else if let Some(t) = o.get("contains").and_then(scalar_text) {
            ("contains".into(), 0.0, Some(t))
        } else if let Some(t) = o.get("notContains").and_then(scalar_text) {
            ("notContains".into(), 0.0, Some(t))
        } else if let Some(t) = o.get("startsWith").and_then(scalar_text) {
            ("startsWith".into(), 0.0, Some(t))
        } else if let Some(t) = o.get("endsWith").and_then(scalar_text) {
            ("endsWith".into(), 0.0, Some(t))
        } else if o.get("default").and_then(config_bool).unwrap_or(true) && !o.contains_key("op") {
            ("default".into(), 0.0, None)
        } else if let Some(op) = o.get("op").and_then(|x| x.as_str()) {
            let text = o.get("value").and_then(scalar_text);
            let num = o.get("value").and_then(config_number_f).unwrap_or(0.0);
            (op.to_ascii_lowercase(), num, text)
        } else {
            continue;
        };
        let default_field = if matches!(
            op.as_str(),
            "equals" | "notequals" | "contains" | "notcontains" | "startswith" | "endswith"
        ) {
            "value"
        } else {
            "percent"
        };
        let field = o
            .get("field")
            .and_then(|x| x.as_str())
            .unwrap_or(default_field)
            .to_string();
        out.push(ColorRule {
            field,
            op,
            value: num,
            text,
            color,
        });
    }
    out
}
fn config_number_f(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.parse::<f64>().ok(),
        _ => None,
    }
}
fn parse_string_list(v: &Value) -> Vec<String> {
    match v {
        Value::String(s) => s
            .split(',')
            .map(|x| x.trim().to_string())
            .filter(|x| !x.is_empty())
            .collect(),
        Value::Array(a) => a.iter().filter_map(scalar_text).collect(),
        _ => vec![],
    }
}
fn parse_string_map(v: &Value) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    if let Some(o) = v.as_object() {
        for (k, val) in o {
            if let Some(s) = scalar_text(val) {
                out.insert(k.clone(), s);
            }
        }
    }
    out
}
fn color_slot_args(args: &mut Vec<String>, obj: &serde_json::Map<String, Value>) {
    for (slot, v) in obj {
        let slot = slot.trim().to_ascii_lowercase();
        if ![
            "accent",
            "key",
            "value",
            "logo",
            "separator",
            "title",
            "footer",
            "good",
            "warn",
            "bad",
        ]
        .contains(&slot.as_str())
        {
            continue;
        }
        let list = match v {
            Value::Array(_) | Value::String(_) => parse_string_list(v),
            _ => continue,
        };
        if !list.is_empty() {
            args.push(format!("--color-slot={slot}={}", list.join(";")));
        }
    }
}

fn config_to_args(cfg: &Value) -> (Vec<String>, Option<Vec<ModuleSpec>>) {
    let Some(root) = cfg.as_object() else {
        return (vec![], None);
    };
    // `settings` is an optional nested block; top-level keys win.
    let mut obj = serde_json::Map::new();
    if let Some(settings) = root.get("settings").and_then(|v| v.as_object()) {
        for (k, v) in settings {
            obj.insert(k.clone(), v.clone());
        }
    }
    for (k, v) in root {
        if k != "settings" {
            obj.insert(k.clone(), v.clone());
        }
    }

    let mut args: Vec<String> = vec![];
    let mut config_modules = None;
    let push_flag = |args: &mut Vec<String>, name: &str, v: &Value| {
        if let Some(b) = config_bool(v) {
            if b {
                args.push(format!("--{name}"));
            }
        } else if let Some(n) = config_number(v) {
            args.push(format!("--{name}={n}"));
        } else if let Some(s) = v.as_str() {
            args.push(format!("--{name}={s}"));
        }
    };

    for (k, v) in &obj {
        match k.as_str() {
            "$schema" | "modules" | "presets" | "version" | "settings" => {}
            "theme" => {
                if let Some(o) = v.as_object() {
                    if let Some(base) = o
                        .get("base")
                        .or_else(|| o.get("name"))
                        .and_then(|x| x.as_str())
                    {
                        args.push(format!("--theme={base}"));
                    }
                    color_slot_args(&mut args, o);
                } else {
                    push_flag(&mut args, "theme", v);
                }
            }
            "colors" => {
                if let Some(o) = v.as_object() {
                    color_slot_args(&mut args, o);
                }
            }
            "logo" => {
                if let Some(s) = v.as_str() {
                    args.push(format!("--logo={s}"));
                } else if let Some(o) = v.as_object() {
                    if o.get("type").and_then(|x| x.as_str()) == Some("none") {
                        args.push("--logo=none".into());
                    }
                    if let Some(src) = o
                        .get("source")
                        .or_else(|| o.get("path"))
                        .and_then(|x| x.as_str())
                    {
                        args.push(format!("--logo-file={src}"));
                    }
                    if let Some(c1) = o.get("color1").and_then(|x| x.as_str()) {
                        args.push(format!("--logo-color-1={c1}"));
                    }
                    if let Some(c2) = o.get("color2").and_then(|x| x.as_str()) {
                        args.push(format!("--logo-color-2={c2}"));
                    }
                    if let Some(pos) = o.get("position").and_then(|x| x.as_str()) {
                        args.push(format!("--logo-position={pos}"));
                    }
                    if let Some(colors) = o.get("colors") {
                        let list = parse_string_list(colors);
                        if !list.is_empty() {
                            args.push(format!("--logo-colors={}", list.join(",")));
                        }
                    } else if let Some(color) = o.get("color").and_then(|x| x.as_str()) {
                        args.push(format!("--logo-color={color}"));
                    }
                    if let Some(p) = o.get("padding").and_then(config_number) {
                        args.push(format!("--gap={p}"));
                    }
                }
            }
            "layout" => {
                if let Some(o) = v.as_object() {
                    if let Some(g) = o.get("gap").and_then(config_number) {
                        args.push(format!("--gap={g}"));
                    }
                    if let Some(p) = o
                        .get("logoPosition")
                        .or_else(|| o.get("logo_position"))
                        .and_then(|x| x.as_str())
                    {
                        args.push(format!("--logo-position={p}"));
                    }
                    if let Some(a) = o
                        .get("align")
                        .or_else(|| o.get("keyAlign"))
                        .and_then(|x| x.as_str())
                    {
                        args.push(format!("--key-align={a}"));
                    }
                    if let Some(kw) = o.get("keyWidth").or_else(|| o.get("key_width")) {
                        if let Some(n) = config_number(kw) {
                            args.push(format!("--key-width={n}"));
                        } else if let Some(s) = kw.as_str() {
                            args.push(format!("--key-width={s}"));
                        }
                    }
                    if let Some(p) = o.get("padding") {
                        if let Some(n) = config_number(p) {
                            args.push(format!("--padding-left={n}"));
                            args.push(format!("--padding-top={n}"));
                            args.push(format!("--padding-bottom={n}"));
                        } else if let Some(m) = p.as_object() {
                            if let Some(n) = m.get("left").and_then(config_number) {
                                args.push(format!("--padding-left={n}"));
                            }
                            if let Some(n) = m.get("top").and_then(config_number) {
                                args.push(format!("--padding-top={n}"));
                            }
                            if let Some(n) = m.get("bottom").and_then(config_number) {
                                args.push(format!("--padding-bottom={n}"));
                            }
                            if let Some(n) = m.get("right").and_then(config_number) {
                                args.push(format!("--padding-left={n}"));
                            }
                        }
                    }
                    if let Some(t) = o.get("title").and_then(|x| x.as_str()) {
                        args.push(format!("--title={t}"));
                    }
                    if let Some(t) = o.get("footer").and_then(|x| x.as_str()) {
                        args.push(format!("--footer={t}"));
                    }
                    if let Some(s) = o.get("separator").and_then(|x| x.as_str()) {
                        args.push(format!("--separator={s}"));
                    }
                    if o.get("compact").and_then(config_bool) == Some(true) {
                        args.push("--compact".into());
                    }
                }
            }
            "bar" => {
                if let Some(o) = v.as_object() {
                    if let Some(s) = o.get("style").and_then(|x| x.as_str()) {
                        args.push(format!("--bar-style={s}"));
                    }
                    if let Some(n) = o.get("width").and_then(config_number) {
                        args.push(format!("--bar-width={n}"));
                    }
                }
            }
            "image" => {
                if let Some(s) = v.as_str() {
                    args.push(format!("--image={s}"));
                } else if let Some(o) = v.as_object() {
                    if let Some(src) = o
                        .get("source")
                        .or_else(|| o.get("path"))
                        .and_then(|x| x.as_str())
                    {
                        args.push(format!("--image={src}"));
                    }
                    if let Some(m) = o.get("mode").and_then(|x| x.as_str()) {
                        args.push(format!("--image-mode={m}"));
                    }
                    if let Some(n) = o.get("width").and_then(config_number) {
                        args.push(format!("--image-width={n}"));
                    }
                    if let Some(n) = o.get("height").and_then(config_number) {
                        args.push(format!("--image-height={n}"));
                    }
                    if let Some(p) = o.get("position").and_then(|x| x.as_str()) {
                        args.push(format!("--image-position={p}"));
                    }
                    if let Some(bg) = o.get("bg").and_then(|x| x.as_str()) {
                        args.push(format!("--image-bg={bg}"));
                    }
                }
            }
            "only" => {
                if let Some(s) = v.as_str() {
                    args.push(format!("--only={s}"));
                } else if let Some(a) = v.as_array() {
                    let list: Vec<&str> = a.iter().filter_map(|x| x.as_str()).collect();
                    if !list.is_empty() {
                        args.push(format!("--only={}", list.join(",")));
                    }
                }
            }
            "bar-style" | "bar-width" | "image-mode" | "image-position" | "image-bg"
            | "image-width" | "image-height" | "cache-ttl" | "separator" | "format" | "color"
            | "accent" | "preset" | "width" | "gap" | "logo-position" | "key-width"
            | "key-align" | "padding-left" | "padding-top" | "padding-bottom" | "title"
            | "footer" | "logo-color" | "logo-colors" | "logo-color-1" | "logo-color-2" => {
                push_flag(&mut args, k, v);
            }
            "logoPosition" | "logo_position" => push_flag(&mut args, "logo-position", v),
            "keyWidth" | "key_width" => push_flag(&mut args, "key-width", v),
            "keyAlign" | "key_align" => push_flag(&mut args, "key-align", v),
            "paddingLeft" | "padding_left" => push_flag(&mut args, "padding-left", v),
            "paddingTop" | "padding_top" => push_flag(&mut args, "padding-top", v),
            "paddingBottom" | "padding_bottom" => push_flag(&mut args, "padding-bottom", v),
            "padding" => {
                if let Some(n) = config_number(v) {
                    for name in ["padding-left", "padding-top", "padding-bottom"] {
                        args.push(format!("--{name}={n}"));
                    }
                } else if let Some(m) = v.as_object() {
                    for (side, name) in [
                        ("left", "padding-left"),
                        ("right", "padding-left"),
                        ("top", "padding-top"),
                        ("bottom", "padding-bottom"),
                    ] {
                        if let Some(n) = m.get(side).and_then(config_number) {
                            args.push(format!("--{name}={n}"));
                        }
                    }
                }
            }
            "logoColor" | "logo_color" => push_flag(&mut args, "logo-color", v),
            "logoColors" | "logo_colors" => push_flag(&mut args, "logo-colors", v),
            "logoColor1" | "logo_color_1" => push_flag(&mut args, "logo-color-1", v),
            "logoColor2" | "logo_color_2" => push_flag(&mut args, "logo-color-2", v),
            "no-logo" | "no-color" | "no-cache" | "no-network" | "compact" | "ascii"
            | "oneline" | "all" | "timing" => {
                push_flag(&mut args, k, v);
            }
            // Unknown keys are tolerated so that new config fields and
            // documentation-only keys do not break older binaries.
            _ => {}
        }
    }
    if obj.contains_key("modules") {
        config_modules = modules_from_config(&obj);
    }
    (args, config_modules)
}

/// Environment-based overrides, applied after the config file and before CLI
/// arguments. This makes one-shot tweaks convenient without editing files.
fn env_args() -> Vec<String> {
    let mut args = vec![];
    let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let truthy = |v: String| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on");
    let mappings = [
        ("NULLFETCH_THEME", "--theme"),
        ("NULLFETCH_LOGO", "--logo"),
        ("NULLFETCH_COLOR", "--color"),
        ("NULLFETCH_ACCENT", "--accent"),
        ("NULLFETCH_SEPARATOR", "--separator"),
        ("NULLFETCH_FORMAT", "--format"),
        ("NULLFETCH_PRESET", "--preset"),
        ("NULLFETCH_IMAGE", "--image"),
        ("NULLFETCH_IMAGE_MODE", "--image-mode"),
        ("NULLFETCH_IMAGE_POSITION", "--image-position"),
        ("NULLFETCH_BAR_STYLE", "--bar-style"),
        ("NULLFETCH_BAR_WIDTH", "--bar-width"),
        ("NULLFETCH_CACHE_TTL", "--cache-ttl"),
        ("NULLFETCH_GAP", "--gap"),
        ("NULLFETCH_LOGO_POSITION", "--logo-position"),
        ("NULLFETCH_KEY_ALIGN", "--key-align"),
        ("NULLFETCH_KEY_WIDTH", "--key-width"),
        ("NULLFETCH_TITLE", "--title"),
        ("NULLFETCH_FOOTER", "--footer"),
        ("NULLFETCH_LOGO_COLORS", "--logo-colors"),
    ];
    for (env, flag) in mappings {
        if let Some(v) = var(env) {
            args.push(format!("{flag}={v}"));
        }
    }
    for (env, flag) in [
        ("NULLFETCH_NO_COLOR", "--no-color"),
        ("NULLFETCH_NO_LOGO", "--no-logo"),
        ("NULLFETCH_NO_CACHE", "--no-cache"),
        ("NULLFETCH_NO_NETWORK", "--no-network"),
        ("NULLFETCH_COMPACT", "--compact"),
        ("NULLFETCH_ASCII", "--ascii"),
        ("NULLFETCH_ONELINE", "--oneline"),
        ("NULLFETCH_ALL", "--all"),
        ("NULLFETCH_TIMING", "--timing"),
    ] {
        if var(env).is_some_and(truthy) {
            args.push(flag.into());
        }
    }
    args
}

const BUILTIN_PRESETS: &[(&str, &[&str])] = &[
    ("minimal", &["os", "kernel", "cpu", "ram"]),
    ("full", &[]),
    (
        "dev",
        &[
            "os",
            "kernel",
            "shell",
            "terminal",
            "de",
            "wm",
            "cpu",
            "ram",
            "disk",
            "packages",
            "processes",
            "init",
        ],
    ),
    (
        "server",
        &[
            "host",
            "os",
            "kernel",
            "uptime",
            "loadavg",
            "cpu",
            "ram",
            "disk",
            "network",
            "local_ip",
            "processes",
            "init",
        ],
    ),
];

fn builtin_preset(name: &str) -> Option<&'static [&'static str]> {
    BUILTIN_PRESETS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, m)| *m)
}

fn preset_names(name: &str) -> Vec<String> {
    name.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn compose_preset(cfg: &Value, name: &str, stack: &mut Vec<String>, depth: usize) -> Option<Value> {
    if depth > 16 {
        fail(&format!("preset composition depth exceeds 16 at '{name}'"));
    }
    if stack.iter().any(|x| x == name) {
        let mut chain = stack.clone();
        chain.push(name.to_string());
        fail(&format!(
            "preset composition cycle detected: {}",
            chain.join(" -> ")
        ));
    }
    let preset = cfg.get("presets")?.get(name)?.as_object()?;
    stack.push(name.to_string());
    let mut merged = json!({});
    if let Some(ext) = preset.get("extends").or_else(|| preset.get("include")) {
        let ext_names: Vec<String> = match ext {
            Value::String(s) => preset_names(s),
            Value::Array(a) => a
                .iter()
                .filter_map(|x| x.as_str())
                .map(|s| s.to_string())
                .collect(),
            _ => vec![],
        };
        for e in ext_names {
            if cfg.get("presets").and_then(|p| p.get(&e)).is_some() {
                match compose_preset(cfg, &e, stack, depth + 1) {
                    Some(base) => config::deep_merge(&mut merged, base),
                    None => fail(&format!("unknown preset in 'extends' of '{name}': {e}")),
                }
            } else if let Some(modules) = builtin_preset(&e) {
                // A built-in preset used through extends becomes a config
                // overlay, so fields set by the extending preset still win.
                let mut base = if e == "full" {
                    json!({ "all": true })
                } else {
                    json!({ "modules": modules })
                };
                config::deep_merge(&mut merged, base.take());
            } else {
                fail(&format!("unknown preset in 'extends' of '{name}': {e}"));
            }
        }
    }
    let mut own = Value::Object(preset.clone());
    if let Some(o) = own.as_object_mut() {
        o.remove("extends");
        o.remove("include");
    }
    config::deep_merge(&mut merged, own);
    stack.pop();
    Some(merged)
}

fn apply_builtin_preset(o: &mut Opts, name: &str, cli_args: &[String]) {
    let cli_overrides = arg_present(cli_args, &["--only", "-o", "--all"]);
    if name == "full" {
        if !cli_overrides {
            o.all = true;
            o.only = None;
        }
        return;
    }
    if let Some(modules) = builtin_preset(name)
        && !cli_overrides
    {
        o.only = Some(modules.join(","));
        o.all = false;
    }
}

fn cache_name_for(field: &str) -> String {
    if field.starts_with("command:") {
        let cmd = field.splitn(3, ':').nth(2).unwrap_or(field);
        let mut h: u64 = 1469598103934665603;
        for b in cmd.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(1099511628211);
        }
        format!("cmd-{}-{}", field.split(':').nth(1).unwrap_or("cmd"), h)
    } else {
        field.to_string()
    }
}

fn worker_count() -> usize {
    if let Ok(v) = std::env::var("NULLFETCH_WORKERS")
        && let Ok(n) = v.parse::<usize>()
        && n > 0
    {
        return n.min(64);
    }
    // Mostly file reads and short process spawns: one worker per logical CPU
    // (capped) overlaps slow modules without excessive thread setup.
    modules::logical_cpus().clamp(2, 6)
}

/// Modules that are aliases of the same detector only need to be collected once.
fn canonical_field(field: &str) -> &str {
    match field {
        "resolution" => "display",
        _ => field,
    }
}

fn run_jobs(
    jobs: Vec<String>,
    cache_ttl: i64,
    use_cache: bool,
    record_timings: bool,
) -> (
    BTreeMap<String, modules::Value>,
    std::collections::HashMap<String, f64>,
) {
    let mut data = BTreeMap::new();
    let mut timings = std::collections::HashMap::new();
    for f in jobs {
        let t = record_timings.then(Instant::now);
        let ttl = if use_cache && (f.starts_with("command:") || is_slow(&f)) {
            cache_ttl
        } else {
            0
        };
        let cname = cache_name_for(&f);
        let v = if ttl > 0 {
            if let Some(cached) = cache::read(&cname, ttl) {
                modules::value_from_json(&cached)
            } else {
                let got = modules::get(&f);
                if !matches!(got, modules::Value::None) {
                    cache::write(&cname, &modules::value_to_json(&got));
                }
                got
            }
        } else {
            modules::get(&f)
        };
        if let Some(t) = t {
            timings.insert(f.clone(), t.elapsed().as_secs_f64() * 1000.0);
        }
        data.insert(f, v);
    }
    (data, timings)
}

fn collect(
    specs: &[ModuleSpec],
    cache_ttl: i64,
    use_cache: bool,
    record_timings: bool,
) -> (
    BTreeMap<String, modules::Value>,
    std::collections::HashMap<String, f64>,
) {
    let mut aliases: Vec<(String, Vec<String>)> = Vec::new();
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for spec in specs {
        let f = spec.kind.clone();
        if matches!(f.as_str(), "break" | "separator" | "custom" | "title") {
            continue;
        }
        let canon = canonical_field(&f).to_string();
        if let Some(&i) = index.get(&canon) {
            aliases[i].1.push(f);
        } else {
            index.insert(canon.clone(), aliases.len());
            aliases.push((canon, vec![f]));
        }
    }
    let empty = (BTreeMap::new(), std::collections::HashMap::new());
    if aliases.is_empty() {
        return empty;
    }

    // Start expensive modules first so the longest job is not the last one
    // left running while other workers are idle.
    let mut jobs: Vec<String> = aliases.iter().map(|(c, _)| c.clone()).collect();
    jobs.sort_by_key(|f| !is_slow(f));

    // Few jobs do not benefit from a full worker pool; keep two workers for
    // the default set and grow only when there is enough work to overlap.
    let desired = worker_count().min(jobs.len());
    let by_work = jobs.len().div_ceil(4).max(1);
    let workers = desired.min(by_work.max(2));

    let (mut base, base_timings) = if jobs.len() <= 3 || workers <= 1 {
        // For tiny workloads thread creation costs more than it saves.
        run_jobs(jobs, cache_ttl, use_cache, record_timings)
    } else {
        // Static round-robin chunks avoid a shared queue and mutexes entirely:
        // each worker owns its jobs and merges results once at the end.
        let mut parts = vec![Vec::new(); workers];
        for (i, job) in jobs.into_iter().enumerate() {
            parts[i % workers].push(job);
        }
        let mut handles = Vec::with_capacity(workers);
        for part in parts {
            if part.is_empty() {
                continue;
            }
            handles.push(thread::spawn(move || {
                run_jobs(part, cache_ttl, use_cache, record_timings)
            }));
        }
        let mut data = BTreeMap::new();
        let mut timings = std::collections::HashMap::new();
        for h in handles {
            if let Ok((part_data, part_timings)) = h.join() {
                data.extend(part_data);
                timings.extend(part_timings);
            }
        }
        (data, timings)
    };

    let mut data = BTreeMap::new();
    let mut timings = std::collections::HashMap::new();
    for (canon, names) in aliases {
        let t = base_timings.get(&canon).copied().unwrap_or(0.0);
        if names.len() == 1 {
            // Move the value instead of cloning the common single-name case.
            if let Some(v) = base.remove(&canon) {
                data.insert(names[0].clone(), v);
                if record_timings {
                    timings.insert(names[0].clone(), t);
                }
            }
            continue;
        }
        let Some(v) = base.get(&canon) else {
            continue;
        };
        for name in names {
            data.insert(name.clone(), v.clone());
            if record_timings {
                timings.insert(name, t);
            }
        }
    }
    (data, timings)
}

pub(crate) fn apply_transform(text: &str, ops: &[String]) -> String {
    let mut out = text.to_string();
    for s in ops {
        let low = s.to_ascii_lowercase();
        match low.as_str() {
            "upper" | "uppercase" => out = out.to_uppercase(),
            "lower" | "lowercase" => out = out.to_lowercase(),
            "trim" => out = out.trim().to_string(),
            _ if low.starts_with("replace:") => {
                // replace:from:to
                if let Some((from, to)) = s[8..].split_once(':') {
                    out = out.replace(from, to);
                }
            }
            _ if low.starts_with("prefix:") => out = format!("{}{}", &s[7..], out),
            _ if low.starts_with("suffix:") => out = format!("{}{}", out, &s[7..]),
            _ if low.starts_with("truncate:") => {
                if let Ok(n) = s[9..].parse::<usize>() {
                    out = out.chars().take(n).collect();
                }
            }
            _ => {}
        }
    }
    out
}

pub(crate) fn apply_map(text: &str, map: &BTreeMap<String, String>) -> String {
    if map.is_empty() {
        return text.to_string();
    }
    let mut keys: Vec<&String> = map.keys().filter(|k| !k.is_empty()).collect();
    if keys.is_empty() {
        return text.to_string();
    }
    keys.sort_by_key(|k| std::cmp::Reverse(k.len()));
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        if let Some(k) = keys.iter().find(|k| rest.starts_with(k.as_str())) {
            out.push_str(&map[*k]);
            i += k.len();
        } else {
            let c = rest.chars().next().unwrap_or_default();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

pub(crate) fn join_value(v: &modules::Value, sep: &str) -> String {
    match v {
        modules::Value::Info { fields, text, .. } => {
            if fields.is_empty() {
                text.lines()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(sep)
            } else {
                fields
                    .values()
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(sep)
            }
        }
        modules::Value::Text(s) => s
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(sep),
        _ => modules::value_text(v),
    }
}

pub(crate) fn eval_when(
    expr: &str,
    kind: &str,
    v: &modules::Value,
    data: &BTreeMap<String, modules::Value>,
) -> bool {
    let expr = expr.trim();
    if expr.is_empty() {
        return true;
    }
    if let Some(inner) = expr.strip_prefix("not ") {
        return !eval_when(inner, kind, v, data);
    }
    // or/and simple
    if let Some((a, b)) = expr.split_once("||") {
        return eval_when(a, kind, v, data) || eval_when(b, kind, v, data);
    }
    if let Some((a, b)) = expr.split_once("&&") {
        return eval_when(a, kind, v, data) && eval_when(b, kind, v, data);
    }
    // comparisons: {field} op value  OR field op value
    for op in ["!=", ">=", "<=", "==", "=", ">", "<"] {
        if let Some((l, r)) = expr.split_once(op) {
            let l = l.trim();
            let r = r.trim().trim_matches('"').trim_matches('\'');
            let lval = resolve_when_value(l, kind, v, data).unwrap_or_default();
            if ["==", "=", "!="].contains(&op) {
                let eq = lval.eq_ignore_ascii_case(r) || lval == r;
                return if op == "!=" { !eq } else { eq };
            }
            let ln = lval.parse::<f64>().ok();
            let rn = r.parse::<f64>().ok();
            if let (Some(ln), Some(rn)) = (ln, rn) {
                return match op {
                    ">" => ln > rn,
                    "<" => ln < rn,
                    ">=" => ln >= rn,
                    "<=" => ln <= rn,
                    _ => false,
                };
            }
            return false;
        }
    }
    // truthy: exists / non-empty
    let val = resolve_when_value(expr, kind, v, data).unwrap_or_default();
    let t = val.trim().to_ascii_lowercase();
    !(t.is_empty() || t == "?" || t == "none" || t == "false" || t == "0")
}
fn resolve_when_value(
    token: &str,
    _kind: &str,
    v: &modules::Value,
    data: &BTreeMap<String, modules::Value>,
) -> Option<String> {
    let token = token.trim();
    if token == "value" || token == "text" || token == "self" {
        return Some(modules::value_text(v));
    }
    // {field} or {type.field} or plain field
    let name = token
        .strip_prefix('{')
        .and_then(|x| x.strip_suffix('}'))
        .unwrap_or(token);
    if let Some((t, f)) = name.split_once('.') {
        let vv = data.get(t)?;
        return modules::value_field(vv, f).or_else(|| Some(modules::value_text(vv)));
    }
    modules::value_field(v, name).or_else(|| data.get(name).map(modules::value_text))
}

pub(crate) fn format_template_with_data(
    template: &str,
    kind: &str,
    v: &modules::Value,
    data: Option<&BTreeMap<String, modules::Value>>,
    map: Option<&BTreeMap<String, String>>,
) -> String {
    let no_map = BTreeMap::new();
    let map = map.unwrap_or(&no_map);
    let mut out = template.to_string();
    let text = apply_map(&modules::value_text(v), map);
    out = out.replace("{type}", kind);
    out = out.replace("{key}", &label(kind));
    out = out.replace("{value}", &text);
    out = out.replace("{text}", &text);
    if let modules::Value::Size {
        used,
        total,
        percent,
    } = v
    {
        out = out.replace("{used}", &used.to_string());
        out = out.replace("{total}", &total.to_string());
        out = out.replace("{percent}", &percent.to_string());
    }
    if let modules::Value::Info { fields, .. } = v {
        for (k, val) in fields {
            out = out.replace(&format!("{{{k}}}"), &apply_map(val, map));
        }
    }
    // generic {field} lookup, including {other.field} across modules
    let mut res = String::new();
    let chars: Vec<char> = out.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '{'
            && let Some(end) = chars[i + 1..].iter().position(|c| *c == '}')
        {
            let key: String = chars[i + 1..i + 1 + end].iter().collect();
            if let Some(val) = modules::value_field(v, &key) {
                res.push_str(&apply_map(&val, map));
                i += end + 2;
                continue;
            }
            if let Some(data) = data {
                if let Some((t, f)) = key.split_once('.')
                    && let Some(vv) = data.get(t)
                    && let Some(val) =
                        modules::value_field(vv, f).or_else(|| Some(modules::value_text(vv)))
                {
                    res.push_str(&apply_map(&val, map));
                    i += end + 2;
                    continue;
                } else if let Some(vv) = data.get(&key) {
                    res.push_str(&apply_map(&modules::value_text(vv), map));
                    i += end + 2;
                    continue;
                }
            }
        }
        res.push(chars[i]);
        i += 1;
    }
    res
}

fn get_logo(opts: &Opts) -> (Vec<String>, bool) {
    if !opts.logo || opts.logo_name == "none" {
        return (vec![], false);
    }
    if let Some(path) = &opts.logo_file {
        let p = config::expand_path(path);
        match std::fs::read_to_string(&p) {
            Ok(s) => {
                if s.len() > 100_000 {
                    fail("logo file is too large (maximum: 100 KiB)");
                }
                let lines: Vec<String> = s.lines().map(|l| l.to_string()).collect();
                if lines.is_empty() {
                    fail(&format!("logo file is empty: {}", p.display()));
                }
                if lines.len() > 100 {
                    fail("logo file has too many lines (maximum: 100)");
                }
                if lines.iter().any(|l| l.chars().count() > 2000) {
                    fail("logo file has an overlong line (maximum: 2000 characters)");
                }
                return (lines, false);
            }
            Err(_) => fail(&format!("cannot read logo file: {}", p.display())),
        }
    }
    let name = if opts.logo_name == "auto" {
        modules::detect_distro_id()
    } else {
        opts.logo_name.clone()
    };
    let map = logos::logos();
    if opts.logo_name != "auto"
        && !map.iter().any(|(k, _)| *k == name)
        && !logos::aliases().contains_key(name.as_str())
    {
        let mut names: Vec<&str> = map.iter().map(|(k, _)| *k).collect();
        names.sort();
        fail(&format!(
            "unknown logo: {} (available: {})",
            opts.logo_name,
            names.join(", ")
        ));
    }
    for (k, v) in map {
        if *k == name {
            return (v.lines().map(|l| l.to_string()).collect(), false);
        }
    }
    let aliases = logos::aliases();
    if let Some(real) = aliases.get(name.as_str()) {
        for (k, v) in map {
            if k == real {
                return (v.lines().map(|l| l.to_string()).collect(), false);
            }
        }
    }
    let fallback = match std::env::consts::OS {
        "macos" => "macos",
        "windows" => "windows",
        _ => "linux",
    };
    for (k, v) in map {
        if *k == fallback {
            return (v.lines().map(|l| l.to_string()).collect(), false);
        }
    }
    for (k, v) in map {
        if *k == "linux" {
            return (v.lines().map(|l| l.to_string()).collect(), false);
        }
    }
    (vec![], false)
}

fn parse_bg(s: Option<&str>) -> [u8; 3] {
    let Some(v) = s else {
        return [0, 0, 0];
    };
    render::parse_hex_color(v)
        .or_else(|| render::named_color(v))
        .map(|(r, g, b)| [r, g, b])
        .unwrap_or([0, 0, 0])
}

pub(crate) fn truncate_visible(s: &str, max: usize, ascii: bool) -> String {
    let v = render::visible_len(s);
    if v <= max {
        return s.to_string();
    }
    let ell = if ascii { "..." } else { "…" };
    let ell_len = if ascii { 3 } else { 1 };
    if max <= ell_len {
        return ell.chars().take(max).collect();
    }
    let target = max - ell_len;
    let mut out = String::new();
    let mut n = 0usize;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            out.push(c);
            if chars.peek() == Some(&'[') {
                out.push(chars.next().unwrap());
                while let Some(&x) = chars.peek() {
                    out.push(chars.next().unwrap());
                    if x.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        if n >= target {
            break;
        }
        out.push(c);
        n += 1;
    }
    out.push_str(ell);
    out
}

fn push_output_line(out: &mut String, line: &str, width: usize, ascii: bool) {
    if width == usize::MAX {
        out.push_str(line);
    } else {
        out.push_str(&truncate_visible(line, width, ascii));
    }
    out.push('\n');
}

fn colorize_slot(text: String, slot: Option<(u8, u8, u8)>, enabled: bool) -> String {
    if enabled && let Some((r, g, b)) = slot {
        return format!("{}{}{}", render::ansi_rgb(r, g, b), text, "\x1b[0m");
    }
    text
}

fn render_text(specs: &[ModuleSpec], data: &BTreeMap<String, modules::Value>, opts: &Opts) {
    let accent = render::resolve_accent(
        opts.accent.as_deref(),
        &opts.theme,
        &opts.logo_name,
        &opts.colors,
    );
    let (mut logo, _precolored) = get_logo(opts);
    let mut info = vec![];
    if let Some(t) = &opts.title {
        let v = modules::Value::Text(String::new());
        let line = format_template_with_data(t, "title", &v, Some(data), None);
        let line = colorize_slot(
            line,
            render::slot_color(&opts.colors, "title", 0),
            opts.color,
        );
        info.push(line);
    }
    info.extend(render::render_info_lines_spec(specs, data, opts, accent));
    if let Some(t) = &opts.footer {
        let v = modules::Value::Text(String::new());
        let line = format_template_with_data(t, "footer", &v, Some(data), None);
        let line = colorize_slot(
            line,
            render::slot_color(&opts.colors, "footer", 0),
            opts.color,
        );
        info.push(line);
    }
    let mut out = String::new();
    for _ in 0..opts.padding_top {
        out.push('\n');
    }
    let padl = " ".repeat(opts.padding_left);
    let mut is_image = false;

    if let Some(path) = &opts.image {
        let (c, l) = image::image_dims(opts.image_width, opts.image_height);
        match image::render(
            &opts.image_mode,
            path,
            c,
            l,
            parse_bg(opts.image_bg.as_deref()),
        ) {
            Ok(img) => {
                let width = opts.width.unwrap_or(usize::MAX);
                if opts.image_position == "top" {
                    for l in &img.lines {
                        let line = format!("{padl}{l}");
                        push_output_line(&mut out, &line, width, opts.ascii);
                    }
                    for l in &info {
                        let line = format!("{padl}{l}");
                        push_output_line(&mut out, &line, width, opts.ascii);
                    }
                    for _ in 0..opts.padding_bottom {
                        out.push('\n');
                    }
                    print!("{out}");
                    return;
                }
                if opts.image_position == "bottom" {
                    for l in &info {
                        let line = format!("{padl}{l}");
                        push_output_line(&mut out, &line, width, opts.ascii);
                    }
                    for l in &img.lines {
                        let line = format!("{padl}{l}");
                        push_output_line(&mut out, &line, width, opts.ascii);
                    }
                    for _ in 0..opts.padding_bottom {
                        out.push('\n');
                    }
                    print!("{out}");
                    return;
                }
                logo = img.lines;
                is_image = true;
            }
            Err(e) => {
                eprintln!("nullfetch: {e}");
                std::process::exit(2);
            }
        }
    }

    let logo_hidden = logo.is_empty() || opts.logo_position == "none";
    if logo_hidden {
        let width = opts.width.unwrap_or(usize::MAX);
        for l in &info {
            let line = format!("{padl}{l}");
            push_output_line(&mut out, &line, width, opts.ascii);
        }
        for _ in 0..opts.padding_bottom {
            out.push('\n');
        }
        print!("{out}");
        return;
    }
    // Colorize logo lines with the configured palette. Rendered images keep
    // their own colors.
    if opts.color && !is_image {
        let mut colors: Vec<(u8, u8, u8)> = vec![];
        if !opts.logo_colors.is_empty() {
            for c in &opts.logo_colors {
                if let Some(rgb) = render::parse_color(c) {
                    colors.push(rgb);
                }
            }
        } else if let Some(slot) = opts.colors.get("logo") {
            for c in slot {
                if let Some(rgb) = render::parse_color(c) {
                    colors.push(rgb);
                }
            }
        } else {
            if let Some(c) = &opts.logo_color1
                && let Some(rgb) = render::parse_color(c)
            {
                colors.push(rgb);
            }
            if let Some(c) = &opts.logo_color2
                && let Some(rgb) = render::parse_color(c)
            {
                colors.push(rgb);
            }
        }
        if colors.is_empty()
            && let Some(a) = accent
        {
            colors.push(a);
        }
        if !colors.is_empty() {
            logo = logo
                .into_iter()
                .enumerate()
                .map(|(i, l)| {
                    let (r, g, b) = colors[i % colors.len()];
                    format!("{}{}\x1b[0m", render::ansi_rgb(r, g, b), l)
                })
                .collect();
        }
    }
    let width = opts.width.unwrap_or_else(|| term_width().0);
    let logo_w = logo
        .iter()
        .map(|l| render::visible_len(l))
        .max()
        .unwrap_or(0);
    let gap = opts.gap;
    let stacked =
        matches!(opts.logo_position.as_str(), "top" | "bottom") || width < logo_w + gap + 20;
    if stacked {
        let (first, second) = if opts.logo_position == "bottom" {
            (&info, &logo)
        } else {
            (&logo, &info)
        };
        for l in first {
            let line = format!("{padl}{l}");
            push_output_line(&mut out, &line, width, opts.ascii);
        }
        if !opts.compact {
            out.push('\n');
        }
        for l in second {
            let line = format!("{padl}{l}");
            push_output_line(&mut out, &line, width, opts.ascii);
        }
        for _ in 0..opts.padding_bottom {
            out.push('\n');
        }
        print!("{out}");
        return;
    }
    let right = opts.logo_position == "right";
    let info_w = width.saturating_sub(logo_w + gap + opts.padding_left);
    let max_lines = logo.len().max(info.len());
    for i in 0..max_lines {
        let l = logo.get(i).map(|s| s.as_str()).unwrap_or("");
        let r = info.get(i).map(|s| s.as_str()).unwrap_or("");
        let lpad = render::pad_visible(l, logo_w);
        if right {
            if r.is_empty() && l.is_empty() {
                out.push('\n');
                continue;
            }
            if l.is_empty() {
                let line = format!("{padl}{}", truncate_visible(r, info_w, opts.ascii));
                push_output_line(&mut out, &line, width, opts.ascii);
            } else if r.is_empty() {
                let line = format!("{padl}{l}");
                push_output_line(&mut out, &line, width, opts.ascii);
            } else {
                let mut line = String::new();
                line.push_str(&padl);
                line.push_str(&truncate_visible(r, info_w, opts.ascii));
                line.push_str(&" ".repeat(gap));
                line.push_str(l);
                line.push('\n');
                out.push_str(&line);
            }
        } else if r.is_empty() {
            let line = format!("{padl}{}", lpad.trim_end());
            push_output_line(&mut out, &line, width, opts.ascii);
        } else {
            let rt = truncate_visible(r, info_w, opts.ascii);
            let mut line = String::new();
            line.push_str(&padl);
            line.push_str(&lpad);
            line.push_str(&" ".repeat(gap));
            line.push_str(&rt);
            line.push('\n');
            out.push_str(&line);
        }
    }
    for _ in 0..opts.padding_bottom {
        out.push('\n');
    }
    print!("{out}");
}

#[cfg(unix)]
fn term_size_fd(fd: i32) -> Option<(usize, usize)> {
    // SAFETY: TIOCGWINSZ only writes to the provided winsize structure.
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut ws) };
    if rc == 0 && ws.ws_col > 0 && ws.ws_row > 0 {
        Some((ws.ws_col as usize, ws.ws_row as usize))
    } else {
        None
    }
}

fn term_width() -> (usize, usize) {
    // Avoid spawning `stty` on every run: ask the terminal directly.
    #[cfg(unix)]
    for fd in [libc::STDOUT_FILENO, libc::STDERR_FILENO, libc::STDIN_FILENO] {
        if let Some(size) = term_size_fd(fd) {
            return size;
        }
    }
    let cols = std::env::var("COLUMNS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0);
    let rows = std::env::var("LINES")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0);
    if let Some(c) = cols {
        return (c, rows.unwrap_or(24));
    }
    #[cfg(windows)]
    if let Ok(out) = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "$h=$Host.UI.RawUI.WindowSize; \"$($h.Width) $($h.Height)\"",
        ])
        .output()
    {
        let s = String::from_utf8_lossy(&out.stdout);
        let mut it = s.split_whitespace();
        let cols = it.next().and_then(|x| x.parse().ok()).unwrap_or(80usize);
        let rows = it.next().and_then(|x| x.parse().ok()).unwrap_or(24usize);
        if cols > 0 && rows > 0 {
            return (cols, rows);
        }
    }
    (80, 24)
}

fn compact_json_value(v: &modules::Value) -> Value {
    match v {
        modules::Value::Size { .. } => modules::value_to_json(v),
        modules::Value::Text(_) | modules::Value::None => modules::value_to_json(v),
        modules::Value::Info { fields, .. } => {
            if let (Some(u), Some(t), Some(p)) = (
                fields.get("used"),
                fields.get("total"),
                fields.get("percent"),
            ) && let (Ok(used), Ok(total), Ok(percent)) =
                (u.parse::<f64>(), t.parse::<f64>(), p.parse::<i64>())
            {
                return json!({"used":used,"total":total,"percent":percent});
            }
            json!(modules::value_text(v))
        }
    }
}

fn json_default_shape(specs: &[ModuleSpec]) -> bool {
    specs.len() == FIELDS.len()
        && specs.iter().zip(FIELDS.iter()).all(|(a, b)| a.kind == *b)
        && specs.iter().all(|s| {
            s.format.is_none()
                && s.key.is_none()
                && !s.hide
                && s.join.is_none()
                && s.map.is_empty()
                && s.color_by.is_empty()
                && s.transform.is_empty()
                && s.style.is_empty()
                && s.when.is_none()
                && s.default.is_none()
        })
}

fn print_json(specs: &[ModuleSpec], data: &BTreeMap<String, modules::Value>, mode: &str) {
    let mut m = Map::new();
    let detailed = mode == "detailed";
    let default_only = json_default_shape(specs);
    let kinds: Vec<String> = if default_only {
        FIELDS.iter().map(|s| s.to_string()).collect()
    } else {
        specs.iter().map(|s| s.kind.clone()).collect()
    };
    for k in kinds {
        let v = data
            .get(&k)
            .cloned()
            .unwrap_or(modules::Value::Text("?".into()));
        let j = if detailed || !default_only {
            modules::value_to_json(&v)
        } else {
            compact_json_value(&v)
        };
        m.insert(k, j);
    }
    if detailed {
        m.insert("schemaVersion".into(), json!(1));
    }
    let value = Value::Object(m);
    if mode == "compact" {
        println!("{}", serde_json::to_string(&value).unwrap());
    } else {
        println!("{}", serde_json::to_string_pretty(&value).unwrap());
    }
}

fn module_text(
    sp: &ModuleSpec,
    v: &modules::Value,
    data: &BTreeMap<String, modules::Value>,
) -> Option<String> {
    let mut val = v.clone();
    let raw = modules::value_text(&val);
    if (raw.trim().is_empty() || raw.trim() == "?")
        && let Some(def) = &sp.default
    {
        val = modules::Value::Text(def.clone());
    }
    if let Some(w) = &sp.when
        && !eval_when(w, &sp.kind, &val, data)
    {
        return None;
    }
    let raw = if let Some(t) = &sp.format {
        format_template_with_data(t, &sp.kind, &val, Some(data), None)
    } else if let Some(sep) = &sp.join {
        join_value(&val, sep)
    } else {
        modules::value_text(&val)
    };
    let mut txt = apply_map(&raw, &sp.map);
    for op in sp.transform.iter().chain(sp.style.iter()) {
        txt = apply_transform(&txt, std::slice::from_ref(op));
    }
    Some(txt)
}

fn print_csv(specs: &[ModuleSpec], data: &BTreeMap<String, modules::Value>) {
    println!("field,value");
    for sp in specs {
        let v = data
            .get(&sp.kind)
            .cloned()
            .unwrap_or(modules::Value::Text("?".into()));
        let Some(txt) = module_text(sp, &v, data) else {
            continue;
        };
        println!(
            "\"{}\",\"{}\"",
            sp.display_key().replace('"', "\"\""),
            txt.replace('"', "\"\"")
        );
    }
}

fn print_md(specs: &[ModuleSpec], data: &BTreeMap<String, modules::Value>) {
    println!("| Field | Value |");
    println!("|---|---|");
    for sp in specs {
        let v = data
            .get(&sp.kind)
            .cloned()
            .unwrap_or(modules::Value::Text("?".into()));
        let Some(txt) = module_text(sp, &v, data) else {
            continue;
        };
        println!(
            "| {} | {} |",
            sp.display_key().replace('|', "\\|"),
            txt.replace('|', "\\|")
        );
    }
}

fn print_oneline(specs: &[ModuleSpec], data: &BTreeMap<String, modules::Value>, ascii: bool) {
    let sep = if ascii { " | " } else { " · " };
    let mut parts = vec![];
    for sp in specs {
        let v = data
            .get(&sp.kind)
            .cloned()
            .unwrap_or(modules::Value::Text("?".into()));
        let Some(txt) = module_text(sp, &v, data) else {
            continue;
        };
        parts.push(format!("{}: {}", sp.display_key(), txt));
    }
    println!("{}", parts.join(sep));
}

fn print_doctor(opts: &Opts) {
    println!("version: {VERSION}");
    println!(
        "platform: {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    println!("term: {}", std::env::var("TERM").unwrap_or_default());
    println!(
        "colorterm: {}",
        std::env::var("COLORTERM").unwrap_or_default()
    );
    println!("no_color: {}", std::env::var_os("NO_COLOR").is_some());
    println!("color: {}", opts.color);
    println!(
        "config: {}",
        config::config_path(opts.config_file.as_deref()).display()
    );
    println!("cache: {}", config::cache_dir().display());
    println!("rust_core: yes");
    println!("image_modes: {}", IMAGE_MODES.join(","));
    for cmd in ["chafa", "viu", "jp2a", "img2txt", "timg"] {
        let ok = std::process::Command::new("sh")
            .args(["-c", &format!("command -v {cmd} >/dev/null 2>&1")])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        println!("{cmd}: {}", if ok { "yes" } else { "no" });
    }
}

fn arg_present(args: &[String], names: &[&str]) -> bool {
    args.iter().any(|a| {
        let key = a.split('=').next().unwrap_or(a);
        names.contains(&key)
    })
}

fn env_present(names: &[&str]) -> Option<String> {
    names
        .iter()
        .find_map(|n| std::env::var(n).ok().filter(|v| !v.is_empty()))
}

fn source_label(
    args: &[String],
    cli_names: &[&str],
    env_names: &[&str],
    cfg: &Value,
    cfg_keys: &[&str],
) -> &'static str {
    if arg_present(args, cli_names) {
        "cli"
    } else if env_present(env_names).is_some() {
        "env"
    } else if cfg_keys
        .iter()
        .any(|k| cfg.get(*k).is_some() || cfg.get("settings").and_then(|s| s.get(*k)).is_some())
    {
        "config"
    } else {
        "default"
    }
}

fn module_to_config(s: &ModuleSpec) -> Value {
    let simple = s.key.is_none()
        && s.format.is_none()
        && s.key_color.is_none()
        && s.value_color.is_none()
        && s.color_by.is_empty()
        && s.style.is_empty()
        && s.transform.is_empty()
        && s.join.is_none()
        && s.map.is_empty()
        && s.prefix.is_empty()
        && s.suffix.is_empty()
        && s.separator.is_none()
        && s.align.is_none()
        && s.max_width.is_none()
        && !s.hide
        && s.when.is_none()
        && s.default.is_none();
    if simple {
        return json!(s.kind);
    }
    let mut o = serde_json::Map::new();
    o.insert("type".into(), json!(s.kind));
    if let Some(v) = &s.key {
        o.insert("key".into(), json!(v));
    }
    if let Some(v) = &s.format {
        o.insert("format".into(), json!(v));
    }
    if let Some(v) = &s.key_color {
        o.insert("keyColor".into(), json!(v));
    }
    if let Some(v) = &s.value_color {
        o.insert("valueColor".into(), json!(v));
    }
    if !s.color_by.is_empty() {
        let rules: Vec<Value> = s
            .color_by
            .iter()
            .map(|r| {
                let mut ro = serde_json::Map::new();
                if r.field != "percent" {
                    ro.insert("field".into(), json!(r.field));
                }
                if r.op == "default" {
                    ro.insert("default".into(), json!(true));
                } else if matches!(r.op.as_str(), "lt" | "lte" | "gt" | "gte" | "eq") {
                    ro.insert(r.op.clone(), json!(r.value));
                } else {
                    ro.insert(r.op.clone(), json!(r.text.clone().unwrap_or_default()));
                }
                ro.insert("color".into(), json!(r.color));
                Value::Object(ro)
            })
            .collect();
        o.insert("colorBy".into(), Value::Array(rules));
    }
    if !s.style.is_empty() {
        o.insert("style".into(), json!(s.style));
    }
    if !s.transform.is_empty() {
        o.insert("transform".into(), json!(s.transform));
    }
    if let Some(v) = &s.join {
        o.insert("join".into(), json!(v));
    }
    if !s.map.is_empty() {
        o.insert("map".into(), json!(s.map));
    }
    if !s.prefix.is_empty() {
        o.insert("prefix".into(), json!(s.prefix));
    }
    if !s.suffix.is_empty() {
        o.insert("suffix".into(), json!(s.suffix));
    }
    if let Some(v) = &s.separator {
        o.insert("separator".into(), json!(v));
    }
    if let Some(v) = &s.align {
        o.insert("align".into(), json!(v));
    }
    if let Some(v) = s.max_width {
        o.insert("maxWidth".into(), json!(v));
    }
    if s.hide {
        o.insert("hide".into(), json!(true));
    }
    if let Some(v) = &s.when {
        o.insert("when".into(), json!(v));
    }
    if let Some(v) = &s.default {
        o.insert("default".into(), json!(v));
    }
    Value::Object(o)
}

fn template_deps(specs: &[ModuleSpec], opts: &Opts) -> Vec<String> {
    fn scan(t: &str, out: &mut Vec<String>) {
        let chars: Vec<char> = t.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '{'
                && let Some(end) = chars[i + 1..].iter().position(|c| *c == '}')
            {
                let key: String = chars[i + 1..i + 1 + end].iter().collect();
                let base = key.split('.').next().unwrap_or("");
                if ALL_FIELDS.contains(&base) {
                    out.push(base.to_string());
                }
                i += end + 2;
                continue;
            }
            i += 1;
        }
    }
    let mut out = vec![];
    for s in specs {
        if let Some(t) = &s.format {
            scan(t, &mut out);
        }
    }
    if let Some(t) = &opts.title {
        scan(t, &mut out);
    }
    if let Some(t) = &opts.footer {
        scan(t, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

fn build_effective_config(opts: &Opts, specs: &[ModuleSpec]) -> Value {
    let mut cfg = serde_json::Map::new();
    cfg.insert(
        "$schema".into(),
        json!("https://raw.githubusercontent.com/pybindi/nullfetch/main/schema.json"),
    );
    let mut logo = serde_json::Map::new();
    if let Some(f) = &opts.logo_file {
        logo.insert("source".into(), json!(f));
    } else {
        logo.insert("type".into(), json!(opts.logo_name));
    }
    logo.insert("position".into(), json!(opts.logo_position));
    if let Some(c) = &opts.logo_color1 {
        logo.insert("color1".into(), json!(c));
    }
    if let Some(c) = &opts.logo_color2 {
        logo.insert("color2".into(), json!(c));
    }
    if !opts.logo_colors.is_empty() {
        logo.insert("colors".into(), json!(opts.logo_colors));
    }
    cfg.insert("logo".into(), Value::Object(logo));
    cfg.insert("theme".into(), json!(opts.theme));
    cfg.insert(
        "color".into(),
        json!(if opts.color { "always" } else { "never" }),
    );
    if let Some(a) = &opts.accent {
        cfg.insert("accent".into(), json!(a));
    }
    if !opts.colors.is_empty() {
        cfg.insert("colors".into(), json!(opts.colors));
    }
    cfg.insert("separator".into(), json!(opts.separator));
    cfg.insert("compact".into(), json!(opts.compact));
    cfg.insert("ascii".into(), json!(opts.ascii));
    cfg.insert(
        "bar".into(),
        json!({ "style": opts.bar_style, "width": opts.bar_width }),
    );
    cfg.insert("format".into(), json!(opts.format));
    cfg.insert("cache-ttl".into(), json!(opts.cache_ttl));
    if opts.no_cache {
        cfg.insert("no-cache".into(), json!(true));
    }
    if opts.no_network {
        cfg.insert("no-network".into(), json!(true));
    }
    let mut layout = serde_json::Map::new();
    layout.insert("gap".into(), json!(opts.gap));
    layout.insert("logoPosition".into(), json!(opts.logo_position));
    layout.insert(
        "keyWidth".into(),
        match opts.key_width {
            Some(n) => json!(n),
            None => json!("auto"),
        },
    );
    layout.insert("keyAlign".into(), json!(opts.key_align));
    if opts.padding_left != 0 || opts.padding_top != 0 || opts.padding_bottom != 0 {
        layout.insert(
            "padding".into(),
            json!({
                "left": opts.padding_left,
                "top": opts.padding_top,
                "bottom": opts.padding_bottom,
            }),
        );
    }
    if let Some(t) = &opts.title {
        layout.insert("title".into(), json!(t));
    }
    if let Some(t) = &opts.footer {
        layout.insert("footer".into(), json!(t));
    }
    cfg.insert("layout".into(), Value::Object(layout));
    if let Some(img) = &opts.image {
        let mut o = serde_json::Map::new();
        o.insert("source".into(), json!(img));
        o.insert("mode".into(), json!(opts.image_mode));
        o.insert("position".into(), json!(opts.image_position));
        if let Some(w) = opts.image_width {
            o.insert("width".into(), json!(w));
        }
        if let Some(h) = opts.image_height {
            o.insert("height".into(), json!(h));
        }
        if let Some(bg) = &opts.image_bg {
            o.insert("bg".into(), json!(bg));
        }
        cfg.insert("image".into(), Value::Object(o));
    }
    let mods: Vec<Value> = specs.iter().map(module_to_config).collect();
    cfg.insert("modules".into(), Value::Array(mods));
    Value::Object(cfg)
}

fn print_explain(
    specs: &[ModuleSpec],
    opts: &Opts,
    cfg_path: &std::path::Path,
    cfg_exists: bool,
    cfg: &Value,
    cli_args: &[String],
) {
    let src =
        |cli: &[&str], env: &[&str], keys: &[&str]| source_label(cli_args, cli, env, cfg, keys);
    println!("version: {VERSION}");
    if cfg_exists {
        println!("config: {} (loaded)", cfg_path.display());
    } else {
        println!("config: {} (not found)", cfg_path.display());
    }
    if let Some(inc) = cfg.get("include").or_else(|| cfg.get("extends")) {
        println!(
            "include: {}",
            serde_json::to_string(inc).unwrap_or_default()
        );
    }
    if let Some(p) = &opts.preset {
        let kind = if cfg.get("presets").and_then(|v| v.get(p)).is_some() {
            "config"
        } else {
            "built-in"
        };
        println!("preset: {p} ({kind})");
    }
    println!("output: {}", opts.format);
    println!(
        "color: {} [{}]",
        if opts.color { "on" } else { "off" },
        src(
            &["--color", "--no-color"],
            &["NULLFETCH_COLOR", "NULLFETCH_NO_COLOR", "NO_COLOR"],
            &["color"]
        )
    );
    println!(
        "theme: {} [{}]",
        opts.theme,
        src(&["--theme"], &["NULLFETCH_THEME"], &["theme"])
    );
    if let Some(a) = &opts.accent {
        println!(
            "accent: {a} [{}]",
            src(&["--accent"], &["NULLFETCH_ACCENT"], &["accent"])
        );
    }
    println!(
        "logo: {}{} [{}]",
        opts.logo_name,
        if opts.logo { "" } else { " (hidden)" },
        src(
            &["--logo", "--no-logo", "--logo-file"],
            &["NULLFETCH_LOGO", "NULLFETCH_NO_LOGO"],
            &["logo"]
        )
    );
    println!(
        "separator: {:?} [{}]",
        opts.separator,
        src(&["--separator"], &["NULLFETCH_SEPARATOR"], &["separator"])
    );
    println!(
        "bar: {} x {} [{}]",
        opts.bar_style,
        opts.bar_width,
        src(
            &["--bar-style", "--bar-width"],
            &["NULLFETCH_BAR_STYLE", "NULLFETCH_BAR_WIDTH"],
            &["bar", "bar-style", "bar-width"]
        )
    );
    println!(
        "layout: logo={} gap={} key-align={} key-width={} padding={}/{}/{} [{}]",
        opts.logo_position,
        opts.gap,
        opts.key_align,
        opts.key_width
            .map(|n| n.to_string())
            .unwrap_or_else(|| "auto".into()),
        opts.padding_left,
        opts.padding_top,
        opts.padding_bottom,
        src(
            &[
                "--gap",
                "--logo-position",
                "--key-width",
                "--key-align",
                "--padding-left"
            ],
            &[
                "NULLFETCH_GAP",
                "NULLFETCH_LOGO_POSITION",
                "NULLFETCH_KEY_ALIGN"
            ],
            &["layout", "gap", "logo-position", "key-align", "key-width"]
        )
    );
    if !opts.colors.is_empty() {
        let mut slots: Vec<String> = opts
            .colors
            .iter()
            .map(|(k, v)| format!("{k}={}", v.join(";")))
            .collect();
        slots.sort();
        println!(
            "colors: {} [{}]",
            slots.join(" "),
            src(&["--color-slot"], &[], &["colors", "theme"])
        );
    }
    if !opts.logo_colors.is_empty() || opts.logo_color1.is_some() || opts.logo_color2.is_some() {
        let mut palette = opts.logo_colors.clone();
        if palette.is_empty() {
            if let Some(c) = &opts.logo_color1 {
                palette.push(c.clone());
            }
            if let Some(c) = &opts.logo_color2 {
                palette.push(c.clone());
            }
        }
        println!(
            "logo colors: {} [{}]",
            palette.join(", "),
            src(
                &[
                    "--logo-color",
                    "--logo-colors",
                    "--logo-color-1",
                    "--logo-color-2"
                ],
                &[],
                &["logo", "colors"]
            )
        );
    }
    if let Some(t) = &opts.title {
        println!("title: {t:?}");
    }
    if let Some(t) = &opts.footer {
        println!("footer: {t:?}");
    }
    println!(
        "cache: {} (ttl {}s) [{}]",
        if opts.no_cache { "off" } else { "on" },
        opts.cache_ttl,
        src(
            &["--no-cache", "--cache-ttl"],
            &["NULLFETCH_NO_CACHE", "NULLFETCH_CACHE_TTL"],
            &["no-cache", "cache-ttl"]
        )
    );
    println!(
        "network: {} [{}]",
        if opts.no_network { "off" } else { "on" },
        src(
            &["--no-network"],
            &["NULLFETCH_NO_NETWORK"],
            &["no-network"]
        )
    );
    println!("modules ({}):", specs.len());
    for s in specs {
        let mut extra = vec![];
        if let Some(k) = &s.key {
            extra.push(format!("key={k}"));
        }
        if let Some(f) = &s.format {
            extra.push(format!("format={f}"));
        }
        if s.align.as_deref() == Some("left") {
            extra.push("align=left".into());
        }
        if let Some(w) = s.max_width {
            extra.push(format!("maxWidth={w}"));
        }
        if !s.prefix.is_empty() {
            extra.push(format!("prefix={:?}", s.prefix));
        }
        if !s.suffix.is_empty() {
            extra.push(format!("suffix={:?}", s.suffix));
        }
        if let Some(c) = &s.value_color {
            extra.push(format!("valueColor={c}"));
        }
        if let Some(c) = &s.key_color {
            extra.push(format!("keyColor={c}"));
        }
        if !s.color_by.is_empty() {
            extra.push(format!("colorBy={}", s.color_by.len()));
        }
        if !s.style.is_empty() {
            extra.push(format!("style={}", s.style.join(",")));
        }
        if !s.transform.is_empty() {
            extra.push(format!("transform={}", s.transform.join(",")));
        }
        if let Some(j) = &s.join {
            extra.push(format!("join={j:?}"));
        }
        if !s.map.is_empty() {
            extra.push(format!("map={}", s.map.len()));
        }
        if let Some(w) = &s.when {
            extra.push(format!("when={w:?}"));
        }
        if let Some(d) = &s.default {
            extra.push(format!("default={d:?}"));
        }
        if extra.is_empty() {
            println!("  {}", s.kind);
        } else {
            println!("  {}  {}", s.kind, extra.join(" "));
        }
    }
}

fn parse_scalar(text: &str) -> Value {
    match text {
        "true" | "yes" | "on" => return json!(true),
        "false" | "no" | "off" => return json!(false),
        "null" => return Value::Null,
        _ => {}
    }
    if let Ok(n) = text.parse::<i64>() {
        return json!(n);
    }
    if let Ok(n) = text.parse::<f64>() {
        return json!(n);
    }
    if (text.starts_with('{') || text.starts_with('['))
        && let Ok(v) = serde_json::from_str::<Value>(text)
    {
        return v;
    }
    json!(text)
}

fn set_path(root: &mut Value, path: &str, value: Value) -> Result<(), String> {
    let mut parts = path.split('.').peekable();
    let mut cur = root;
    while let Some(part) = parts.next() {
        if part.is_empty() {
            return Err(format!("invalid config path: {path}"));
        }
        let is_last = parts.peek().is_none();
        let obj = cur
            .as_object_mut()
            .ok_or_else(|| format!("config path is not an object: {path}"))?;
        if is_last {
            obj.insert(part.to_string(), value);
            return Ok(());
        }
        cur = obj.entry(part.to_string()).or_insert_with(|| json!({}));
    }
    Ok(())
}

fn set_config(opts: &Opts, text: &str) -> Result<(), String> {
    let Some((k, v)) = text.split_once('=') else {
        return Err(format!("--set needs KEY=VALUE: {text}"));
    };
    let path = config::resolved_path(&config::config_path(opts.config_file.as_deref()));
    let mut data = config::load_config(&path)?;
    if k.contains('.') {
        set_path(&mut data, k, parse_scalar(v))?;

        config::write_config(&path, &data)?;
        println!("set {k} = {v}");
        return Ok(());
    }
    let obj = data.as_object_mut().ok_or("invalid config")?;
    match k {
        "modules" => {
            let mods = normalize_modules(
                &v.split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>(),
            );
            obj.insert(k.to_string(), json!(mods));
        }
        "cache-ttl" | "bar-width" | "image-width" | "image-height" => {
            let n = v.parse::<i64>().map_err(|_| format!("invalid {k}: {v}"))?;
            obj.insert(k.to_string(), json!(n));
        }
        "ascii" | "compact" | "oneline" | "all" | "no-cache" | "no-network" | "timing" => {
            let b = matches!(v, "true" | "yes" | "1");
            obj.insert(k.to_string(), json!(b));
        }
        _ => {
            obj.insert(k.to_string(), json!(v));
        }
    }
    config::write_config(&path, &data)?;
    println!("set {k} = {v}");
    Ok(())
}

fn print_help() {
    println!(
        "nullfetch {VERSION} - PC info\n\nUsage:\n  nullfetch [options]\n\nOptions:\n  -h, --help          show this help\n      --version       show version\n      --no-logo       hide logo\n      --logo NAME     logo name or auto/none\n      --logo-file F   custom ASCII logo file\n      --logo-color C  comma-separated logo palette\n      --logo-position P left/right/top/bottom/none\n      --gap N         spaces between logo and info\n      --key-width N   fixed label width (or auto)\n      --key-align S   left/right label alignment\n      --padding-left N / --padding-top N / --padding-bottom N\n      --title T       templated line above modules\n      --footer T      templated line below modules\n      --color-slot SLOT=C1;C2  set color slot (repeatable)\n      --image FILE    show image\n      --image-mode M  {}\n      --image-width N image width\n      --image-height N image height\n      --image-position P side/top/bottom\n      --image-bg C    image background\n      --accent COLOR  accent color\n      --color MODE    auto/always/never\n      --no-color      disable color\n      --theme NAME    theme\n      --compact       compact layout\n      --all           all modules\n      --preset NAME   minimal/full/dev/server or config preset(s)\n      --doctor        diagnostics\n      --explain       show effective settings and their source\n      --export-config [FILE]  write effective config as JSON\n  -o, --only FIELDS   comma separated fields\n      --format F      text,json,csv,markdown,oneline\n      --json[=MODE]   JSON output: pretty, compact, detailed\n      --json-compact  compact single-line JSON\n      --json-detailed rich JSON with schemaVersion\n      --oneline       one line\n      --separator S   separator\n      --bar-width N   bar width\n      --bar-style S   blocks/ascii/arrows/dots/lines\n      --cache-ttl N   cache ttl seconds\n      --no-cache      ignore cache\n      --no-network    skip public_ip/local_ip/network\n      --timing        timing to stderr\n      --list-fields   list fields\n      --list-presets  list presets\n      --list-logos    list logos\n      --list-image-modes list image modes\n      --save-config   save defaults\n      --show-config   show config\n      --reset-config  reset config\n      --init-config   write example config\n      --gen-config [F] write config (alias)\n      --set K=V       set config\n      --config FILE   config file\n\nConfig:\n  JSON/JSONC. modules can be strings or objects:\n  {{\"type\":\"cpu\",\"key\":\"CPU\",\"format\":\"{{value}}\",\"keyColor\":\"#ff0\"}}\n  Module options: key, format, prefix, suffix, separator, keyColor,\n  valueColor, colorBy, style, transform, join, map, when, default,\n  align (left/right), maxWidth, hide.\n  Layout: layout.gap, logoPosition, keyWidth, keyAlign, padding,\n  title, footer. Colors: theme object + colors slots. Logo: colors.\n  Presets compose with extends/include and comma-separated --preset.\n  Also: include/extends, presets, settings, env overrides.\n  Env: NULLFETCH_CONFIG, NULLFETCH_THEME, NULLFETCH_LOGO, NULLFETCH_FORMAT,\n       NULLFETCH_NO_COLOR, NULLFETCH_NO_NETWORK, NULLFETCH_PRESET, ...\n\nFields:\n  {} (default)\n  {} (extra)\n  command:<name>:<cmd> (custom)\n\nExamples:\n  nullfetch --preset dev\n  nullfetch --only cpu,ram,command:git:git\\ branch\\ --show-current\n  nullfetch --all --format markdown\n  nullfetch --gen-config ~/.config/nullfetch/config.jsonc",
        IMAGE_MODES.join(", "),
        FIELDS.join(" "),
        EXTRA_FIELDS.join(" ")
    );
}

fn main() -> ExitCode {
    // Act like a normal Unix filter when the reader goes away, e.g.
    // `nullfetch | head`: terminate quietly instead of panicking on EPIPE.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let pre = parse_args(&args);
    if pre.reset_config {
        let p = config::config_path(pre.config_file.as_deref());
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(p.with_extension("jsonc"));
        println!("reset {}", p.display());
        return ExitCode::SUCCESS;
    }
    if pre.show_config {
        let p = config::config_path(pre.config_file.as_deref());
        let shown = config::resolved_path(&p);
        match config::load_config(&p) {
            Ok(v) => {
                println!("config: {}", shown.display());
                println!(
                    "{}",
                    serde_json::to_string_pretty(&v).unwrap_or_else(|_| "{}".into())
                );
            }
            Err(e) => fail(&e),
        };
        return ExitCode::SUCCESS;
    }
    if pre.init_config || pre.gen_config {
        let p = config::config_path(pre.config_file.as_deref());
        if config::resolved_path(&p).exists() {
            fail(&format!(
                "config already exists: {}; use --set or --reset-config",
                p.display()
            ));
        }
        if let Err(e) = config::write_example(&p) {
            fail(&e)
        }
        println!("config written: {}", p.display());
        println!("edit it and run 'nullfetch --explain' to see the effective settings");
        return ExitCode::SUCCESS;
    }
    if let Some(sv) = pre.set_value.clone() {
        if let Err(e) = set_config(&pre, &sv) {
            fail(&e)
        }
        return ExitCode::SUCCESS;
    }

    let cfg_path = config::config_path(pre.config_file.as_deref());
    let cfg_exists =
        cfg_path.exists() || config::legacy_config_path(pre.config_file.as_deref()).is_some();
    let cfg = if cfg_exists {
        match config::load_config(&cfg_path) {
            Ok(cfg) => cfg,
            Err(e) => fail(&e),
        }
    } else {
        json!({})
    };

    // A preset is a config overlay. Merge it before arguments are parsed so
    // that CLI flags still win over preset values.
    let preset_name = pre
        .preset
        .clone()
        .or_else(|| {
            std::env::var("NULLFETCH_PRESET")
                .ok()
                .filter(|v| !v.is_empty())
        })
        .or_else(|| {
            cfg.get("preset")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        });
    let mut effective_cfg = cfg.clone();
    let mut builtin_presets: Vec<String> = vec![];
    if let Some(names) = preset_name.as_deref() {
        for name in preset_names(names) {
            if cfg.get("presets").and_then(|p| p.get(&name)).is_some() {
                let mut stack = vec![];
                if let Some(overlay) = compose_preset(&cfg, &name, &mut stack, 0) {
                    config::deep_merge(&mut effective_cfg, overlay);
                }
            } else if builtin_preset(&name).is_some() {
                builtin_presets.push(name);
            } else {
                let mut available: Vec<String> =
                    BUILTIN_PRESETS.iter().map(|(n, _)| n.to_string()).collect();
                if let Some(custom) = cfg.get("presets").and_then(|v| v.as_object()) {
                    available.extend(custom.keys().cloned());
                }
                available.sort();
                available.dedup();
                fail(&format!(
                    "unknown preset: {name} (available: {})",
                    available.join(", ")
                ));
            }
        }
    }

    let (cfg_args, config_modules) = config_to_args(&effective_cfg);
    let mut merged = cfg_args;
    merged.extend(env_args());
    merged.extend(args.clone());
    let mut opts = parse_args(&merged);
    if preset_name.is_some() {
        opts.preset = preset_name.clone();
    }
    for name in &builtin_presets {
        apply_builtin_preset(&mut opts, name, &args);
    }
    if opts.logo_name == "none" {
        opts.logo = false;
    }
    if opts.color_mode == "never" {
        opts.color = false;
    }
    if opts.color_mode == "always" {
        opts.color = true;
    }

    if opts.help {
        print_help();
        return ExitCode::SUCCESS;
    }
    if opts.version {
        println!("nullfetch {VERSION}");
        return ExitCode::SUCCESS;
    }
    if opts.list_fields {
        for f in ALL_FIELDS {
            println!("{f}");
        }
        return ExitCode::SUCCESS;
    }
    if opts.list_logos {
        let mut names: Vec<&str> = logos::logos().iter().map(|(k, _)| *k).collect();
        names.sort();
        for n in names {
            println!("{n}");
        }
        return ExitCode::SUCCESS;
    }
    if opts.list_presets {
        println!(
            "minimal: os,kernel,cpu,ram\nfull: *\ndev: os,kernel,shell,terminal,de,wm,cpu,ram,disk,packages,processes,init\nserver: host,os,kernel,uptime,loadavg,cpu,ram,disk,network,local_ip,processes,init"
        );
        if let Some(presets) = effective_cfg.get("presets").and_then(|v| v.as_object()) {
            let mut names: Vec<&String> = presets.keys().collect();
            names.sort();
            for name in names {
                let Some(preset) = presets.get(name.as_str()) else {
                    continue;
                };
                let modules = preset
                    .get("modules")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| {
                                x.as_str().map(|s| s.to_string()).or_else(|| {
                                    x.get("type")
                                        .and_then(|t| t.as_str())
                                        .map(|s| s.to_string())
                                })
                            })
                            .collect::<Vec<_>>()
                            .join(",")
                    })
                    .unwrap_or_else(|| "(custom settings)".into());
                println!("{name} (config): {modules}");
            }
        }
        return ExitCode::SUCCESS;
    }
    if opts.list_image_modes {
        for m in IMAGE_MODES {
            println!("{m}");
        }
        return ExitCode::SUCCESS;
    }
    if opts.doctor {
        print_doctor(&opts);
        return ExitCode::SUCCESS;
    }

    let mut specs: Vec<ModuleSpec> = if opts.all {
        ALL_FIELDS
            .iter()
            .map(|s| ModuleSpec::simple((*s).to_string()))
            .collect()
    } else if let Some(only) = &opts.only {
        normalize_modules(
            &only
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>(),
        )
        .into_iter()
        .map(ModuleSpec::simple)
        .collect()
    } else if opts.oneline || opts.format == "oneline" {
        vec!["user", "host", "os", "kernel", "ram", "disk"]
            .into_iter()
            .map(|s| ModuleSpec::simple(s.to_string()))
            .collect()
    } else if let Some(cfg_specs) = config_modules.as_ref() {
        cfg_specs.clone()
    } else {
        FIELDS
            .iter()
            .map(|s| ModuleSpec::simple((*s).to_string()))
            .collect()
    };
    if opts.no_network {
        specs.retain(|s| s.kind != "public_ip" && s.kind != "local_ip" && s.kind != "network");
    }
    specs.retain(|s| !s.hide);
    let specs = specs;
    // Templates may reference modules that are not displayed themselves.
    // Collect only those dependencies, without adding them to the output.
    let mut collect_specs = specs.clone();
    for dep in template_deps(&specs, &opts) {
        let canon = canonical_field(&dep);
        if !collect_specs
            .iter()
            .any(|s| canonical_field(&s.kind) == canon)
        {
            collect_specs.push(ModuleSpec::simple(dep));
        }
    }

    if opts.explain {
        print_explain(&specs, &opts, &cfg_path, cfg_exists, &effective_cfg, &args);
        return ExitCode::SUCCESS;
    }
    if let Some(target) = &opts.export_config {
        let exported = build_effective_config(&opts, &specs);
        let body = serde_json::to_string_pretty(&exported).unwrap_or_else(|_| "{}".into()) + "\n";
        match target {
            Some(path) => {
                let p = config::expand_path(path);
                if let Some(parent) = p.parent()
                    && let Err(e) = std::fs::create_dir_all(parent)
                {
                    fail(&format!("cannot create {}: {e}", parent.display()));
                }
                if let Err(e) = std::fs::write(&p, body) {
                    fail(&format!("cannot write {}: {e}", p.display()));
                }
                println!("exported config: {}", p.display());
            }
            None => print!("{body}"),
        }
        return ExitCode::SUCCESS;
    }

    let started = Instant::now();
    // Field-level data is only observable through full JSON or templates and
    // module features that inspect fields; plain/default output can skip the
    // expensive optional probes.
    let needs_fields = if opts.json {
        let mode = if opts.json_mode.is_empty() {
            "pretty"
        } else {
            &opts.json_mode
        };
        mode == "detailed" || !json_default_shape(&specs)
    } else {
        specs.iter().any(|s| {
            s.format.is_some()
                || s.join.is_some()
                || !s.map.is_empty()
                || !s.color_by.is_empty()
                || !s.transform.is_empty()
                || s.when.is_some()
        }) || opts.title.as_deref().is_some_and(|t| t.contains('{'))
            || opts.footer.as_deref().is_some_and(|t| t.contains('{'))
    };
    modules::set_fields_needed(needs_fields);
    let (data, timings) = collect(&collect_specs, opts.cache_ttl, !opts.no_cache, opts.timing);
    if opts.timing {
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        let mut tv: Vec<_> = timings.iter().collect();
        tv.sort_by(|a, b| b.1.partial_cmp(a.1).unwrap());
        let slow: Vec<String> = tv
            .iter()
            .take(3)
            .map(|(k, v)| format!("{}={:.0}ms", label(k), v))
            .collect();
        let suffix = if slow.is_empty() {
            String::new()
        } else {
            format!(" slowest: {}", slow.join(", "))
        };
        eprintln!(
            "nullfetch: {} fields in {:.1} ms{}",
            specs.len(),
            elapsed,
            suffix
        );
    }

    if opts.save_config {
        let p = config::config_path(opts.config_file.as_deref());
        let mut save = json!({
            "logo": if opts.logo { opts.logo_name.clone() } else { "none".into() },
            "theme": opts.theme,
            "color": opts.color_mode,
            "separator": opts.separator,
            "bar-style": opts.bar_style,
            "bar-width": opts.bar_width,
            "format": opts.format,
            "cache-ttl": opts.cache_ttl,
        });
        let obj = save.as_object_mut().unwrap();
        if let Some(a) = &opts.accent {
            obj.insert("accent".into(), json!(a));
        }
        if let Some(f) = &opts.logo_file {
            obj.insert("logo-file".into(), json!(f));
        }
        if let Some(im) = &opts.image {
            obj.insert("image".into(), json!(im));
        }
        if opts.image_mode != "auto" {
            obj.insert("image-mode".into(), json!(opts.image_mode));
        }
        if opts.image_position != "side" {
            obj.insert("image-position".into(), json!(opts.image_position));
        }
        if let Some(bg) = &opts.image_bg {
            obj.insert("image-bg".into(), json!(bg));
        }
        if let Some(w) = opts.image_width {
            obj.insert("image-width".into(), json!(w));
        }
        if let Some(h) = opts.image_height {
            obj.insert("image-height".into(), json!(h));
        }
        if opts.ascii {
            obj.insert("ascii".into(), json!(true));
        }
        if opts.compact {
            obj.insert("compact".into(), json!(true));
        }
        if !opts.logo_colors.is_empty() {
            obj.insert("logo-colors".into(), json!(opts.logo_colors));
        }
        if opts.logo_position != "left" {
            obj.insert("logo-position".into(), json!(opts.logo_position));
        }
        if opts.gap != 2 {
            obj.insert("gap".into(), json!(opts.gap));
        }
        if let Some(w) = opts.key_width {
            obj.insert("key-width".into(), json!(w));
        }
        if opts.key_align != "right" {
            obj.insert("key-align".into(), json!(opts.key_align));
        }
        if opts.padding_left != 0 {
            obj.insert("padding-left".into(), json!(opts.padding_left));
        }
        if opts.padding_top != 0 {
            obj.insert("padding-top".into(), json!(opts.padding_top));
        }
        if opts.padding_bottom != 0 {
            obj.insert("padding-bottom".into(), json!(opts.padding_bottom));
        }
        if let Some(t) = &opts.title {
            obj.insert("title".into(), json!(t));
        }
        if let Some(t) = &opts.footer {
            obj.insert("footer".into(), json!(t));
        }
        if !opts.colors.is_empty() {
            obj.insert("colors".into(), json!(opts.colors));
        }
        let mod_entries: Vec<Value> = specs.iter().map(module_to_config).collect();
        let mods_complex = mod_entries.iter().any(|v| !v.is_string());
        let mod_names: Vec<String> = specs.iter().map(|s| s.kind.clone()).collect();
        if opts.all {
            obj.insert("all".into(), json!(true));
            obj.insert(
                "modules".into(),
                if mods_complex {
                    Value::Array(mod_entries)
                } else {
                    json!(mod_names)
                },
            );
        } else if opts.only.is_some() || config_modules.is_some() {
            obj.insert(
                "modules".into(),
                if mods_complex && !specs.is_empty() {
                    Value::Array(mod_entries)
                } else {
                    json!(mod_names)
                },
            );
        }
        if let Some(preset) = &opts.preset {
            obj.insert("preset".into(), json!(preset));
        }
        if let Err(e) = config::write_config(&p, &save) {
            fail(&e);
        }
        println!("saved defaults: {}", p.display());
        return ExitCode::SUCCESS;
    }

    if opts.json || opts.format == "json" {
        let mode = if opts.json_mode.is_empty() {
            "pretty"
        } else {
            &opts.json_mode
        };
        print_json(&specs, &data, mode);
    } else if opts.format == "csv" {
        print_csv(&specs, &data);
    } else if opts.format == "markdown" {
        print_md(&specs, &data);
    } else if opts.oneline || opts.format == "oneline" {
        print_oneline(&specs, &data, opts.ascii);
    } else {
        render_text(&specs, &data, &opts);
    }

    ExitCode::SUCCESS
}
