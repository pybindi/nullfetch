use serde_json::{Value as J, json};
use std::fs;
use std::io::{BufRead, BufReader};
use std::net::UdpSocket;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static OS_RELEASE: OnceLock<String> = OnceLock::new();
static DISTRO_ID: OnceLock<String> = OnceLock::new();
static LOGICAL_CPUS: OnceLock<usize> = OnceLock::new();
static FIELDS_NEEDED: AtomicBool = AtomicBool::new(true);

/// Extra fields (JSON output or `{field}` templates) are optional for plain
/// text output. Modules can use this to skip hardware probes that only feed
/// those fields, such as the slow ACPI thermal-zone read.
pub fn set_fields_needed(needed: bool) {
    FIELDS_NEEDED.store(needed, Ordering::Relaxed);
}

fn fields_needed() -> bool {
    FIELDS_NEEDED.load(Ordering::Relaxed)
}

/// Logical CPU count, queried once for both the worker pool and CPU module.
pub fn logical_cpus() -> usize {
    *LOGICAL_CPUS.get_or_init(|| {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    })
}

/// `/etc/os-release` is read once per process instead of once per module.
fn os_release_text() -> &'static str {
    OS_RELEASE.get_or_init(|| {
        if cfg!(target_os = "linux") {
            fs::read_to_string("/etc/os-release").unwrap_or_default()
        } else {
            String::new()
        }
    })
}

#[derive(Clone, Debug)]
#[allow(dead_code)] // legacy/cache sentinel
pub enum Value {
    Text(String),
    Size {
        used: f64,
        total: f64,
        percent: i64,
    },
    Info {
        text: String,
        fields: std::collections::BTreeMap<String, String>,
    },
    None,
}

pub fn value_to_json(v: &Value) -> J {
    match v {
        Value::Text(s) => json!(s),
        Value::Size {
            used,
            total,
            percent,
        } => json!({"used":used,"total":total,"percent":percent}),
        Value::Info { text, fields } => {
            let mut m = serde_json::Map::new();
            m.insert("text".into(), json!(text));
            for (k, val) in fields {
                if k == "text" {
                    continue;
                }
                if ["used", "total"].contains(&k.as_str())
                    && let Ok(n) = val.parse::<f64>()
                {
                    m.insert(k.clone(), json!(n));
                    continue;
                }
                if k == "percent"
                    && let Ok(n) = val.parse::<i64>()
                {
                    m.insert(k.clone(), json!(n));
                    continue;
                }
                m.insert(k.clone(), json!(val));
            }
            J::Object(m)
        }
        Value::None => json!("?"),
    }
}
pub fn value_from_json(v: &J) -> Value {
    if let Some(s) = v.as_str() {
        return Value::Text(s.to_string());
    }
    if let Some(o) = v.as_object() {
        let used = o.get("used").and_then(|x| x.as_f64());
        let total = o.get("total").and_then(|x| x.as_f64());
        let percent = o.get("percent").and_then(|x| x.as_i64());
        if let (Some(u), Some(t), Some(p)) = (used, total, percent)
            && o.len() == 3
        {
            return Value::Size {
                used: u,
                total: t,
                percent: p,
            };
        }
        if let Some(text) = o.get("text").and_then(|x| x.as_str()) {
            let mut fields = std::collections::BTreeMap::new();
            for (k, val) in o {
                if k == "text" || k == "used" || k == "total" || k == "percent" {
                    continue;
                }
                if let Some(s) = val.as_str() {
                    fields.insert(k.clone(), s.to_string());
                } else {
                    fields.insert(k.clone(), val.to_string());
                }
            }
            if let (Some(u), Some(t), Some(p)) = (used, total, percent) {
                fields.insert("used".into(), u.to_string());
                fields.insert("total".into(), t.to_string());
                fields.insert("percent".into(), p.to_string());
            }
            return Value::Info {
                text: text.to_string(),
                fields,
            };
        }
        if let (Some(u), Some(t), Some(p)) = (used, total, percent) {
            return Value::Size {
                used: u,
                total: t,
                percent: p,
            };
        }
    }
    Value::Text(v.to_string())
}

pub fn value_text(v: &Value) -> String {
    match v {
        Value::Text(s) => s.clone(),
        Value::Size {
            used,
            total,
            percent,
        } => format!("{used}/{total} GiB ({percent}%)"),
        Value::Info { text, .. } => text.clone(),
        Value::None => "?".into(),
    }
}

pub fn value_field(v: &Value, key: &str) -> Option<String> {
    match v {
        Value::Text(s) => {
            if key == "text" || key == "value" {
                Some(s.clone())
            } else {
                None
            }
        }
        Value::Size {
            used,
            total,
            percent,
        } => match key {
            "used" => Some(used.to_string()),
            "total" => Some(total.to_string()),
            "percent" => Some(percent.to_string()),
            "text" | "value" => Some(format!("{used}/{total} GiB ({percent}%)")),
            _ => None,
        },
        Value::Info { text, fields } => {
            if key == "text" || key == "value" {
                Some(text.clone())
            } else {
                fields.get(key).cloned()
            }
        }
        Value::None => {
            if key == "text" || key == "value" {
                Some("?".into())
            } else {
                None
            }
        }
    }
}

trait StrExt {
    fn if_empty(self, d: String) -> String;
}
impl StrExt for String {
    fn if_empty(self, d: String) -> String {
        let t = self.trim();
        if t.is_empty() { d } else { t.to_string() }
    }
}
fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default()
}
fn cmd(prog: &str, args: &[&str]) -> String {
    Command::new(prog)
        .args(args)
        .output()
        .ok()
        .map(|o| {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if s.is_empty() {
                String::from_utf8_lossy(&o.stderr).trim().to_string()
            } else {
                s
            }
        })
        .unwrap_or_default()
}

fn has_program(prog: &str) -> bool {
    if prog.contains('/') || prog.contains('\\') {
        return Path::new(prog).is_file();
    }
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    let names = [prog.to_string(), format!("{prog}.exe")];
    std::env::split_paths(&paths).any(|dir| names.iter().any(|name| dir.join(name).is_file()))
}

pub fn get(field: &str) -> Value {
    if field.starts_with("command:") {
        return Value::Text(command_field(field));
    }
    let v = match field {
        "title" => {
            let u = std::env::var("USER")
                .or_else(|_| std::env::var("USERNAME"))
                .unwrap_or("?".into());
            let h = hostname();
            info_simple("title", format!("{u}@{h}"))
        }
        "break" | "separator" => info_simple("text", String::new()),
        "custom" => Value::Text(String::new()),
        "user" => info_simple(
            "name",
            std::env::var("USER")
                .or_else(|_| std::env::var("USERNAME"))
                .unwrap_or_else(|_| "?".into()),
        ),
        "host" => {
            let name = hostname();
            let mut f = std::collections::BTreeMap::new();
            f.insert("text".into(), name.clone());
            f.insert("name".into(), name.clone());
            if cfg!(target_os = "linux") {
                let model = read("/sys/devices/virtual/dmi/id/product_name")
                    .trim()
                    .to_string();
                let ver = read("/sys/devices/virtual/dmi/id/product_version")
                    .trim()
                    .to_string();
                let vendor = read("/sys/devices/virtual/dmi/id/sys_vendor")
                    .trim()
                    .to_string();
                if !model.is_empty() {
                    f.insert("model".into(), model.clone());
                }
                if !ver.is_empty() {
                    f.insert("version".into(), ver.clone());
                }
                if !vendor.is_empty() {
                    f.insert("vendor".into(), vendor.clone());
                }
                let text = if !model.is_empty() {
                    if !vendor.is_empty() && !model.to_lowercase().contains(&vendor.to_lowercase())
                    {
                        format!("{vendor} {model}")
                    } else {
                        model
                    }
                } else {
                    name.clone()
                };
                return Value::Info {
                    text: text.clone(),
                    fields: {
                        f.insert("text".into(), text.clone());
                        f
                    },
                };
            }
            Value::Info {
                text: name,
                fields: f,
            }
        }
        "os" => info_os(),
        "kernel" => info_simple("release", kernel()),
        "arch" => info_simple("arch", std::env::consts::ARCH.to_string()),
        "uptime" => info_simple("uptime", uptime()),
        "boot_time" => info_simple("time", boot_time()),
        "loadavg" => info_simple("load", loadavg()),
        "cpu" => deep_cpu(),
        "cpu_cores" => info_simple(
            "cores",
            std::thread::available_parallelism()
                .map(|n| n.get().to_string())
                .unwrap_or("?".into()),
        ),
        "gpu" => deep_gpu(),
        "ram" => deep_ram(),
        "swap" => swap(),
        "disk" => deep_disk_path(if cfg!(windows) { "C:\\" } else { "/" }),
        "disks" => info_disks(),
        "network" => deep_network(),
        "local_ip" => info_simple("ip", local_ip()),
        "public_ip" => info_simple("ip", public_ip()),
        "battery" => deep_battery(),
        "temperature" => info_simple("temp", temperature()),
        "resolution" => deep_display(),
        "shell" => info_shell(),
        "terminal" => deep_terminal(),
        "de" => deep_de(),
        "wm" => deep_wm(),
        "packages" => info_packages(),
        "processes" => info_simple("count", processes()),
        "init" => info_simple("name", init()),
        "locale" => info_simple("locale", locale()),
        "timezone" => info_simple("tz", timezone()),
        "date" => info_simple("date", date_now()),
        "motherboard" => info_simple("name", motherboard()),
        "bios" => info_simple("version", bios()),
        "display" => deep_display(),
        "audio" => info_simple("device", audio()),
        "bluetooth" => info_simple("state", bluetooth()),
        "power" => info_simple("state", power()),
        "theme" => info_theme(),
        "icons" => info_icons(),
        "font" => info_font(),
        "cursor" => info_cursor(),
        "wm_theme" => info_wm_theme(),
        _ => Value::Text("?".into()),
    };
    match &v {
        Value::Text(s)
            if s.trim().is_empty()
                && field != "break"
                && field != "separator"
                && field != "custom" =>
        {
            Value::Text("?".into())
        }
        Value::Info { text, .. }
            if text.trim().is_empty()
                && field != "break"
                && field != "separator"
                && field != "custom" =>
        {
            Value::Text("?".into())
        }
        _ => v,
    }
}

fn info_simple(key: &str, val: String) -> Value {
    let mut f = std::collections::BTreeMap::new();
    let t = if val.trim().is_empty() {
        "?".into()
    } else {
        val.trim().to_string()
    };
    f.insert(key.into(), t.clone());
    f.insert("text".into(), t.clone());
    Value::Info { text: t, fields: f }
}

fn hostname() -> String {
    {
        let f = "/etc/hostname";
        let t = read(f).trim().to_string();
        if !t.is_empty() {
            return t;
        }
    }
    let o = cmd("hostname", &[]);
    if !o.is_empty() {
        return o.lines().next().unwrap_or("?").to_string();
    }
    std::env::var("COMPUTERNAME").unwrap_or("?".into())
}

fn info_os_text() -> String {
    if cfg!(target_os = "linux") {
        for line in os_release_text().lines() {
            if let Some(v) = line.strip_prefix("PRETTY_NAME=") {
                return v.trim_matches('"').to_string();
            }
        }
    }
    if cfg!(target_os = "macos") {
        let name = cmd("sw_vers", &["-productName"]);
        let ver = cmd("sw_vers", &["-productVersion"]);
        if !name.is_empty() {
            return if ver.is_empty() {
                name
            } else {
                format!("{name} {ver}")
            };
        }
        return "macOS".into();
    }
    if cfg!(target_os = "windows") {
        let name = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(Get-CimInstance Win32_OperatingSystem).Caption",
            ],
        );
        if !name.is_empty() {
            return name.lines().next().unwrap_or("Windows").to_string();
        }
        return format!("Windows {}", std::env::consts::ARCH);
    }
    if cfg!(target_os = "freebsd") {
        let v = cmd("freebsd-version", &[]);
        return if v.is_empty() {
            "FreeBSD".into()
        } else {
            format!("FreeBSD {v}")
        };
    }
    std::env::consts::OS.to_string()
}
fn info_os() -> Value {
    let mut f = std::collections::BTreeMap::new();
    let text = info_os_text();
    f.insert("name".into(), text.clone());
    f.insert("id".into(), detect_distro_id());
    f.insert("arch".into(), std::env::consts::ARCH.to_string());
    if cfg!(target_os = "linux") {
        for line in os_release_text().lines() {
            if let Some(v) = line.strip_prefix("VERSION_ID=") {
                f.insert("version".into(), v.trim_matches('"').to_string());
            }
            if let Some(v) = line.strip_prefix("ID_LIKE=") {
                f.insert("like".into(), v.trim_matches('"').to_string());
            }
        }
    }
    if cfg!(target_os = "macos") {
        f.insert("version".into(), cmd("sw_vers", &["-productVersion"]));
    }
    Value::Info { text, fields: f }
}

pub fn detect_distro_id() -> String {
    DISTRO_ID
        .get_or_init(|| {
            if cfg!(target_os = "linux") {
                let mut id = String::new();
                let mut like = String::new();
                for line in os_release_text().lines() {
                    if let Some(v) = line.strip_prefix("ID=") {
                        id = v.trim_matches('"').to_lowercase();
                    }
                    if let Some(v) = line.strip_prefix("ID_LIKE=") {
                        like = v.trim_matches('"').to_lowercase();
                    }
                }
                if !id.is_empty() {
                    return id;
                }
                if let Some(first) = like.split_whitespace().next() {
                    return first.to_string();
                }
            }
            std::env::consts::OS.to_string()
        })
        .clone()
}

fn kernel() -> String {
    if cfg!(target_os = "linux") {
        // Read the proc file first; only fall back to spawning `uname` when it
        // is unavailable. (Passing `cmd(...)` to `if_empty` would run it
        // unconditionally because arguments are evaluated eagerly.)
        let v = read("/proc/sys/kernel/osrelease").trim().to_string();
        if !v.is_empty() {
            return v;
        }
        return cmd("uname", &["-r"]).if_empty("?".into());
    }
    if cfg!(target_os = "windows") {
        let v = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "[System.Environment]::OSVersion.Version.ToString()",
            ],
        );
        return if v.is_empty() {
            cmd("cmd", &["/c", "ver"])
        } else {
            v
        };
    }
    cmd("uname", &["-r"]).if_empty("?".into())
}

fn uptime() -> String {
    if cfg!(target_os = "linux") {
        let s = read("/proc/uptime");
        let secs: f64 = s
            .split_whitespace()
            .next()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0);
        if secs > 0.0 {
            return fmt_dur(secs as u64);
        }
    }
    if cfg!(target_os = "macos") {
        let out = cmd("sysctl", &["-n", "kern.boottime"]);
        if let Some(ts) = out
            .split("sec = ")
            .nth(1)
            .and_then(|s| s.split(',').next())
            .and_then(|n| n.trim().parse::<i64>().ok())
        {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(ts);
            if now > ts {
                return fmt_dur((now - ts) as u64);
            }
        }
    }
    if cfg!(target_os = "windows") {
        let out = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(Get-Date) - (gcim Win32_OperatingSystem).LastBootUpTime | ForEach-Object { [int]$_.TotalSeconds }",
            ],
        );
        if let Ok(secs) = out.trim().parse::<u64>() {
            return fmt_dur(secs);
        }
    }
    let out = cmd("uptime", &[]);
    if !out.is_empty() {
        return out;
    }
    "?".into()
}

fn fmt_dur(secs: u64) -> String {
    let d = secs / 86400;
    let h = (secs % 86400) / 3600;
    let m = (secs % 3600) / 60;
    let mut out = vec![];
    if d > 0 {
        out.push(format!("{d}d"));
    }
    if h > 0 {
        out.push(format!("{h}h"));
    }
    out.push(format!("{m}m"));
    out.join(" ")
}

fn boot_time() -> String {
    if cfg!(target_os = "linux") {
        let s = read("/proc/stat");
        for line in s.lines() {
            if let Some(v) = line.strip_prefix("btime ")
                && let Ok(ts) = v.trim().parse::<i64>()
            {
                return format_epoch(ts);
            }
        }
    }
    if cfg!(target_os = "macos") {
        let out = cmd("sysctl", &["-n", "kern.boottime"]);
        if let Some(ts) = out
            .split("sec = ")
            .nth(1)
            .and_then(|s| s.split(',').next())
            .and_then(|n| n.trim().parse::<i64>().ok())
        {
            return format_epoch(ts);
        }
    }
    if cfg!(target_os = "windows") {
        let out = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(gcim Win32_OperatingSystem).LastBootUpTime.ToString('yyyy-MM-dd HH:mm')",
            ],
        );
        if !out.is_empty() {
            return out.lines().next().unwrap_or("?").to_string();
        }
    }
    "?".into()
}

fn format_epoch(ts: i64) -> String {
    #[cfg(unix)]
    unsafe {
        unsafe extern "C" {
            fn localtime(t: *const i64) -> *mut tm;
        }
        #[repr(C)]
        struct tm {
            tm_sec: i32,
            tm_min: i32,
            tm_hour: i32,
            tm_mday: i32,
            tm_mon: i32,
            tm_year: i32,
            tm_wday: i32,
            tm_yday: i32,
            tm_isdst: i32,
            tm_gmtoff: i64,
            tm_zone: *const i8,
        }
        let p = localtime(&ts as *const i64);
        if !p.is_null() {
            let t = &*p;
            return format!(
                "{:04}-{:02}-{:02} {:02}:{:02}",
                t.tm_year + 1900,
                t.tm_mon + 1,
                t.tm_mday,
                t.tm_hour,
                t.tm_min
            );
        }
    }
    ts.to_string()
}

fn loadavg() -> String {
    if cfg!(target_os = "linux") {
        let s = read("/proc/loadavg");
        let p: Vec<&str> = s.split_whitespace().collect();
        if p.len() >= 3 {
            return format!("{} {} {}", p[0], p[1], p[2]);
        }
    }
    if cfg!(unix) {
        let out = cmd("sysctl", &["-n", "vm.loadavg"]);
        if !out.is_empty() {
            return out.replace(['{', '}'], "").trim().to_string();
        }
    }
    "?".into()
}

fn info_cpu() -> Value {
    let mut f = std::collections::BTreeMap::new();
    let mut name = String::new();
    let cores = logical_cpus().to_string();
    f.insert("cores".into(), cores.clone());
    if cfg!(target_os = "linux") {
        // CPU model is near the top; stop at the first match instead of
        // reading every core's section of /proc/cpuinfo.
        if let Ok(file) = fs::File::open("/proc/cpuinfo") {
            for line in BufReader::new(file).lines().map_while(Result::ok) {
                let l = line.to_lowercase();
                if l.starts_with("model name")
                    && let Some((_, v)) = line.split_once(':')
                {
                    name = v.trim().to_string();
                    break;
                }
            }
        }
        if let Ok(freq) =
            fs::read_to_string("/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq")
            && let Ok(khz) = freq.trim().parse::<f64>()
        {
            f.insert("freq_ghz".into(), format!("{:.2}", khz / 1_000_000.0));
        }
    }
    if cfg!(target_os = "macos") {
        name = cmd("sysctl", &["-n", "machdep.cpu.brand_string"]);
        let c = cmd("sysctl", &["-n", "hw.logicalcpu"]);
        if !c.is_empty() {
            f.insert("cores".into(), c);
        }
        let freq = cmd("sysctl", &["-n", "hw.cpufrequency_max"]);
        if let Ok(hz) = freq.trim().parse::<f64>()
            && hz > 0.0
        {
            f.insert("freq_ghz".into(), format!("{:.2}", hz / 1_000_000_000.0));
        }
    }
    if cfg!(target_os = "windows") {
        name = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name)",
            ],
        );
        let c = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(Get-CimInstance Win32_ComputerSystem).NumberOfLogicalProcessors",
            ],
        );
        if !c.is_empty() {
            f.insert("cores".into(), c);
        }
        let mhz = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty MaxClockSpeed)",
            ],
        );
        if let Ok(m) = mhz.trim().parse::<f64>()
            && m > 0.0
        {
            f.insert("freq_ghz".into(), format!("{:.2}", m / 1000.0));
        }
    }
    if name.is_empty() {
        name = std::env::consts::ARCH.to_string();
    }
    f.insert("name".into(), name.clone());
    Value::Info {
        text: name,
        fields: f,
    }
}

fn info_gpu() -> Value {
    let mut names: Vec<String> = vec![];
    let mut drivers: Vec<String> = vec![];
    if cfg!(target_os = "linux") {
        if let Ok(entries) = fs::read_dir("/sys/class/drm") {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if !name.starts_with("card") || name.contains('-') {
                    continue;
                }
                let dev = e.path().join("device");
                let vendor = read(dev.join("vendor")).trim().to_string();
                let device = read(dev.join("device")).trim().to_string();
                if vendor.is_empty() || device.is_empty() {
                    continue;
                }
                let label =
                    pci_lookup(&vendor, &device).unwrap_or_else(|| format!("{vendor}:{device}"));
                if !names.contains(&label) {
                    names.push(label);
                }
                let drv = fs::read_link(dev.join("driver"))
                    .ok()
                    .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
                    .unwrap_or_default();
                if !drv.is_empty() && !drivers.contains(&drv) {
                    drivers.push(drv);
                }
            }
        }
        if names.is_empty() {
            let out = cmd(
                "sh",
                &[
                    "-c",
                    "lspci 2>/dev/null | grep -Ei 'vga|3d|display' | head -n1 | sed 's/.*: //' ",
                ],
            );
            if !out.is_empty() {
                names.push(out.lines().next().unwrap_or("?").to_string());
            }
        }
    }
    if cfg!(target_os = "macos") {
        let o = cmd(
            "sh",
            &[
                "-c",
                "system_profiler SPDisplaysDataType 2>/dev/null | awk -F': ' '/Chipset Model/{print $2; exit}'",
            ],
        );
        if !o.is_empty() {
            names.push(o);
        }
    }
    if cfg!(target_os = "windows") {
        let o = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(Get-CimInstance Win32_VideoController | Select-Object -First 1 -ExpandProperty Name)",
            ],
        );
        if !o.is_empty() {
            names.push(o);
        }
        let d = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(Get-CimInstance Win32_VideoController | Select-Object -First 1 -ExpandProperty DriverVersion)",
            ],
        );
        if !d.is_empty() {
            drivers.push(d);
        }
    }
    let text = if names.is_empty() {
        "?".into()
    } else {
        names.join(", ")
    };
    let mut f = std::collections::BTreeMap::new();
    f.insert("name".into(), text.clone());
    f.insert("count".into(), names.len().to_string());
    if !drivers.is_empty() {
        f.insert("driver".into(), drivers.join(", "));
    }
    Value::Info { text, fields: f }
}
fn pci_lookup(vendor: &str, device: &str) -> Option<String> {
    let v = vendor.trim_start_matches("0x").trim();
    let d = device.trim_start_matches("0x").trim();
    if v.len() < 4 || d.len() < 4 {
        return None;
    }
    let v = &v[..4];
    let d = &d[..4];
    // `pci.ids` is ~1.6 MB. Stream it and stop at the end of the matching
    // vendor block instead of allocating and scanning the whole file.
    let file = fs::File::open("/usr/share/hwdata/pci.ids").ok()?;
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let mut in_vendor = false;
    let mut seen_vendor = false;
    loop {
        line.clear();
        if reader.read_line(&mut line).ok()? == 0 {
            break;
        }
        let l = line.trim_end_matches(['\n', '\r']);
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if !l.starts_with('\t') {
            if seen_vendor {
                break;
            }
            if l.get(..4).is_some_and(|p| p.eq_ignore_ascii_case(v)) {
                in_vendor = true;
                seen_vendor = true;
            }
            continue;
        }
        if in_vendor && !l.starts_with("\t\t") {
            let l = l.trim_start_matches('\t');
            if l.get(..4).is_some_and(|p| p.eq_ignore_ascii_case(d))
                && let Some(name) = l.get(4..)
            {
                let name = name.trim();
                if !name.is_empty() {
                    return Some(name.to_string());
                }
            }
        }
    }
    None
}

fn meminfo_kb() -> std::collections::HashMap<String, u64> {
    let mut m = std::collections::HashMap::new();
    for line in read("/proc/meminfo").lines() {
        if let Some((k, v)) = line.split_once(':') {
            let n = v
                .split_whitespace()
                .next()
                .and_then(|x| x.parse::<u64>().ok())
                .unwrap_or(0);
            m.insert(k.trim().to_string(), n);
        }
    }
    m
}
fn size_kb_named(used_kb: u64, total_kb: u64, name: &str) -> Value {
    let total = (total_kb as f64 / 1024.0 / 1024.0 * 10.0).round() / 10.0;
    let used = (used_kb as f64 / 1024.0 / 1024.0 * 10.0).round() / 10.0;
    let pct = if total_kb > 0 {
        ((used_kb as f64 / total_kb as f64) * 100.0).round() as i64
    } else {
        0
    };
    let text = format!("{used}/{total} GiB ({pct}%)");
    let mut f = std::collections::BTreeMap::new();
    f.insert("text".into(), text.clone());
    f.insert("used".into(), format!("{used}"));
    f.insert("total".into(), format!("{total}"));
    f.insert("percent".into(), format!("{pct}"));
    if !name.is_empty() {
        f.insert("name".into(), name.to_string());
    }
    Value::Info { text, fields: f }
}
fn ram() -> Value {
    if cfg!(target_os = "linux") {
        let m = meminfo_kb();
        let t = m.get("MemTotal").copied().unwrap_or(0);
        let a = m
            .get("MemAvailable")
            .copied()
            .unwrap_or_else(|| m.get("MemFree").copied().unwrap_or(0));
        if t > 0 {
            return size_kb_named(t.saturating_sub(a), t, "ram");
        }
    }
    if cfg!(target_os = "macos") {
        let total = cmd("sysctl", &["-n", "hw.memsize"])
            .trim()
            .parse::<u64>()
            .unwrap_or(0)
            / 1024;
        let vm = cmd("vm_stat", &[]);
        let mut page = 4096u64;
        let mut free = 0u64;
        let mut inactive = 0u64;
        let mut spec = 0u64;
        for line in vm.lines() {
            if line.starts_with("page size of") {
                page = line
                    .split_whitespace()
                    .nth(7)
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(4096);
            }
            if let Some((k, v)) = line.split_once(':') {
                let n = v.trim().trim_end_matches('.').replace('.', "");
                let n = n.parse::<u64>().unwrap_or(0);
                match k.trim() {
                    "Pages free" => free = n,
                    "Pages inactive" => inactive = n,
                    "Pages speculative" => spec = n,
                    _ => {}
                }
            }
        }
        let avail = (free + inactive + spec).saturating_mul(page) / 1024;
        if total > 0 {
            return size_kb_named(total.saturating_sub(avail), total, "ram");
        }
    }
    if cfg!(target_os = "windows") {
        let out = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "$os=gcim Win32_OperatingSystem; \"$($os.TotalVisibleMemorySize) $($os.FreePhysicalMemory)\"",
            ],
        );
        let p: Vec<u64> = out
            .split_whitespace()
            .filter_map(|n| n.parse().ok())
            .collect();
        if p.len() == 2 {
            return size_kb_named(p[0].saturating_sub(p[1]), p[0], "ram");
        }
    }
    Value::Text("?".into())
}
fn swap() -> Value {
    if cfg!(target_os = "linux") {
        let m = meminfo_kb();
        let t = m.get("SwapTotal").copied().unwrap_or(0);
        let f = m.get("SwapFree").copied().unwrap_or(0);
        if t == 0 {
            return Value::Text("none".into());
        } else {
            return size_kb_named(t.saturating_sub(f), t, "swap");
        }
    }
    if cfg!(target_os = "macos") {
        let out = cmd("sysctl", &["-n", "vm.swapusage"]);
        if !out.is_empty() {
            return info_simple("swap", out);
        }
    }
    if cfg!(target_os = "windows") {
        let out = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "$os=gcim Win32_OperatingSystem; \"$($os.TotalVirtualMemorySize-$os.FreeVirtualMemory) $($os.TotalVirtualMemorySize)\"",
            ],
        );
        let p: Vec<u64> = out
            .split_whitespace()
            .filter_map(|n| n.parse().ok())
            .collect();
        if p.len() == 2 {
            return size_kb_named(p[0], p[1], "swap");
        }
    }
    Value::Text("?".into())
}

fn disk_path(path: &str) -> Value {
    #[cfg(unix)]
    {
        use std::ffi::CString;
        use std::mem::MaybeUninit;
        unsafe extern "C" {
            fn statvfs(path: *const i8, buf: *mut Statvfs) -> i32;
        }
        #[repr(C)]
        struct Statvfs {
            f_bsize: u64,
            f_frsize: u64,
            f_blocks: u64,
            f_bfree: u64,
            f_bavail: u64,
            f_files: u64,
            f_ffree: u64,
            f_favail: u64,
            f_fsid: u64,
            f_flag: u64,
            f_namemax: u64,
            __f_spare: [i32; 6],
        }
        if let Ok(c) = CString::new(path) {
            unsafe {
                let mut buf = MaybeUninit::<Statvfs>::uninit();
                if statvfs(c.as_ptr(), buf.as_mut_ptr()) == 0 {
                    let b = buf.assume_init();
                    let total = b.f_blocks.saturating_mul(b.f_frsize) / 1024;
                    let avail = b.f_bavail.saturating_mul(b.f_frsize) / 1024;
                    return size_kb_named(total.saturating_sub(avail), total, path);
                }
            }
        }
    }
    if cfg!(target_os = "windows") {
        let drive = path.chars().next().unwrap_or('C');
        let out = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                &format!(
                    "$d=Get-PSDrive -Name {drive}; \"$($d.Used/1KB) $(($d.Used+$d.Free)/1KB)\""
                ),
            ],
        );
        let p: Vec<u64> = out
            .split_whitespace()
            .filter_map(|n| n.replace(',', ".").parse::<f64>().ok().map(|x| x as u64))
            .collect();
        if p.len() == 2 {
            return size_kb_named(p[0], p[1], path);
        }
    }
    let out = cmd("df", &["-Pk", path]);
    if let Some(line) = out.lines().nth(1) {
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.len() >= 4 {
            let t = p[1].parse().unwrap_or(0);
            let u = p[2].parse().unwrap_or(0);
            return size_kb_named(u, t, path);
        }
    }
    Value::Text("?".into())
}

fn disks() -> String {
    if cfg!(target_os = "linux") {
        let m = read("/proc/mounts");
        let mut out = vec![];
        for line in m.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() < 3 {
                continue;
            }
            let fs = p[2];
            let mp = p[1];
            if matches!(
                fs,
                "tmpfs"
                    | "devtmpfs"
                    | "squashfs"
                    | "overlay"
                    | "proc"
                    | "sysfs"
                    | "cgroup2"
                    | "efivarfs"
                    | "debugfs"
                    | "tracefs"
            ) {
                continue;
            }
            if !p[0].starts_with('/') {
                continue;
            }
            let d = disk_path(mp);
            let used = value_field(&d, "used").unwrap_or_else(|| "?".into());
            let total = value_field(&d, "total").unwrap_or_else(|| "?".into());
            let percent = value_field(&d, "percent").unwrap_or_else(|| "?".into());
            out.push(format!("{mp}: {used}/{total} GiB ({percent}%)"));
            if out.len() >= 5 {
                break;
            }
        }
        return if out.is_empty() {
            "?".into()
        } else {
            out.join(", ")
        };
    }
    if cfg!(target_os = "macos") {
        let out = cmd("df", &["-H"]);
        let mut lines = vec![];
        for line in out.lines().skip(1) {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 6 {
                let mp = p.last().unwrap_or(&"");
                if mp.starts_with("/Volumes") || *mp == "/" {
                    lines.push(format!(
                        "{mp}: {} / {}",
                        p.get(2).unwrap_or(&"?"),
                        p.get(1).unwrap_or(&"?")
                    ));
                }
            }
            if lines.len() >= 5 {
                break;
            }
        }
        return if lines.is_empty() {
            "?".into()
        } else {
            lines.join(", ")
        };
    }
    if cfg!(target_os = "windows") {
        let out = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "Get-PSDrive -PSProvider FileSystem | ForEach-Object { '{0}: {1:N1}/{2:N1} GiB' -f $_.Name, ($_.Used/1GB), (($_.Used+$_.Free)/1GB) }",
            ],
        );
        let lines: Vec<String> = out
            .lines()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .take(5)
            .collect();
        return if lines.is_empty() {
            "?".into()
        } else {
            lines.join(", ")
        };
    }
    "?".into()
}

fn network() -> String {
    let ip = local_ip();
    let iface = default_iface().unwrap_or_default();
    if !iface.is_empty() && ip != "?" {
        format!("{iface} ({ip})")
    } else if ip != "?" {
        ip
    } else {
        "?".into()
    }
}
fn default_iface() -> Option<String> {
    if cfg!(target_os = "linux") {
        let s = read("/proc/net/route");
        for line in s.lines().skip(1) {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 3 && p[1] == "00000000" && p[2] != "00000000" {
                return Some(p[0].to_string());
            }
        }
    }
    if cfg!(target_os = "macos") {
        let o = cmd(
            "sh",
            &[
                "-c",
                "route -n get default 2>/dev/null | awk '/interface:/{print $2; exit}'",
            ],
        );
        if !o.is_empty() {
            return Some(o);
        }
    }
    None
}
fn local_ip() -> String {
    // UDP connect only selects a route; it does not send a packet and needs no
    // external process. It also works on macOS and Windows.
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0")
        && sock.connect("1.1.1.1:80").is_ok()
        && let Ok(addr) = sock.local_addr()
    {
        let ip = addr.ip().to_string();
        if !ip.is_empty() && ip != "0.0.0.0" {
            return ip;
        }
    }
    if cfg!(target_os = "linux") {
        let out = cmd("ip", &["-4", "route", "get", "1.1.1.1"]);
        for tok in out.split_whitespace().collect::<Vec<_>>().windows(2) {
            if tok[0] == "src" {
                return tok[1].to_string();
            }
        }
    }
    if cfg!(target_os = "macos") {
        let o = cmd("ipconfig", &["getifaddr", "en0"]);
        if !o.is_empty() {
            return o;
        }
    }
    if cfg!(target_os = "windows") {
        let o = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(Get-NetIPAddress -AddressFamily IPv4 | Where-Object {$_.IPAddress -notlike '169.*' -and $_.IPAddress -ne '127.0.0.1'} | Select-Object -First 1 -ExpandProperty IPAddress)",
            ],
        );
        if !o.is_empty() {
            return o;
        }
    }
    "?".into()
}
fn public_ip() -> String {
    for (prog, args) in [
        (
            "curl",
            vec!["-fsS", "--max-time", "1", "https://icanhazip.com"],
        ),
        (
            "curl",
            vec!["-fsS", "--max-time", "1", "https://api.ipify.org"],
        ),
        ("wget", vec!["-qO-", "--timeout=1", "https://icanhazip.com"]),
    ] {
        let out = cmd(prog, &args);
        let t = out.trim().to_string();
        if !t.is_empty() && t.len() < 100 {
            return t;
        }
    }
    "?".into()
}

fn battery() -> String {
    if cfg!(target_os = "linux") {
        let base = Path::new("/sys/class/power_supply");
        if let Ok(entries) = fs::read_dir(base) {
            for e in entries.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if !n.starts_with("BAT") {
                    continue;
                }
                let cap = read(e.path().join("capacity")).trim().to_string();
                let status = read(e.path().join("status")).trim().to_string();
                if !cap.is_empty() {
                    return if status.is_empty() {
                        format!("{cap}%")
                    } else {
                        format!("{cap}% ({status})")
                    };
                }
            }
        }
    }
    if cfg!(target_os = "macos") {
        let o = cmd("pmset", &["-g", "batt"]);
        if o.contains('%') {
            return o
                .lines()
                .find(|l| l.contains('%'))
                .unwrap_or("?")
                .trim()
                .to_string();
        }
    }
    if cfg!(target_os = "windows") {
        let o = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "$b=Get-CimInstance Win32_Battery; if($b){ '{0}% ({1})' -f $b.EstimatedChargeRemaining, $b.BatteryStatus }",
            ],
        );
        if !o.is_empty() {
            return o;
        }
    }
    "?".into()
}
fn temperature() -> String {
    if cfg!(target_os = "linux") {
        if let Ok(entries) = fs::read_dir("/sys/class/thermal") {
            for e in entries.flatten() {
                let t = read(e.path().join("temp")).trim().to_string();
                if let Ok(v) = t.parse::<f64>() {
                    if v > 1000.0 {
                        return format!("{:.1}°C", v / 1000.0);
                    } else if v > 0.0 && v < 200.0 {
                        return format!("{v:.1}°C");
                    }
                }
            }
        }
        let out = cmd(
            "sh",
            &[
                "-c",
                "sensors 2>/dev/null | awk '/Package id 0|Tctl|temp1/ {gsub(/[+°C]/,\"\",$0); for(i=1;i<=NF;i++) if($i ~ /[0-9]+\\.[0-9]/){print $i; exit}}'",
            ],
        );
        if !out.is_empty() {
            return format!("{}°C", out.lines().next().unwrap_or("?"));
        }
    }
    if cfg!(target_os = "macos") {
        let o = cmd(
            "sh",
            &["-c", "istats cpu temp 2>/dev/null | awk '{print $3; exit}'"],
        );
        if !o.is_empty() {
            return o;
        }
    }
    "?".into()
}
#[derive(Default)]
struct DisplayInfo {
    resolutions: Vec<String>,
    refresh: String,
    scale: String,
    primary: String,
}

fn refresh_from_line(line: &str) -> String {
    if !line.contains('*') {
        return String::new();
    }
    for tok in line.split_whitespace() {
        let t = tok.trim_matches(|c| c == '*' || c == '+');
        if let Ok(hz) = t.parse::<f64>()
            && hz > 1.0
        {
            return format!("{hz:.2}");
        }
    }
    String::new()
}

fn scale_from_line(line: &str) -> String {
    if let Some(v) = line.trim().strip_prefix("Transform:")
        && let Some(first) = v.split_whitespace().next()
        && let Ok(n) = first.parse::<f64>()
        && n > 0.0
    {
        return format!("{n:.2}");
    }
    String::new()
}

fn parse_xrandr(out: &str) -> DisplayInfo {
    let mut info = DisplayInfo::default();
    let lines: Vec<&str> = out.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let t = line.trim();
        let toks: Vec<&str> = t.split_whitespace().collect();
        if toks.len() >= 3
            && toks[1] == "connected"
            && let Some(tok) = toks
                .iter()
                .skip(2)
                .find(|x| x.chars().next().is_some_and(|c| c.is_ascii_digit()) && x.contains('x'))
        {
            let res = tok.split('+').next().unwrap_or(tok).to_string();
            if !res.is_empty() && !info.resolutions.contains(&res) {
                info.resolutions.push(res);
            }
            if info.primary.is_empty() || toks.contains(&"primary") {
                info.primary = toks[0].to_string();
            }
        }
        if info.refresh.is_empty() {
            info.refresh = refresh_from_line(t);
            // `xrandr --verbose` marks the active mode with `*current` and
            // reports its refresh rate on a following `clock ...Hz` line.
            if info.refresh.is_empty() && t.contains("*current") {
                for follow in lines.iter().skip(i + 1).take(4) {
                    for tok in follow.split_whitespace() {
                        if tok.ends_with("KHz") {
                            continue;
                        }
                        if let Some(v) = tok.strip_suffix("Hz")
                            && let Ok(hz) = v.parse::<f64>()
                            && hz > 1.0
                        {
                            info.refresh = format!("{hz:.2}");
                            break;
                        }
                    }
                    if !info.refresh.is_empty() {
                        break;
                    }
                }
            }
        }
        if info.scale.is_empty() {
            info.scale = scale_from_line(t);
        }
    }
    info
}

fn parse_edid_refresh(edid: &[u8], wanted: &str) -> String {
    if edid.len() < 128 {
        return String::new();
    }
    let (want_w, want_h) = wanted
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse::<u64>().ok()?, h.parse::<u64>().ok()?)))
        .unwrap_or((0, 0));
    let mut fallback = String::new();
    for base in [54usize, 72, 90, 108] {
        let d = &edid[base..base + 18];
        if d[0] == 0 && d[1] == 0 {
            continue;
        }
        let pixel_clock = u16::from_le_bytes([d[0], d[1]]) as f64 * 10_000.0;
        let h_active = d[2] as u64 | (((d[4] >> 4) as u64) << 8);
        let h_blank = d[3] as u64 | (((d[4] & 0x0f) as u64) << 8);
        let v_active = d[5] as u64 | (((d[7] >> 4) as u64) << 8);
        let v_blank = d[6] as u64 | (((d[7] & 0x0f) as u64) << 8);
        let h_total = h_active + h_blank;
        let v_total = v_active + v_blank;
        if h_total == 0 || v_total == 0 {
            continue;
        }
        let hz = pixel_clock / (h_total as f64 * v_total as f64);
        if !(1.0..500.0).contains(&hz) {
            continue;
        }
        let text = format!("{hz:.2}");
        if want_w == h_active && want_h == v_active {
            return text;
        }
        if fallback.is_empty() {
            fallback = text;
        }
    }
    fallback
}

fn sysfs_display_info() -> Option<DisplayInfo> {
    let mut info = DisplayInfo::default();
    let mut primary_enabled = false;
    let rd = fs::read_dir("/sys/class/drm").ok()?;
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if !name.contains('-') {
            continue;
        }
        let p = e.path();
        if read(p.join("status")).trim() != "connected" {
            continue;
        }
        let res = read(p.join("modes"))
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if res.is_empty() {
            continue;
        }
        if !info.resolutions.contains(&res) {
            info.resolutions.push(res.clone());
        }
        let edid = fs::read(p.join("edid")).unwrap_or_default();
        let refresh = parse_edid_refresh(&edid, &res);
        if !refresh.is_empty()
            && (info.refresh.is_empty()
                || refresh.parse::<f64>().unwrap_or(0.0)
                    > info.refresh.parse::<f64>().unwrap_or(0.0))
        {
            info.refresh = refresh;
        }
        let enabled = read(p.join("enabled")).trim() == "enabled";
        let connector = name
            .split_once('-')
            .map(|(_, rest)| rest)
            .unwrap_or(&name)
            .to_string();
        if info.primary.is_empty() || (enabled && !primary_enabled) {
            info.primary = connector;
            primary_enabled = enabled;
        }
    }
    if info.resolutions.is_empty() {
        None
    } else {
        Some(info)
    }
}

fn display_info() -> Option<DisplayInfo> {
    // Prefer kernel DRM data: it costs only a few file reads and also works on
    // Wayland sessions where xrandr is unavailable. Fall back to xrandr only
    // for non-DRM setups.
    let Some(mut info) = sysfs_display_info() else {
        return xrandr_info();
    };
    if info.scale.is_empty() {
        let scale = first_nonempty(&[
            std::env::var("GDK_SCALE").unwrap_or_default(),
            std::env::var("QT_SCALE_FACTOR").unwrap_or_default(),
        ]);
        info.scale = if scale.is_empty() {
            "1.00".into()
        } else {
            scale
        };
    }
    Some(info)
}

fn xrandr_info() -> Option<DisplayInfo> {
    let out = cmd("xrandr", &["--verbose"]);
    if out.trim().is_empty() {
        None
    } else {
        Some(parse_xrandr(&out))
    }
}

fn info_display_from_xrandr(xr: Option<&DisplayInfo>) -> Value {
    let mut res: Vec<String> = vec![];
    if cfg!(target_os = "linux") {
        if let Some(x) = xr {
            res = x.resolutions.clone();
        }
        if res.is_empty()
            && let Ok(entries) = fs::read_dir("/sys/class/drm")
        {
            for e in entries.flatten() {
                let pth = e.path().join("modes");
                if let Ok(ms) = fs::read_to_string(pth)
                    && let Some(line) = ms.lines().next()
                {
                    let l = line.trim();
                    if !l.is_empty() && !res.iter().any(|v| v == l) {
                        res.push(l.to_string());
                    }
                }
            }
        }
    }
    if cfg!(target_os = "macos") {
        let out = cmd(
            "sh",
            &[
                "-c",
                "system_profiler SPDisplaysDataType 2>/dev/null | awk '/Resolution/{print $2\"x\"$4; exit}'",
            ],
        );
        if !out.is_empty() {
            res.push(out);
        }
    }
    if cfg!(target_os = "windows") {
        let out = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "$v=Get-CimInstance Win32_VideoController | Select-Object -First 1; if($v){\"$($v.CurrentHorizontalResolution)x$($v.CurrentVerticalResolution)\"}",
            ],
        );
        if !out.is_empty() {
            res.push(out);
        }
    }
    let text = if res.is_empty() {
        "?".into()
    } else {
        res.join(", ")
    };
    let mut f = std::collections::BTreeMap::new();
    f.insert("text".into(), text.clone());
    f.insert("resolution".into(), text.clone());
    f.insert("count".into(), res.len().to_string());
    Value::Info { text, fields: f }
}

fn info_shell() -> Value {
    let path = std::env::var("SHELL")
        .or_else(|_| std::env::var("COMSPEC"))
        .unwrap_or("?".into());
    let name = Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.clone());
    let mut f = std::collections::BTreeMap::new();
    f.insert("name".into(), name.clone());
    f.insert("path".into(), path.clone());
    let ver = cmd(&path, &["--version"]);
    if !ver.is_empty() {
        let first = ver.lines().next().unwrap_or("").trim().to_string();
        if !first.is_empty() {
            f.insert("version".into(), first);
        }
    }
    Value::Info {
        text: name,
        fields: f,
    }
}
fn info_terminal() -> Value {
    let mut name = std::env::var("TERM_PROGRAM")
        .or_else(|_| std::env::var("TERMINAL_EMULATOR"))
        .unwrap_or_default();
    if name.is_empty() {
        name = std::env::var("TERM").unwrap_or("?".into());
    }
    let mut f = std::collections::BTreeMap::new();
    f.insert("name".into(), name.clone());
    if let Ok(v) = std::env::var("TERM_PROGRAM_VERSION") {
        f.insert("version".into(), v.clone());
    }
    if let Ok(v) = std::env::var("TERM") {
        f.insert("term".into(), v);
    }
    Value::Info {
        text: name,
        fields: f,
    }
}
fn de() -> String {
    if cfg!(target_os = "macos") {
        return "Aqua".into();
    }
    if cfg!(target_os = "windows") {
        return "Windows Shell".into();
    }
    std::env::var("XDG_CURRENT_DESKTOP")
        .or_else(|_| std::env::var("DESKTOP_SESSION"))
        .unwrap_or("?".into())
}
fn wm() -> String {
    if cfg!(target_os = "macos") {
        return "Quartz Compositor".into();
    }
    if cfg!(target_os = "windows") {
        return "DWM".into();
    }
    if std::env::var("WAYLAND_DISPLAY")
        .ok()
        .filter(|s| !s.is_empty())
        .is_some()
    {
        return std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "Wayland".into());
    }
    std::env::var("XDG_SESSION_DESKTOP")
        .or_else(|_| std::env::var("XDG_CURRENT_DESKTOP"))
        .unwrap_or_else(|_| std::env::var("XDG_SESSION_TYPE").unwrap_or("?".into()))
}
fn info_packages() -> Value {
    let mut managers: Vec<(String, i64)> = vec![];
    if cfg!(target_os = "linux") {
        if let Ok(rd) = fs::read_dir("/var/lib/pacman/local") {
            let n = rd
                .flatten()
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .count() as i64;
            if n > 1 {
                managers.push(("pacman".into(), n - 1));
            }
        }
        if let Ok(s) = fs::read_to_string("/var/lib/dpkg/status") {
            let n = s.lines().filter(|l| l.starts_with("Package: ")).count() as i64;
            if n > 0 {
                managers.push(("dpkg".into(), n));
            }
        }
        for (name, prog, cmdline) in [
            ("rpm", "rpm", "rpm -qa 2>/dev/null | wc -l"),
            ("xbps", "xbps-query", "xbps-query -l 2>/dev/null | wc -l"),
            ("apk", "apk", "apk info 2>/dev/null | wc -l"),
            ("flatpak", "flatpak", "flatpak list 2>/dev/null | wc -l"),
            ("snap", "snap", "snap list 2>/dev/null | tail -n +2 | wc -l"),
        ] {
            // Skipping absent managers avoids a shell spawn for each one.
            if !has_program(prog) {
                continue;
            }
            let out = cmd("sh", &["-c", cmdline]);
            if let Ok(n) = out.trim().parse::<i64>()
                && n > 0
            {
                managers.push((name.into(), n));
            }
        }
    }
    if cfg!(target_os = "macos") && has_program("brew") {
        let b = cmd("sh", &["-c", "brew list --formula 2>/dev/null | wc -l"]);
        if let Ok(n) = b.trim().parse::<i64>()
            && n > 0
        {
            managers.push(("brew".into(), n));
        }
    }
    if cfg!(target_os = "windows") {
        let c = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(choco list --local-only -r 2>$null | Measure-Object).Count",
            ],
        );
        if let Ok(n) = c.trim().parse::<i64>()
            && n > 0
        {
            managers.push(("choco".into(), n));
        }
        let s = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(scoop list 2>$null | Measure-Object).Count",
            ],
        );
        if let Ok(n) = s.trim().parse::<i64>()
            && n > 2
        {
            managers.push(("scoop".into(), n - 2));
        }
        let w = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(winget list 2>$null | Measure-Object).Count",
            ],
        );
        if let Ok(n) = w.trim().parse::<i64>()
            && n > 0
        {
            managers.push(("winget".into(), n));
        }
    }
    let text = if managers.is_empty() {
        "?".into()
    } else {
        managers
            .iter()
            .map(|(n, c)| format!("{c} ({n})"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut f = std::collections::BTreeMap::new();
    f.insert("text".into(), text.clone());
    f.insert(
        "count".into(),
        managers.iter().map(|(_, c)| *c).sum::<i64>().to_string(),
    );
    f.insert(
        "managers".into(),
        managers
            .iter()
            .map(|(n, _)| n.clone())
            .collect::<Vec<_>>()
            .join(","),
    );
    Value::Info { text, fields: f }
}
fn processes() -> String {
    if cfg!(target_os = "linux")
        && let Ok(rd) = fs::read_dir("/proc")
    {
        let n = rd
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_string_lossy()
                    .chars()
                    .all(|c| c.is_ascii_digit())
            })
            .count();
        return n.to_string();
    }
    if cfg!(target_os = "macos") {
        let o = cmd("sh", &["-c", "ps -A | wc -l"]);
        if let Ok(n) = o.trim().parse::<i64>() {
            return (n - 1).max(0).to_string();
        }
    }
    if cfg!(target_os = "windows") {
        let o = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(Get-Process | Measure-Object).Count",
            ],
        );
        if !o.is_empty() {
            return o;
        }
    }
    "?".into()
}
fn init() -> String {
    if cfg!(target_os = "linux") {
        let c = read("/proc/1/comm").trim().to_string();
        if !c.is_empty() {
            return c;
        }
        let cmdline = read("/proc/1/cmdline").replace('\0', " ");
        let first = cmdline.split_whitespace().next().unwrap_or("?");
        return Path::new(first)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or("?".into());
    }
    if cfg!(target_os = "macos") {
        return "launchd".into();
    }
    if cfg!(target_os = "windows") {
        return "services.exe".into();
    }
    "?".into()
}
fn locale() -> String {
    std::env::var("LANG")
        .or_else(|_| std::env::var("LC_ALL"))
        .or_else(|_| std::env::var("LC_CTYPE"))
        .unwrap_or_else(|_| {
            if cfg!(target_os = "windows") {
                cmd(
                    "powershell",
                    &["-NoProfile", "-Command", "(Get-Culture).Name"],
                )
            } else {
                "?".into()
            }
        })
}
fn timezone() -> String {
    if let Ok(tz) = std::env::var("TZ")
        && !tz.is_empty()
    {
        return tz;
    }
    if cfg!(unix) {
        if let Ok(p) = fs::read_link("/etc/localtime") {
            let s = p.to_string_lossy().to_string();
            if let Some(i) = s.find("zoneinfo/") {
                return s[i + 9..].to_string();
            }
            return s;
        }
        let t = read("/etc/timezone").trim().to_string();
        if !t.is_empty() {
            return t;
        }
    }
    if cfg!(target_os = "windows") {
        let o = cmd(
            "powershell",
            &["-NoProfile", "-Command", "(Get-TimeZone).Id"],
        );
        if !o.is_empty() {
            return o;
        }
    }
    "?".into()
}
fn date_now() -> String {
    let out = cmd("date", &["+%Y-%m-%d %H:%M:%S"]);
    if !out.is_empty() {
        return out;
    }
    if cfg!(target_os = "windows") {
        let o = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "Get-Date -Format 'yyyy-MM-dd HH:mm:ss'",
            ],
        );
        if !o.is_empty() {
            return o;
        }
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or("?".into())
}
fn motherboard() -> String {
    if cfg!(target_os = "linux") {
        let v = read("/sys/devices/virtual/dmi/id/board_vendor")
            .trim()
            .to_string();
        let n = read("/sys/devices/virtual/dmi/id/board_name")
            .trim()
            .to_string();
        return format!("{v} {n}").trim().to_string().if_empty("?".into());
    }
    if cfg!(target_os = "windows") {
        let o = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "$b=Get-CimInstance Win32_BaseBoard; \"$($b.Manufacturer) $($b.Product)\"",
            ],
        );
        if !o.trim().is_empty() {
            return o;
        }
    }
    "?".into()
}
fn bios() -> String {
    if cfg!(target_os = "linux") {
        let v = read("/sys/devices/virtual/dmi/id/bios_vendor")
            .trim()
            .to_string();
        let n = read("/sys/devices/virtual/dmi/id/bios_version")
            .trim()
            .to_string();
        return format!("{v} {n}").trim().to_string().if_empty("?".into());
    }
    if cfg!(target_os = "windows") {
        let o = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "$b=Get-CimInstance Win32_BIOS; \"$($b.Manufacturer) $($b.SMBIOSBIOSVersion)\"",
            ],
        );
        if !o.trim().is_empty() {
            return o;
        }
    }
    "?".into()
}
fn audio() -> String {
    if cfg!(target_os = "linux") {
        let out = cmd("pactl", &["info"]);
        for line in out.lines() {
            if let Some(v) = line.strip_prefix("Default Sink:") {
                let t = v.trim();
                if !t.is_empty() {
                    return t.to_string();
                }
            }
        }
    }
    if cfg!(target_os = "macos") {
        let o = cmd(
            "sh",
            &[
                "-c",
                "system_profiler SPAudioDataType 2>/dev/null | awk -F': ' '/Default Output Device: Yes/{found=1} found&&/Name:/{print $2; exit}'",
            ],
        );
        if !o.is_empty() {
            return o;
        }
    }
    if cfg!(target_os = "windows") {
        let o = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(Get-CimInstance Win32_SoundDevice | Select-Object -First 1 -ExpandProperty Name)",
            ],
        );
        if !o.is_empty() {
            return o;
        }
    }
    "?".into()
}
fn bluetooth() -> String {
    if cfg!(target_os = "linux") {
        let out = cmd("bluetoothctl", &["show"]);
        for line in out.lines() {
            let l = line.trim();
            if let Some(v) = l.strip_prefix("Powered:") {
                return v.trim().to_string();
            }
        }
        if Path::new("/sys/class/bluetooth").exists() {
            return "off".into();
        }
    }
    if cfg!(target_os = "macos") {
        let o = cmd(
            "sh",
            &[
                "-c",
                "system_profiler SPBluetoothDataType 2>/dev/null | awk -F': ' '/State:/{print $2; exit}'",
            ],
        );
        if !o.is_empty() {
            return o;
        }
    }
    if cfg!(target_os = "windows") {
        let o = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "(Get-PnpDevice -Class Bluetooth -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Status)",
            ],
        );
        if !o.is_empty() {
            return o;
        }
    }
    "?".into()
}
fn power() -> String {
    if cfg!(target_os = "linux") {
        let g = read("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
            .trim()
            .to_string();
        if !g.is_empty() {
            return g;
        }
    }
    if cfg!(target_os = "macos") {
        let o = cmd("pmset", &["-g", "therm"]);
        if !o.is_empty() {
            return o.lines().next().unwrap_or("?").to_string();
        }
    }
    battery()
}
fn command_field(field: &str) -> String {
    let parts: Vec<&str> = field.splitn(3, ':').collect();
    if parts.len() != 3 {
        return "?".into();
    }
    let cmdline = parts[2];
    let out = if cfg!(target_os = "windows") {
        Command::new("cmd").args(["/C", cmdline]).output().ok()
    } else {
        Command::new("sh").args(["-c", cmdline]).output().ok()
    };
    if let Some(o) = out {
        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !s.is_empty() {
            return s.lines().next().unwrap_or("?").to_string();
        }
        let e = String::from_utf8_lossy(&o.stderr).trim().to_string();
        if !e.is_empty() {
            return e.lines().next().unwrap_or("?").to_string();
        }
    }
    "?".into()
}

// ---- deep detectors (top-10) ------------------------------------------------

fn with_fields(v: Value, extra: &[(&str, String)]) -> Value {
    let (text, mut fields) = match v {
        Value::Info { text, fields } => (text, fields),
        Value::Text(s) => {
            let mut m = std::collections::BTreeMap::new();
            m.insert("text".into(), s.clone());
            (s, m)
        }
        Value::Size {
            used,
            total,
            percent,
        } => {
            let t = format!("{used}/{total} GiB ({percent}%)");
            let mut m = std::collections::BTreeMap::new();
            m.insert("text".into(), t.clone());
            m.insert("used".into(), used.to_string());
            m.insert("total".into(), total.to_string());
            m.insert("percent".into(), percent.to_string());
            (t, m)
        }
        Value::None => ("?".into(), std::collections::BTreeMap::new()),
    };
    for (k, val) in extra {
        if !val.trim().is_empty() && val.as_str() != "?" {
            fields.insert(k.to_string(), val.clone());
        }
    }
    fields.insert("text".into(), text.clone());
    Value::Info { text, fields }
}

fn info_kv(text: &str, key: &str) -> String {
    for line in text.lines() {
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case(key)
        {
            return v.trim().to_string();
        }
    }
    String::new()
}
fn unquote(s: &str) -> String {
    s.trim()
        .trim_matches('\'')
        .trim_matches('"')
        .trim()
        .to_string()
}
fn kb_gib(kb: u64) -> String {
    format!("{:.1}", kb as f64 / 1024.0 / 1024.0)
}
fn first_nonempty(vals: &[String]) -> String {
    vals.iter()
        .find(|s| !s.trim().is_empty() && s.as_str() != "?")
        .cloned()
        .unwrap_or_default()
}

// Like `first_nonempty`, but stops evaluating as soon as a value is found.
// This keeps expensive fallbacks such as `gsettings` off the hot path.
macro_rules! first_nonempty_lazy {
    ($($value:expr),+ $(,)?) => {{
        let mut result = String::new();
        $(
            if result.is_empty() {
                let value: String = $value;
                if !value.trim().is_empty() && value != "?" {
                    result = value;
                }
            }
        )+
        result
    }};
}
fn clean_version(s: &str) -> String {
    for tok in s.split_whitespace() {
        let t = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.');
        let first = t.chars().next().unwrap_or(' ');
        if first.is_ascii_digit() && t.chars().any(|c| c == '.') {
            return t.to_string();
        }
    }
    String::new()
}

fn version_from_pacman_desc(desc: &str) -> String {
    let mut lines = desc.lines();
    while let Some(line) = lines.next() {
        if line.trim() != "%VERSION%" {
            continue;
        }
        if let Some(value) = lines.by_ref().next() {
            let value = value.trim();
            if !value.is_empty() {
                return clean_version(value);
            }
        }
    }
    String::new()
}

fn arch_pkg_version(pkg: &str) -> String {
    let Ok(rd) = fs::read_dir("/var/lib/pacman/local") else {
        return String::new();
    };
    let pkg = pkg.to_ascii_lowercase();
    let prefix = format!("{pkg}-");
    let mut fallback = String::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        if name != pkg && !name.starts_with(&prefix) {
            continue;
        }
        let version = version_from_pacman_desc(&read(e.path().join("desc")));
        if name == pkg {
            return version;
        }
        if fallback.is_empty() {
            fallback = version;
        }
    }
    fallback
}

fn desktop_version(pkg: &str, prog: &str, args: &[&str]) -> String {
    let version = arch_pkg_version(pkg);
    if version.is_empty() && has_program(prog) {
        clean_version(&cmd(prog, args))
    } else {
        version
    }
}

fn cpu_temp_linux() -> String {
    for dir in ["/sys/class/thermal", "/sys/class/hwmon"] {
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                if dir.ends_with("thermal") {
                    // The thermal directory also contains cooling devices,
                    // which have no `temp` file; skip them without a failed
                    // open for every entry.
                    if !e.file_name().to_string_lossy().starts_with("thermal_zone") {
                        continue;
                    }
                    let t = read(e.path().join("temp")).trim().to_string();
                    if let Ok(v) = t.parse::<f64>() {
                        if v > 1000.0 {
                            return format!("{:.1}", v / 1000.0);
                        }
                        if (1.0..200.0).contains(&v) {
                            return format!("{v:.1}");
                        }
                    }
                } else {
                    for n in 1..=8 {
                        let t = read(e.path().join(format!("temp{n}_input")))
                            .trim()
                            .to_string();
                        if let Ok(v) = t.parse::<f64>()
                            && v > 0.0
                            && v < 200.0
                        {
                            return format!("{v:.1}");
                        }
                    }
                }
            }
        }
    }
    String::new()
}

fn deep_cpu() -> Value {
    let base = info_cpu();
    let mut extra: Vec<(&str, String)> = vec![];
    // Extras are only exposed through JSON or `{field}` templates.
    if fields_needed() {
        if cfg!(target_os = "linux") {
            let s = read("/proc/cpuinfo");
            for (src, dst) in [
                ("vendor_id", "vendor"),
                ("cpu family", "family"),
                ("model", "model"),
                ("stepping", "stepping"),
                ("cache size", "cache"),
            ] {
                let v = info_kv(&s, src);
                if !v.is_empty() {
                    extra.push((dst, v));
                }
            }
            let mut ids = std::collections::BTreeSet::new();
            for line in s.lines() {
                if let Some((k, v)) = line.split_once(':')
                    && k.trim() == "core id"
                    && let Ok(n) = v.trim().parse::<u32>()
                {
                    ids.insert(n);
                }
            }
            if !ids.is_empty() {
                extra.push(("physical_cores", ids.len().to_string()));
            }
            let maxf = read("/sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq")
                .trim()
                .parse::<f64>()
                .unwrap_or(0.0)
                / 1_000_000.0;
            if maxf > 0.0 {
                extra.push(("freq_max_ghz", format!("{maxf:.2}")));
            }
            let load = read("/proc/loadavg")
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_string();
            if !load.is_empty() {
                extra.push(("load", load));
            }
            let temp = cpu_temp_linux();
            if !temp.is_empty() {
                extra.push(("temp_c", temp));
            }
        }
        if cfg!(target_os = "macos") {
            let out = cmd(
                "sysctl",
                &[
                    "-n",
                    "machdep.cpu.vendor",
                    "hw.model",
                    "hw.l1dcachesize",
                    "hw.l2cachesize",
                    "hw.l3cachesize",
                    "machdep.cpu.features",
                ],
            );
            let lines: Vec<&str> = out.lines().collect();
            if let Some(v) = lines.first() {
                extra.push(("vendor", v.to_string()));
            }
            if let Some(v) = lines.get(1) {
                extra.push(("model", v.to_string()));
            }
            if let Some(v) = lines.get(2) {
                extra.push(("l1_cache", v.to_string()));
            }
            if let Some(v) = lines.get(3) {
                extra.push(("l2_cache", v.to_string()));
            }
            if let Some(v) = lines.get(4) {
                extra.push(("l3_cache", v.to_string()));
            }
            if let Some(v) = lines.get(5) {
                extra.push(("features", v.chars().take(120).collect()));
            }
        }
        if cfg!(target_os = "windows") {
            let out = cmd(
                "powershell",
                &[
                    "-NoProfile",
                    "-Command",
                    "$p=gcim Win32_Processor|select -First 1; \"$($p.Manufacturer)|$($p.NumberOfCores)|$($p.L3CacheSize)|$($p.MaxClockSpeed)\"",
                ],
            );
            let p: Vec<&str> = out.split('|').collect();
            if let Some(v) = p.first() {
                extra.push(("vendor", v.to_string()));
            }
            if let Some(v) = p.get(1) {
                extra.push(("physical_cores", v.to_string()));
            }
            if let Some(v) = p.get(2)
                && *v != "0"
            {
                extra.push(("cache_kb", v.to_string()));
            }
            if let Some(v) = p.get(3)
                && let Ok(mhz) = v.trim().parse::<f64>()
                && mhz > 0.0
            {
                extra.push(("freq_ghz", format!("{:.2}", mhz / 1000.0)));
            }
        }
    }
    with_fields(base, &extra)
}

fn gpu_kind(name: &str, driver: &str) -> &'static str {
    let s = format!("{name} {driver}").to_lowercase();
    if s.contains("nvidia")
        || s.contains("geforce")
        || s.contains("quadro")
        || s.contains("radeon")
        || s.contains("rx 5")
        || s.contains("rx 6")
        || s.contains("arc ")
    {
        return "discrete";
    }
    if s.contains("intel")
        || s.contains("uhd")
        || s.contains("hd graphics")
        || s.contains("iris")
        || s.contains("vega 8")
        || s.contains("vega 11")
        || s.contains("i915")
    {
        return "integrated";
    }
    "unknown"
}

fn deep_gpu() -> Value {
    let base = info_gpu();
    let mut extra: Vec<(&str, String)> = vec![];
    if cfg!(target_os = "linux") {
        let mut nvidia_gpu = false;
        if let Ok(rd) = fs::read_dir("/sys/class/drm") {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if !n.starts_with("card") || n.contains('-') {
                    continue;
                }
                let dev = e.path().join("device");
                let vendor = read(dev.join("vendor")).trim().to_string();
                let device = read(dev.join("device")).trim().to_string();
                if vendor.is_empty() || device.is_empty() {
                    continue;
                }
                let driver = fs::read_link(dev.join("driver"))
                    .ok()
                    .and_then(|p| p.file_name().map(|x| x.to_string_lossy().to_string()))
                    .unwrap_or_default();
                nvidia_gpu = nvidia_gpu
                    || driver == "nvidia"
                    || vendor.trim_start_matches("0x").eq_ignore_ascii_case("10de");
                // `base` already resolved the PCI name; do not scan pci.ids twice.
                let text = value_text(&base);
                extra.push(("vendor_id", trim_pci(&vendor)));
                extra.push(("device_id", trim_pci(&device)));
                extra.push(("type", gpu_kind(&text, &driver).to_string()));
                if !driver.is_empty() {
                    extra.push(("driver", driver));
                }
                let vram = read(dev.join("mem_info_vram_total"))
                    .trim()
                    .parse::<u64>()
                    .unwrap_or(0)
                    / 1024
                    / 1024;
                if vram > 0 {
                    extra.push(("vram_mb", vram.to_string()));
                }
                if read(dev.join("boot_vga")).trim() == "1" {
                    extra.push(("primary", "yes".into()));
                }
                break;
            }
        }
        if nvidia_gpu && has_program("nvidia-smi") && extra.iter().all(|(k, _)| *k != "vram_mb") {
            let v = cmd(
                "nvidia-smi",
                &["--query-gpu=memory.total", "--format=csv,noheader,nounits"],
            );
            if let Some(n) = v.lines().next() {
                let n = n.trim();
                if n.parse::<u64>().unwrap_or(0) > 0 {
                    extra.push(("vram_mb", n.to_string()));
                }
            }
        }
    }
    if cfg!(target_os = "macos") {
        let out = cmd("system_profiler", &["SPDisplaysDataType"]);
        for line in out.lines() {
            let t = line.trim();
            if let Some(v) = t.strip_prefix("VRAM:") {
                extra.push(("vram", v.trim().to_string()));
            }
            if let Some(v) = t.strip_prefix("Vendor:") {
                extra.push(("vendor", v.trim().to_string()));
            }
            if let Some(v) = t.strip_prefix("Device ID:") {
                extra.push(("device_id", v.trim().to_string()));
            }
            if let Some(v) = t.strip_prefix("Metal Support:") {
                extra.push(("metal", v.trim().to_string()));
            }
        }
        let name = value_text(&base);
        extra.push(("type", gpu_kind(&name, "").to_string()));
    }
    if cfg!(target_os = "windows") {
        let out = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "$g=gcim Win32_VideoController|select -First 1; \"$($g.Name)|$($g.DriverVersion)|$([math]::Round($g.AdapterRAM/1MB))|$($g.VideoProcessor)\"",
            ],
        );
        let p: Vec<&str> = out.split('|').collect();
        if let Some(v) = p.get(1) {
            extra.push(("driver", v.to_string()));
        }
        if let Some(v) = p.get(2)
            && *v != "0"
        {
            extra.push(("vram_mb", v.to_string()));
        }
        if let Some(v) = p.get(3) {
            extra.push(("processor", v.to_string()));
        }
        let name = value_text(&base);
        extra.push(("type", gpu_kind(&name, "").to_string()));
    }
    with_fields(base, &extra)
}
fn trim_pci(s: &str) -> String {
    s.trim().trim_start_matches("0x").to_string()
}

fn deep_ram() -> Value {
    let base = ram();
    let mut extra: Vec<(&str, String)> = vec![];
    // Extras are only exposed through JSON or `{field}` templates.
    if fields_needed() {
        if cfg!(target_os = "linux") {
            let m = meminfo_kb();
            for (k, dst) in [
                ("MemFree", "free"),
                ("Buffers", "buffers"),
                ("Cached", "cached"),
                ("SReclaimable", "reclaimable"),
                ("SwapTotal", "swap_total"),
                ("SwapFree", "swap_free"),
                ("Committed_AS", "committed"),
            ] {
                if let Some(v) = m.get(k) {
                    extra.push((dst, format!("{:.1}", *v as f64 / 1024.0 / 1024.0)));
                }
            }
            if let Some(v) = m.get("MemTotal") {
                extra.push(("total", format!("{:.1}", *v as f64 / 1024.0 / 1024.0)));
            }
        }
        if cfg!(target_os = "macos") {
            let vm = cmd("vm_stat", &[]);
            for (k, dst) in [
                ("Pages free", "free_pages"),
                ("Pages inactive", "inactive_pages"),
                ("Pages speculative", "speculative_pages"),
            ] {
                let v = info_kv(&vm, k);
                if !v.is_empty() {
                    extra.push((dst, v));
                }
            }
            let total = cmd("sysctl", &["-n", "hw.memsize"])
                .trim()
                .parse::<u64>()
                .unwrap_or(0)
                / 1024;
            if total > 0 {
                extra.push(("total", kb_gib(total)));
            }
            let sw = cmd("sysctl", &["-n", "vm.swapusage"]);
            if !sw.is_empty() {
                extra.push(("swap", sw));
            }
        }
        if cfg!(target_os = "windows") {
            let out = cmd(
                "powershell",
                &[
                    "-NoProfile",
                    "-Command",
                    "$m=gcim Win32_PhysicalMemory; \"$($m.Count)|$(($m|measure-object -Property Speed -Maximum).Maximum)\"",
                ],
            );
            let p: Vec<&str> = out.split('|').collect();
            if let Some(v) = p.first() {
                extra.push(("modules", v.to_string()));
            }
            if let Some(v) = p.get(1)
                && *v != "0"
            {
                extra.push(("speed_mhz", v.to_string()));
            }
        }
    }
    with_fields(base, &extra)
}

fn fs_for_mount(mount: &str) -> (String, String) {
    let mounts = read("/proc/self/mountinfo");
    for line in mounts.lines() {
        let p: Vec<&str> = line.split_whitespace().collect();
        if p.len() >= 7 && unescape_mount(p[4]) == mount {
            let sep = p
                .iter()
                .position(|x| *x == "-")
                .unwrap_or(p.len().saturating_sub(7));
            let fstype = p.get(sep + 1).copied().unwrap_or("").to_string();
            let opts = p.get(5).copied().unwrap_or("").to_string();
            return (fstype, opts);
        }
    }
    (String::new(), String::new())
}
fn unescape_mount(s: &str) -> String {
    s.replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
        .replace("\\134", "\\")
}

fn deep_disk_path(path: &str) -> Value {
    let base = disk_path(path);
    let mut extra = vec![("mount", path.to_string())];
    // Extras are only exposed through JSON or `{field}` templates.
    if fields_needed() {
        if cfg!(target_os = "linux") {
            let (fstype, opts) = fs_for_mount(path);
            if !fstype.is_empty() {
                extra.push(("fs", fstype));
            }
            if !opts.is_empty() {
                extra.push((
                    "options",
                    opts.split(',').take(8).collect::<Vec<_>>().join(","),
                ));
                if opts.split(',').any(|x| x == "ro") {
                    extra.push(("read_only", "yes".into()));
                }
            }
            let mounts = read("/proc/mounts");
            for line in mounts.lines() {
                let p: Vec<&str> = line.split_whitespace().collect();
                if p.len() >= 3 && p[1] == path {
                    extra.push(("source", p[0].to_string()));
                    break;
                }
            }
        }
        if cfg!(target_os = "macos") {
            let out = cmd("df", &["-Tk", path]);
            let lines: Vec<&str> = out.lines().collect();
            if let Some(p) = lines.get(1) {
                let v: Vec<&str> = p.split_whitespace().collect();
                if let Some(f) = v.get(6) {
                    extra.push(("fs", f.to_string()));
                }
            }
        }
        if cfg!(target_os = "windows") {
            let drive = path.chars().next().unwrap_or('C');
            let out = cmd(
                "powershell",
                &[
                    "-NoProfile",
                    "-Command",
                    &format!(
                        "$d=Get-PSDrive -Name {drive}; $v=Get-Volume -DriveLetter {drive}; \"$($v.FileSystem)|$($v.FileSystemLabel)|$($v.DriveType)\""
                    ),
                ],
            );
            let p: Vec<&str> = out.split('|').collect();
            if let Some(v) = p.first() {
                extra.push(("fs", v.to_string()));
            }
            if let Some(v) = p.get(1) {
                extra.push(("label", v.to_string()));
            }
            if let Some(v) = p.get(2) {
                extra.push(("type", v.to_string()));
            }
        }
    }
    with_fields(base, &extra)
}

fn info_disks() -> Value {
    let text = disks();
    let mut extra = vec![];
    if cfg!(target_os = "linux") {
        let mounts = read("/proc/self/mountinfo");
        let mut count = 0usize;
        let mut list = vec![];
        for line in mounts.lines() {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() < 7 {
                continue;
            }
            let mp = unescape_mount(p[4]);
            let sep = p
                .iter()
                .position(|x| *x == "-")
                .unwrap_or(p.len().saturating_sub(7));
            let fs = p.get(sep + 1).copied().unwrap_or("");
            let src = p.get(sep + 2).copied().unwrap_or("");
            if matches!(
                fs,
                "tmpfs"
                    | "devtmpfs"
                    | "squashfs"
                    | "overlay"
                    | "proc"
                    | "sysfs"
                    | "cgroup2"
                    | "efivarfs"
                    | "debugfs"
                    | "tracefs"
            ) {
                continue;
            }
            if !src.starts_with('/') {
                continue;
            }
            count += 1;
            if list.len() < 8 {
                list.push(format!("{mp} ({fs})"));
            }
        }
        extra.push(("count", count.to_string()));
        extra.push(("mounts", list.join(", ")));
    }
    with_fields(info_simple("disks", text), &extra)
}

fn deep_display() -> Value {
    let xr = display_info();
    let base = info_display_from_xrandr(xr.as_ref());
    let mut extra = vec![];
    if cfg!(target_os = "linux")
        && let Some(x) = xr
    {
        if !x.refresh.is_empty() {
            extra.push(("refresh_hz", x.refresh));
        }
        if !x.scale.is_empty() {
            extra.push(("scale", x.scale));
        }
        if !x.primary.is_empty() {
            extra.push(("primary", x.primary));
        }
    }
    if cfg!(target_os = "macos") {
        let out = cmd("system_profiler", &["SPDisplaysDataType"]);
        for line in out.lines() {
            let t = line.trim();
            if let Some(v) = t.strip_prefix("UI Looks Like:") {
                extra.push(("ui_resolution", v.trim().to_string()));
            }
            if t.starts_with("Main Display: Yes") {
                extra.push(("primary", "yes".into()));
            }
        }
    }
    if cfg!(target_os = "windows") {
        let out = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "$d=Get-CimInstance Win32_VideoController|select -First 1; \"$($d.CurrentRefreshRate)|$($d.Name)\"",
            ],
        );
        let vals: Vec<&str> = out.split('|').collect();
        if let Some(v) = vals.first()
            && *v != "0"
        {
            extra.push(("refresh_hz", v.to_string()));
        }
        if let Some(v) = vals.get(1) {
            extra.push(("device", v.to_string()));
        }
    }
    with_fields(base, &extra)
}

fn hex_gateway(s: &str) -> String {
    let t = s.trim();
    if t.len() != 8 || !t.chars().all(|c| c.is_ascii_hexdigit()) {
        return t.to_string();
    }
    let mut bytes = [0u8; 4];
    for (i, chunk) in t.as_bytes().chunks(2).enumerate() {
        let h = std::str::from_utf8(chunk).unwrap_or("00");
        bytes[3 - i] = u8::from_str_radix(h, 16).unwrap_or(0);
    }
    format!("{}.{}.{}.{}", bytes[0], bytes[1], bytes[2], bytes[3])
}

fn deep_network() -> Value {
    let base = info_simple("network", network());
    let iface = default_iface().unwrap_or_default();
    let mut extra = vec![];
    if !iface.is_empty() {
        extra.push(("interface", iface.clone()));
    }
    let ip = local_ip();
    if ip != "?" {
        extra.push(("ip", ip));
    }
    if cfg!(target_os = "linux") && !iface.is_empty() {
        let basep = Path::new("/sys/class/net").join(&iface);
        let mac = read(basep.join("address")).trim().to_string();
        if !mac.is_empty() {
            extra.push(("mac", mac));
        }
        let speed = read(basep.join("speed")).trim().to_string();
        if !speed.is_empty() && speed != "-1" {
            extra.push(("speed_mbps", speed));
        }
        let rx = read(basep.join("statistics/rx_bytes"))
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        let tx = read(basep.join("statistics/tx_bytes"))
            .trim()
            .parse::<u64>()
            .unwrap_or(0);
        if rx > 0 {
            extra.push(("rx_bytes", rx.to_string()));
        }
        if tx > 0 {
            extra.push(("tx_bytes", tx.to_string()));
        }
        for line in read("/proc/net/route").lines().skip(1) {
            let p: Vec<&str> = line.split_whitespace().collect();
            if p.len() >= 3 && p[0] == iface && p[1] == "00000000" {
                extra.push(("gateway", hex_gateway(p[2])));
                break;
            }
        }
        let dns = read("/etc/resolv.conf")
            .lines()
            .find_map(|l| l.strip_prefix("nameserver").map(|x| x.trim().to_string()))
            .unwrap_or_default();
        if !dns.is_empty() {
            extra.push(("dns", dns));
        }
    }
    if cfg!(target_os = "macos") && !iface.is_empty() {
        let out = cmd("ifconfig", &[&iface]);
        for line in out.lines() {
            let t = line.trim();
            if let Some(v) = t.strip_prefix("ether ") {
                extra.push(("mac", v.to_string()));
            }
        }
        let gw = cmd(
            "sh",
            &[
                "-c",
                "route -n get default 2>/dev/null | awk '/gateway:/{print $2; exit}'",
            ],
        );
        if !gw.is_empty() {
            extra.push(("gateway", gw));
        }
    }
    if cfg!(target_os = "windows") {
        let out = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "$a=Get-NetAdapter|where Status -eq 'Up'|select -First 1; $i=Get-NetIPConfiguration -InterfaceIndex $a.ifIndex; \"$($a.Name)|$($a.MacAddress)|$($a.LinkSpeed)|$($i.IPv4DefaultGateway.NextHop)|$($i.DNSServer.DNSServer -join ',')\"",
            ],
        );
        let p: Vec<&str> = out.split('|').collect();
        if let Some(v) = p.first() {
            extra.push(("interface", v.to_string()));
        }
        if let Some(v) = p.get(1) {
            extra.push(("mac", v.to_string()));
        }
        if let Some(v) = p.get(2) {
            extra.push(("speed", v.to_string()));
        }
        if let Some(v) = p.get(3) {
            extra.push(("gateway", v.to_string()));
        }
        if let Some(v) = p.get(4) {
            extra.push(("dns", v.to_string()));
        }
    }
    with_fields(base, &extra)
}

fn deep_battery() -> Value {
    let base = info_simple("battery", battery());
    let mut extra = vec![];
    if cfg!(target_os = "linux")
        && let Ok(rd) = fs::read_dir("/sys/class/power_supply")
    {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if !n.starts_with("BAT") {
                continue;
            }
            let p = e.path();
            let cap = read(p.join("capacity")).trim().to_string();
            let status = read(p.join("status")).trim().to_string();
            let full = read(p.join("energy_full"))
                .trim()
                .parse::<f64>()
                .unwrap_or(0.0);
            let design = read(p.join("energy_full_design"))
                .trim()
                .parse::<f64>()
                .unwrap_or(0.0);
            let now = read(p.join("energy_now"))
                .trim()
                .parse::<f64>()
                .unwrap_or(0.0);
            let cycles = read(p.join("cycle_count")).trim().to_string();
            let tte = read(p.join("time_to_empty_now"))
                .trim()
                .parse::<f64>()
                .unwrap_or(0.0)
                / 60.0;
            let voltage = read(p.join("voltage_now"))
                .trim()
                .parse::<f64>()
                .unwrap_or(0.0)
                / 1_000_000.0;
            if !cap.is_empty() {
                extra.push(("percent", cap));
            }
            if !status.is_empty() {
                extra.push(("status", status));
            }
            if full > 0.0 {
                extra.push(("energy_full_wh", format!("{:.1}", full / 1_000_000.0)));
            }
            if now > 0.0 {
                extra.push(("energy_now_wh", format!("{:.1}", now / 1_000_000.0)));
            }
            if design > 0.0 && full > 0.0 {
                extra.push(("health", format!("{:.0}", full / design * 100.0)));
            }
            if !cycles.is_empty() {
                extra.push(("cycles", cycles));
            }
            if tte > 0.0 {
                extra.push(("time_to_empty_min", format!("{:.0}", tte)));
            }
            if voltage > 0.0 {
                extra.push(("voltage", format!("{voltage:.2}")));
            }
            break;
        }
    }
    if cfg!(target_os = "macos") {
        let out = cmd("ioreg", &["-r", "-c", "AppleSmartBattery", "-d1"]);
        for (key, dst) in [
            ("CycleCount", "cycles"),
            ("DesignCapacity", "design_mah"),
            ("MaxCapacity", "full_mah"),
            ("CurrentCapacity", "now_mah"),
            ("TimeToEmpty", "time_to_empty_min"),
        ] {
            let v = out
                .lines()
                .find_map(|l| {
                    let t = l.trim();
                    let prefix = format!("\"{key}\" = ");
                    t.strip_prefix(&prefix)
                        .map(|x| x.trim_end_matches(',').trim().to_string())
                })
                .unwrap_or_default();
            if !v.is_empty() {
                extra.push((dst, v));
            }
        }
    }
    if cfg!(target_os = "windows") {
        let out = cmd(
            "powershell",
            &[
                "-NoProfile",
                "-Command",
                "$b=gcim Win32_Battery|select -First 1; \"$($b.EstimatedChargeRemaining)|$($b.BatteryStatus)|$($b.DesignCapacity)|$($b.FullChargeCapacity)|$($b.CycleCount)\"",
            ],
        );
        let p: Vec<&str> = out.split('|').collect();
        if let Some(v) = p.first() {
            extra.push(("percent", v.to_string()));
        }
        if let Some(v) = p.get(1) {
            extra.push(("status_code", v.to_string()));
        }
        if let Some(v) = p.get(2)
            && *v != "0"
        {
            extra.push(("design_mwh", v.to_string()));
        }
        if let Some(v) = p.get(3)
            && *v != "0"
        {
            extra.push(("full_mwh", v.to_string()));
        }
        if let Some(v) = p.get(4)
            && *v != "0"
        {
            extra.push(("cycles", v.to_string()));
        }
    }
    with_fields(base, &extra)
}

fn deep_de() -> Value {
    let desktop = de();
    let base = info_simple("de", desktop.clone());
    let mut extra = vec![];
    let session = first_nonempty(&[
        std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
        std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
    ]);
    if !session.is_empty() {
        extra.push(("session", session));
    }
    let d = desktop.to_lowercase();
    let version = if d.contains("gnome") {
        desktop_version("gnome-shell", "gnome-shell", &["--version"])
    } else if d.contains("kde") || d.contains("plasma") {
        desktop_version("plasma-workspace", "plasmashell", &["--version"])
    } else if d.contains("xfce") {
        desktop_version("xfce4-session", "xfce4-session", &["--version"])
    } else {
        String::new()
    };
    if !version.is_empty() {
        extra.push(("version", version));
    }
    with_fields(base, &extra)
}

fn deep_wm() -> Value {
    let base = info_simple("wm", wm());
    let mut extra = vec![];
    if cfg!(target_os = "linux") {
        if std::env::var("WAYLAND_DISPLAY")
            .map(|s| !s.is_empty())
            .unwrap_or(false)
        {
            extra.push(("protocol", "wayland".into()));
        } else if std::env::var("DISPLAY")
            .map(|s| !s.is_empty())
            .unwrap_or(false)
        {
            extra.push(("protocol", "x11".into()));
        }
        let out = cmd("wmctrl", &["-m"]);
        for line in out.lines() {
            if let Some(v) = line.strip_prefix("Name:") {
                extra.push(("detected", v.trim().to_string()));
            }
        }
    }
    if cfg!(target_os = "macos") {
        extra.push(("protocol", "quartz".into()));
    }
    if cfg!(target_os = "windows") {
        extra.push(("protocol", "dwm".into()));
    }
    with_fields(base, &extra)
}

fn config_home_path(rel: &str) -> std::path::PathBuf {
    crate::config::dirs_home().join(".config").join(rel)
}
fn ini_value(paths: &[&str], key: &str) -> String {
    for rel in paths {
        let p = config_home_path(rel);
        if let Ok(s) = fs::read_to_string(p) {
            for line in s.lines() {
                if let Some((k, v)) = line.split_once('=')
                    && k.trim().eq_ignore_ascii_case(key)
                {
                    let v = v.split('#').next().unwrap_or(v).trim().to_string();
                    if !v.is_empty() {
                        return v;
                    }
                }
            }
        }
    }
    String::new()
}
fn gsettings(schema: &str, key: &str) -> String {
    if !has_program("gsettings") {
        return String::new();
    }
    let out = cmd("gsettings", &["get", schema, key]);
    unquote(&out)
}

fn gtk_theme_name() -> String {
    first_nonempty_lazy!(
        std::env::var("GTK_THEME").unwrap_or_default(),
        ini_value(
            &["gtk-3.0/settings.ini", "gtk-4.0/settings.ini"],
            "gtk-theme-name",
        ),
        gsettings("org.gnome.desktop.interface", "gtk-theme"),
    )
}
fn icon_theme_name() -> String {
    first_nonempty_lazy!(
        std::env::var("ICON_THEME").unwrap_or_default(),
        ini_value(
            &["gtk-3.0/settings.ini", "gtk-4.0/settings.ini"],
            "gtk-icon-theme-name",
        ),
        gsettings("org.gnome.desktop.interface", "icon-theme"),
    )
}
fn cursor_theme_name() -> String {
    first_nonempty_lazy!(
        std::env::var("XCURSOR_THEME").unwrap_or_default(),
        ini_value(
            &["gtk-3.0/settings.ini", "gtk-4.0/settings.ini"],
            "gtk-cursor-theme-name",
        ),
        gsettings("org.gnome.desktop.interface", "cursor-theme"),
    )
}
fn font_name() -> String {
    first_nonempty_lazy!(
        ini_value(
            &["gtk-3.0/settings.ini", "gtk-4.0/settings.ini"],
            "gtk-font-name",
        ),
        gsettings("org.gnome.desktop.interface", "font-name"),
        ini_value(&["qt5ct/qt5ct.conf", "qt6ct/qt6ct.conf"], "font"),
    )
}
fn wm_theme_name() -> String {
    let kde = ini_value(&["kdeglobals"], "Theme");
    let xfce = {
        let p = config_home_path("xfce4/xfconf/xfce-perchannel-xml/xfwm4.xml");
        let s = fs::read_to_string(p).unwrap_or_default();
        s.lines()
            .find_map(|l| {
                if l.contains("name=\"theme\"") {
                    l.split("value=\"")
                        .nth(1)
                        .and_then(|x| x.split('"').next())
                        .map(|x| x.to_string())
                } else {
                    None
                }
            })
            .unwrap_or_default()
    };
    first_nonempty_lazy!(
        std::env::var("GTK_THEME").unwrap_or_default(),
        kde,
        xfce,
        gsettings("org.gnome.desktop.wm.preferences", "theme"),
        gtk_theme_name(),
    )
}

fn info_theme() -> Value {
    let name = gtk_theme_name();
    let mut f = std::collections::BTreeMap::new();
    let text = if name.is_empty() {
        "?".into()
    } else {
        name.clone()
    };
    f.insert("text".into(), text.clone());
    f.insert("gtk".into(), text.clone());
    if !name.is_empty() {
        f.insert("name".into(), name.clone());
    }
    let explicit = first_nonempty_lazy!(
        std::env::var("GTK_THEME").unwrap_or_default(),
        ini_value(
            &["gtk-3.0/settings.ini"],
            "gtk-application-prefer-dark-theme",
        ),
        gsettings("org.gnome.desktop.interface", "color-scheme"),
    );
    let combined = format!("{explicit} {name}").to_lowercase();
    let variant =
        if combined.contains("dark") || combined.contains("black") || combined.contains("true") {
            "dark"
        } else {
            "light"
        };
    f.insert("variant".into(), variant.to_string());
    Value::Info { text, fields: f }
}
fn info_icons() -> Value {
    info_simple("icons", icon_theme_name())
}
fn info_cursor() -> Value {
    info_simple("cursor", cursor_theme_name())
}
fn info_font() -> Value {
    info_simple("font", font_name())
}
fn info_wm_theme() -> Value {
    info_simple("theme", wm_theme_name())
}

fn terminal_font_name() -> String {
    first_nonempty_lazy!(
        std::env::var("TERMINAL_FONT").unwrap_or_default(),
        ini_value(&["gnome-terminal/../gnome-terminal/settings.ini"], "font"),
        gsettings(
            "org.gnome.Terminal.Legacy.Profile:/org/gnome/terminal/legacy/profiles:/:default/",
            "font",
        ),
        ini_value(&["konsole/konsole.conf"], "Font"),
    )
}
fn deep_terminal() -> Value {
    let base = info_terminal();
    let mut extra = vec![];
    let font = terminal_font_name();
    if !font.is_empty() {
        extra.push(("font", font));
    }
    with_fields(base, &extra)
}

#[cfg(test)]
mod deep_tests {
    use super::*;
    use std::cell::Cell;
    #[test]
    fn with_fields_keeps_text_and_adds_fields() {
        let v = Value::Text("base".into());
        let out = with_fields(
            v,
            &[
                ("name", "Intel".into()),
                ("bad", "?".into()),
                ("", String::new()),
            ],
        );
        assert_eq!(value_text(&out), "base");
        assert_eq!(value_field(&out, "name").as_deref(), Some("Intel"));
        assert_eq!(value_field(&out, "bad"), None);
    }
    #[test]
    fn info_kv_parses_colon_pairs() {
        let s = "vendor_id\t: GenuineIntel\ncache size\t: 8192 KB\n";
        assert_eq!(info_kv(s, "vendor_id"), "GenuineIntel");
        assert_eq!(info_kv(s, "cache size"), "8192 KB");
    }
    #[test]
    fn hex_gateway_converts_little_endian() {
        assert_eq!(hex_gateway("0101A8C0"), "192.168.1.1");
        assert_eq!(hex_gateway("bad"), "bad");
    }
    #[test]
    fn clean_version_picks_semver() {
        let s = "xfce4-session 4.20.4 (Xfce 4.20)\nCopyright (c) 2003-2026 <https://example.org>.";
        assert_eq!(clean_version(s), "4.20.4");
    }
    #[test]
    fn pacman_desc_version_is_read_without_spawning() {
        let desc = "%NAME%\nxfce4-session\n\n%VERSION%\n4.20.4-1\n\n%BASE%\nxfce4-session\n";
        assert_eq!(version_from_pacman_desc(desc), "4.20.4-1");
        assert_eq!(version_from_pacman_desc("%NAME%\nxfce4-session\n"), "");
    }
    #[test]
    fn lazy_first_nonempty_skips_later_calls() {
        let calls = Cell::new(0);
        let value = first_nonempty_lazy!(String::new(), "fallback".to_string(), {
            calls.set(calls.get() + 1);
            "never".to_string()
        },);
        assert_eq!(value, "fallback");
        assert_eq!(calls.get(), 0);
    }
    #[test]
    fn xrandr_parsers_handle_markers() {
        let out = "Screen 0: minimum 320 x 200, current 1366 x 768\n\
                   eDP-1 connected 1366x768+0+0 (normal left inverted right x axis y axis)\n\
                   1366x768      60.03*+\n\
                   1280x720      60.00\n\
                   \tTransform:  1.000000 0.000000 0.000000\n";
        let x = parse_xrandr(out);
        assert_eq!(x.resolutions, vec!["1366x768"]);
        assert_eq!(x.refresh, "60.03");
        assert_eq!(x.scale, "1.00");
        assert_eq!(x.primary, "eDP-1");
        let out2 = "eDP-1 connected primary 1920x1080+0+0\n   1920x1080 144.00* \n";
        let x2 = parse_xrandr(out2);
        assert_eq!(x2.primary, "eDP-1");
        assert_eq!(x2.refresh, "144.00");
        let verbose = "eDP-1 connected 1366x768+0+0 (0x47) normal\n\
                       \tTransform:  1.000000 0.000000 0.000000\n\
                       1366x768 (0x47) 78.000MHz +HSync -VSync *current +preferred\n\
                       \th: width 1366 start 1414 end 1446 total 1612 clock 48.39KHz\n\
                       \tv: height 768 start 770 end 775 total 806 clock 60.03Hz\n";
        let x3 = parse_xrandr(verbose);
        assert_eq!(x3.resolutions, vec!["1366x768"]);
        assert_eq!(x3.refresh, "60.03");
        assert_eq!(x3.scale, "1.00");
    }
    #[test]
    fn edid_refresh_matches_requested_mode() {
        let mut edid = vec![0u8; 128];
        // 640x480 @ ~60 Hz: pixel clock 1952 * 10 kHz, totals 656 x 496.
        let d = &mut edid[54..72];
        d[0] = 0xa0;
        d[1] = 0x07;
        d[2] = 0x80;
        d[3] = 0x10;
        d[4] = 0x20;
        d[5] = 0xe0;
        d[6] = 0x10;
        d[7] = 0x10;
        assert_eq!(parse_edid_refresh(&edid, "640x480"), "59.99");
        assert_eq!(parse_edid_refresh(&edid, "1920x1080"), "59.99");
        assert_eq!(parse_edid_refresh(&[], "640x480"), "");
    }
    #[test]
    fn gpu_kind_heuristics() {
        assert_eq!(gpu_kind("Intel UHD Graphics 620", "i915"), "integrated");
        assert_eq!(gpu_kind("NVIDIA GeForce RTX 3060", "nvidia"), "discrete");
        assert_eq!(gpu_kind("VGA compatible controller", ""), "unknown");
    }
}
