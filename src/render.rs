use crate::modules::Value;

pub fn color_enabled() -> bool {
    if std::env::var_os("NO_COLOR").is_some() {
        return false;
    }
    !matches!(
        std::env::var("TERM").ok().as_deref(),
        None | Some("") | Some("dumb")
    )
}

pub fn ansi_rgb(r: u8, g: u8, b: u8) -> String {
    format!("\x1b[38;2;{r};{g};{b}m")
}
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const ITALIC: &str = "\x1b[3m";
const UNDERLINE: &str = "\x1b[4m";
const RESET: &str = "\x1b[0m";

pub fn style_codes(styles: &[String]) -> String {
    let mut out = String::new();
    for s in styles {
        match s.to_ascii_lowercase().as_str() {
            "bold" => out.push_str(BOLD),
            "dim" => out.push_str(DIM),
            "italic" => out.push_str(ITALIC),
            "underline" => out.push_str(UNDERLINE),
            _ => {}
        }
    }
    out
}

pub fn parse_color(s: &str) -> Option<(u8, u8, u8)> {
    parse_hex_color(s).or_else(|| named_color(s))
}

pub fn theme_accent(theme: &str) -> Option<(u8, u8, u8)> {
    match theme {
        "default" => None,
        "mono" => Some((200, 200, 200)),
        "light" => Some((23, 78, 166)),
        "neon" => Some((255, 80, 220)),
        "dark" => Some((120, 170, 255)),
        "nord" => Some((136, 192, 208)),
        "gruvbox" => Some((250, 189, 47)),
        "dracula" => Some((189, 147, 249)),
        "tokyo" => Some((122, 162, 247)),
        "solarized" => Some((38, 139, 210)),
        "matrix" => Some((0, 255, 65)),
        _ => None,
    }
}

pub fn parse_hex_color(s: &str) -> Option<(u8, u8, u8)> {
    let s = s.trim();
    let hex = s.strip_prefix('#')?;
    if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        return Some((r, g, b));
    }
    if hex.len() == 3 {
        let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
        let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
        let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
        return Some((r, g, b));
    }
    None
}

pub fn named_color(s: &str) -> Option<(u8, u8, u8)> {
    match s.to_lowercase().as_str() {
        "blue" => Some((80, 140, 255)),
        "cyan" => Some((0, 220, 220)),
        "green" => Some((80, 200, 120)),
        "yellow" => Some((240, 200, 80)),
        "orange" => Some((255, 140, 0)),
        "red" => Some((255, 80, 80)),
        "magenta" | "pink" => Some((255, 100, 200)),
        "white" => Some((230, 230, 230)),
        "arch" => Some((23, 147, 209)),
        "ubuntu" => Some((233, 84, 32)),
        "debian" => Some((215, 10, 83)),
        "fedora" => Some((60, 110, 180)),
        "nixos" => Some((126, 186, 228)),
        "mint" => Some((135, 207, 62)),
        "gentoo" => Some((170, 170, 255)),
        "void" => Some((71, 128, 97)),
        "tux" => Some((255, 200, 0)),
        "good" => Some((80, 200, 120)),
        "warn" => Some((240, 200, 80)),
        "bad" => Some((255, 80, 80)),
        "gray" | "grey" => Some((160, 160, 160)),
        "purple" => Some((180, 120, 255)),
        "black" => Some((0, 0, 0)),
        _ => None,
    }
}

pub fn resolve_accent(
    accent: Option<&str>,
    theme: &str,
    logo: &str,
    colors: &std::collections::BTreeMap<String, Vec<String>>,
) -> Option<(u8, u8, u8)> {
    if let Some(a) = accent {
        return parse_color(a);
    }
    if let Some(c) = slot_color(colors, "accent", 0) {
        return Some(c);
    }
    if let Some(t) = theme_accent(theme) {
        return Some(t);
    }
    let dc = crate::logos::distro_colors();
    if let Some(c) = dc.get(logo) {
        return named_color(c);
    }
    None
}

pub fn slot_color(
    colors: &std::collections::BTreeMap<String, Vec<String>>,
    slot: &str,
    index: usize,
) -> Option<(u8, u8, u8)> {
    let list = colors.get(slot)?;
    if list.is_empty() {
        return None;
    }
    parse_color(&list[index % list.len()])
}

fn rule_color(
    color: &str,
    colors: &std::collections::BTreeMap<String, Vec<String>>,
) -> Option<(u8, u8, u8)> {
    parse_color(color).or_else(|| slot_color(colors, &color.to_ascii_lowercase(), 0))
}

pub fn bar(used: f64, total: f64, width: usize, style: &str, ascii: bool) -> String {
    let pct = if total > 0.0 {
        (used / total).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let filled = ((pct * width as f64).round() as usize).min(width);
    let empty = width - filled;
    let (f, e) = match (style, ascii) {
        ("ascii", _) | (_, true) => ("#", "-"),
        ("arrows", _) => (">", "."),
        ("dots", _) => ("●", "○"),
        ("lines", _) => ("━", "─"),
        _ => ("█", "░"),
    };
    format!("{}{}", f.repeat(filled), e.repeat(empty))
}

pub fn format_value(v: &Value, opts_bar_width: usize, bar_style: &str, ascii: bool) -> String {
    match v {
        Value::Size {
            used,
            total,
            percent,
        } => {
            let b = bar(*used, *total, opts_bar_width, bar_style, ascii);
            format!("{used}/{total} GiB   {b}  {percent}%")
        }
        Value::Text(s) => s.clone(),
        Value::Info { text, .. } => text.clone(),
        Value::None => "?".into(),
    }
}

fn rule_number(r: &crate::ColorRule, v: &Value) -> Option<f64> {
    match (r.field.as_str(), v) {
        ("percent", Value::Size { percent, .. }) => Some(*percent as f64),
        ("used", Value::Size { used, .. }) => Some(*used),
        ("total", Value::Size { total, .. }) => Some(*total),
        _ => crate::modules::value_field(v, &r.field).and_then(|x| x.parse::<f64>().ok()),
    }
}

fn color_rule_pick(
    rules: &[crate::ColorRule],
    v: &Value,
    colors: &std::collections::BTreeMap<String, Vec<String>>,
) -> Option<(u8, u8, u8)> {
    let mut chosen: Option<(u8, u8, u8)> = None;
    for r in rules {
        let is_num_op = matches!(r.op.as_str(), "lt" | "lte" | "gt" | "gte" | "eq");
        let ok = if is_num_op {
            let val = rule_number(r, v);
            match r.op.as_str() {
                "lt" => val.is_some_and(|n| n < r.value),
                "lte" => val.is_some_and(|n| n <= r.value),
                "gt" => val.is_some_and(|n| n > r.value),
                "gte" => val.is_some_and(|n| n >= r.value),
                "eq" => val.is_some_and(|n| {
                    let tol = 1e-6 * n.abs().max(r.value.abs()).max(1.0);
                    (n - r.value).abs() <= tol
                }),
                _ => false,
            }
        } else if r.op == "default" {
            true
        } else {
            let val = if r.field == "value" || r.field == "text" {
                Some(crate::modules::value_text(v))
            } else {
                crate::modules::value_field(v, &r.field)
            };
            let val = val.unwrap_or_default();
            let needle = r.text.as_deref().unwrap_or("");
            let val_l = val.to_ascii_lowercase();
            let needle_l = needle.to_ascii_lowercase();
            match r.op.as_str() {
                "equals" => val == needle || val_l == needle_l,
                "notequals" => !(val == needle || val_l == needle_l),
                "contains" => val_l.contains(&needle_l),
                "notcontains" => !val_l.contains(&needle_l),
                "startswith" => val_l.starts_with(&needle_l),
                "endswith" => val_l.ends_with(&needle_l),
                _ => false,
            }
        };
        if ok {
            chosen = rule_color(&r.color, colors);
            if r.op != "default" {
                return chosen;
            }
        }
    }
    chosen
}

pub fn render_info_lines_spec(
    specs: &[crate::ModuleSpec],
    data: &std::collections::BTreeMap<String, Value>,
    opts: &crate::Opts,
    accent: Option<(u8, u8, u8)>,
) -> Vec<String> {
    let labels: Vec<String> = specs
        .iter()
        .map(|s| {
            if s.is_builtin() {
                s.display_key()
            } else {
                String::new()
            }
        })
        .collect();
    let max_label = labels.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let key_w = opts.key_width.unwrap_or(max_label);
    let colors = &opts.colors;
    let mut out = vec![];
    let empty = Value::Text(String::new());
    let missing = Value::Text("?".into());
    let ac = accent.map(|(r, g, b)| ansi_rgb(r, g, b));
    let key_slot = slot_color(colors, "key", 0);
    let value_slot = slot_color(colors, "value", 0);
    let sep_slot = slot_color(colors, "separator", 0);
    let title_slot = slot_color(colors, "title", 0);
    for (i, s) in specs.iter().enumerate() {
        if s.kind == "break" {
            out.push(String::new());
            continue;
        }
        if s.kind == "separator" {
            let line = if opts.ascii {
                "-".repeat(key_w.max(8))
            } else {
                "─".repeat(key_w.max(8))
            };
            let line = if opts.color
                && let Some((r, g, b)) = sep_slot
            {
                format!("{}{}{}", ansi_rgb(r, g, b), line, RESET)
            } else {
                line
            };
            out.push(line);
            continue;
        }
        let v0 = data
            .get(&s.kind)
            .unwrap_or(if s.kind == "title" || s.kind == "custom" {
                &empty
            } else {
                &missing
            });
        let mut v = v0.clone();
        let txt_raw = crate::modules::value_text(&v);
        let is_missing = txt_raw.trim().is_empty() || txt_raw.trim() == "?";
        if is_missing && let Some(def) = &s.default {
            v = Value::Text(def.clone());
        }
        if let Some(when) = &s.when
            && !crate::eval_when(when, &s.kind, &v, data)
        {
            continue;
        }
        let mut transforms: Vec<&String> = Vec::new();
        transforms.extend(s.transform.iter());
        transforms.extend(s.style.iter());
        if s.kind == "title" || s.kind == "custom" {
            let raw = if let Some(t) = &s.format {
                crate::format_template_with_data(t, &s.kind, &v, Some(data), None)
            } else if let Some(sep) = &s.join {
                crate::join_value(&v, sep)
            } else {
                crate::modules::value_text(&v)
            };
            let txt = crate::apply_map(&raw, &s.map);
            let txt = transforms.iter().fold(txt, |acc, op| {
                crate::apply_transform(&acc, std::slice::from_ref(*op))
            });
            if txt.is_empty() && s.hide {
                continue;
            }
            let mut line = txt;
            if opts.color {
                let vc = s
                    .value_color
                    .as_deref()
                    .and_then(parse_color)
                    .or_else(|| color_rule_pick(&s.color_by, &v, colors))
                    .or(title_slot)
                    .or(value_slot)
                    .or(accent)
                    .map(|(r, g, b)| ansi_rgb(r, g, b));
                let sc = style_codes(&s.style);
                if let Some(vc) = vc {
                    line = format!("{vc}{sc}{line}{RESET}");
                } else if !sc.is_empty() {
                    line = format!("{sc}{line}{RESET}");
                }
            }
            line = format!("{}{}{}", s.prefix, line, s.suffix);
            if let Some(w) = s.max_width {
                line = crate::truncate_visible(&line, w, opts.ascii);
            }
            out.push(line);
            continue;
        }
        let raw = if let Some(t) = &s.format {
            crate::format_template_with_data(t, &s.kind, &v, Some(data), None)
        } else if let Some(sep) = &s.join {
            crate::join_value(&v, sep)
        } else {
            format_value(&v, opts.bar_width, &opts.bar_style, opts.ascii)
        };
        let mut val = crate::apply_map(&raw, &s.map);
        val = transforms.iter().fold(val, |acc, op| {
            crate::apply_transform(&acc, std::slice::from_ref(*op))
        });
        let lbl = &labels[i];
        let key_ac = s
            .key_color
            .as_deref()
            .and_then(parse_color)
            .or(key_slot)
            .map(|(r, g, b)| ansi_rgb(r, g, b))
            .or_else(|| ac.clone());
        let value_ac = s
            .value_color
            .as_deref()
            .and_then(parse_color)
            .or_else(|| color_rule_pick(&s.color_by, &v, colors))
            .or(value_slot)
            .map(|(r, g, b)| ansi_rgb(r, g, b));
        let sep_raw = s.separator.as_deref().unwrap_or(&opts.separator);
        let sep = match (&sep_slot, opts.color) {
            (Some((r, g, b)), true) => {
                format!("{}{}{}", ansi_rgb(*r, *g, *b), sep_raw, RESET)
            }
            _ => sep_raw.to_string(),
        };
        let align_left = s
            .align
            .as_deref()
            .map(|x| x == "left")
            .unwrap_or(opts.key_align == "left");
        let line = if opts.color {
            let kac = key_ac.as_deref().unwrap_or(BOLD);
            let sc = style_codes(&s.style);
            let val = match &value_ac {
                Some(vc) => format!("{vc}{sc}{val}{RESET}"),
                None if !sc.is_empty() => format!("{sc}{val}{RESET}"),
                None => val,
            };
            if opts.compact {
                format!("{kac}{BOLD}{lbl}{RESET}{sep}{val}")
            } else if align_left {
                format!("{kac}{BOLD}{:<w$}{RESET}{sep}{val}", lbl, w = key_w)
            } else {
                format!("{kac}{BOLD}{:>w$}{RESET}{sep}{val}", lbl, w = key_w)
            }
        } else if opts.compact {
            format!("{lbl}{sep}{val}")
        } else if align_left {
            format!("{:<w$}{sep}{val}", lbl, w = key_w)
        } else {
            format!("{:>w$}{sep}{val}", lbl, w = key_w)
        };
        let line = format!("{}{}{}", s.prefix, line, s.suffix);
        let line = match s.max_width {
            Some(w) => crate::truncate_visible(&line, w, opts.ascii),
            None => line,
        };
        out.push(line);
    }
    out
}

pub fn visible_len(s: &str) -> usize {
    let mut n = 0;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                while let Some(&x) = chars.peek() {
                    chars.next();
                    if x.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            n += 1;
        }
    }
    n
}

pub fn pad_visible(s: &str, width: usize) -> String {
    let v = visible_len(s);
    if v >= width {
        s.to_string()
    } else {
        format!("{s}{}", " ".repeat(width - v))
    }
}
