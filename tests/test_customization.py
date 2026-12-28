import json
import re
import subprocess
from pathlib import Path

from conftest import ENV, run

ANSI_RE = re.compile(r"\x1b\[[0-9;]*m")


def strip_ansi(s):
    return ANSI_RE.sub("", s)


def write_cfg(xdg, data):
    path = xdg / "nullfetch" / "config.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data))
    return path


def run_cfg(*args, xdg):
    e = ENV.copy()
    e["XDG_CONFIG_HOME"] = str(xdg)
    cmd = [str(Path(__file__).resolve().parents[1] / "target/release/nullfetch"), *args]
    return subprocess.run(cmd, capture_output=True, text=True, env=e)


def test_layout_theme_object_and_cli_color_slots(tmp_path):
    xdg = tmp_path / "config"
    write_cfg(xdg, {
        "logo": "none",
        "theme": {
            "base": "nord",
            "key": "#112233",
            "value": "#445566",
            "separator": "#778899",
            "title": "#aabbcc",
            "footer": "#ddeeff",
        },
        "layout": {
            "keyWidth": 6,
            "keyAlign": "left",
            "padding": {"left": 1, "top": 1, "bottom": 1},
            "title": "== {user} ==",
            "footer": "-- {os} --",
        },
        "modules": ["user", "os"],
    })
    r = run_cfg(
        "--color", "always", "--no-cache",
        "--color-slot", "key=#010203",
        xdg=xdg,
    )
    assert r.returncode == 0, r.stderr
    out = r.stdout
    assert "38;2;170;187;204" in out  # title
    assert "38;2;221;238;255" in out  # footer
    assert "38;2;1;2;3" in out  # CLI override for key
    assert "38;2;68;85;102" in out  # value
    assert "38;2;119;136;153" in out  # separator
    lines = strip_ansi(out).splitlines()
    assert lines[0] == ""
    assert lines[1].startswith(" == ") and lines[1].endswith(" ==")
    assert lines[2].startswith(" USER  : ")  # one pad + left-aligned width 6
    assert lines[-2].startswith(" -- ")
    assert lines[-1] == ""

    exp = run_cfg("--explain", "--color-slot", "key=#010203", xdg=xdg)
    assert exp.returncode == 0, exp.stderr
    assert "layout: logo=left gap=2 key-align=left key-width=6 padding=1/1/1 [config]" in exp.stdout
    assert "colors:" in exp.stdout and "key=#010203" in exp.stdout and "[cli]" in exp.stdout
    assert 'title: "== {user} =="' in exp.stdout
    assert 'footer: "-- {os} --"' in exp.stdout


def test_logo_palette_cli_and_config(tmp_path):
    r = run(
        "--only", "user", "--logo", "arch",
        "--logo-color", "#ff0000,#00ff00",
        "--color", "always", "--no-cache",
    )
    assert r.returncode == 0, r.stderr
    assert "38;2;255;0;0" in r.stdout
    assert "38;2;0;255;0" in r.stdout

    xdg = tmp_path / "config"
    write_cfg(xdg, {
        "logo": {"type": "arch", "colors": ["#123456", "#abcdef"]},
        "modules": ["user"],
    })
    r2 = run_cfg("--color", "always", "--no-cache", xdg=xdg)
    assert r2.returncode == 0, r2.stderr
    assert "38;2;18;52;86" in r2.stdout
    assert "38;2;171;205;239" in r2.stdout


def test_module_transform_map_join_style_when_and_default(tmp_path):
    xdg = tmp_path / "config"
    write_cfg(xdg, {
        "logo": "none",
        "modules": [
            {
                "type": "custom",
                "format": "hello world",
                "map": {"hello": "hi"},
                "transform": ["upper", "replace:WORLD:THERE"],
            },
            {
                "type": "cpu",
                "key": "multi",
                "join": "+",
            },
            {
                "type": "custom",
                "format": "SHOWN",
                "when": "{user} != definitely-not-a-user",
            },
            {
                "type": "custom",
                "format": "HIDDEN",
                "when": "{user} == definitely-not-a-user",
            },
            {
                "type": "custom",
                "default": "FALLBACK",
            },
            {
                "type": "custom",
                "format": "styled",
                "style": ["bold", "underline"],
            },
            "user",
        ],
    })
    r = run_cfg("--no-cache", "--color", "always", xdg=xdg)
    assert r.returncode == 0, r.stderr
    plain = strip_ansi(r.stdout)
    assert "HI THERE" in plain
    assert "SHOWN" in plain
    assert "HIDDEN" not in plain
    assert "FALLBACK" in plain
    multi_line = next(line for line in plain.splitlines() if line.startswith("multi"))
    assert multi_line.count("+") >= 2
    assert "styled" in plain
    assert "\x1b[1m" in r.stdout and "\x1b[4m" in r.stdout


def test_color_rules_numeric_and_string(tmp_path):
    xdg = tmp_path / "config"
    write_cfg(xdg, {
        "logo": "none",
        "modules": [
            {
                "type": "ram",
                "colorBy": [
                    {"gte": 101, "color": "bad"},
                    {"gte": 0, "color": "warn"},
                    {"default": True, "color": "good"},
                ],
            },
            {
                "type": "custom",
                "default": "FALLBACK",
                "colorBy": [
                    {"contains": "back", "color": "#010203"},
                    {"default": True, "color": "good"},
                ],
            },
        ],
    })
    r = run_cfg("--no-cache", "--color", "always", xdg=xdg)
    assert r.returncode == 0, r.stderr
    plain = strip_ansi(r.stdout)
    ram_line = next(line for line in plain.splitlines() if "RAM" in line)
    # Locate the colored RAM line to ensure the rule, not another module, matched.
    for line in r.stdout.splitlines():
        if "RAM" in strip_ansi(line):
            assert "38;2;240;200;80" in line  # warn
            break
    else:
        raise AssertionError("RAM line not found")
    assert "FALLBACK" in ram_line or "FALLBACK" in plain
    assert "38;2;1;2;3" in r.stdout


def test_presets_composition_cli_override_and_errors(tmp_path):
    xdg = tmp_path / "config"
    write_cfg(xdg, {
        "logo": "none",
        "presets": {
            "base": {
                "theme": "nord",
                "modules": [{"type": "custom", "format": "from-base", "transform": ["upper"]}],
            },
            "work": {
                "extends": "base",
                "layout": {"gap": 1},
                "modules": [{"type": "custom", "format": "from-work"}],
            },
            "a": {"modules": [{"type": "custom", "format": "A"}]},
            "b": {"modules": [{"type": "custom", "format": "B"}]},
            "fullish": {"extends": "minimal", "layout": {"gap": 1}},
            "x": {"extends": "y"},
            "y": {"extends": "x"},
        },
    })
    r = run_cfg("--preset", "work", "--no-color", "--no-cache", xdg=xdg)
    assert r.returncode == 0, r.stderr
    assert "from-work" in r.stdout
    assert "FROM-BASE" not in r.stdout

    r2 = run_cfg("--preset", "a,b", "--no-color", "--no-cache", xdg=xdg)
    assert r2.returncode == 0, r2.stderr
    assert r2.stdout.strip() == "B"

    r3 = run_cfg("--preset", "work", "--only", "user", "--no-color", "--no-cache", xdg=xdg)
    assert r3.returncode == 0, r3.stderr
    assert "USER:" in r3.stdout
    assert "from-work" not in r3.stdout

    r4 = run_cfg("--preset", "fullish", "--no-color", "--no-cache", xdg=xdg)
    assert r4.returncode == 0, r4.stderr
    assert "OS:" in r4.stdout and "CPU:" in r4.stdout
    assert "USER:" not in r4.stdout

    r5 = run_cfg("--preset", "does-not-exist", xdg=xdg)
    assert r5.returncode == 2
    assert "unknown preset: does-not-exist" in r5.stderr
    assert "work" in r5.stderr and "minimal" in r5.stderr

    r6 = run_cfg("--preset", "x", xdg=xdg)
    assert r6.returncode == 2
    assert "cycle" in r6.stderr


def test_export_config_stdout_file_and_roundtrip(tmp_path):
    xdg = tmp_path / "config"
    write_cfg(xdg, {
        "logo": "none",
        "layout": {"gap": 4, "title": "T {user}"},
        "colors": {"key": "#123456"},
        "modules": [{"type": "user", "transform": ["upper"]}, "os"],
    })
    r = run_cfg("--export-config", xdg=xdg)
    assert r.returncode == 0, r.stderr
    exported = json.loads(r.stdout)
    assert exported["logo"]["type"] == "none"
    assert exported["layout"]["gap"] == 4
    assert exported["layout"]["title"] == "T {user}"
    assert exported["colors"]["key"] == ["#123456"]
    assert exported["modules"][0]["type"] == "user"
    assert exported["modules"][0]["transform"] == ["upper"]

    target = tmp_path / "exported.json"
    r2 = run_cfg("--export-config", str(target), xdg=xdg)
    assert r2.returncode == 0, r2.stderr
    assert target.exists()
    data = json.loads(target.read_text())
    assert data["layout"]["gap"] == 4

    # The exported file can be used directly as a config.
    e = ENV.copy()
    e["XDG_CONFIG_HOME"] = str(tmp_path / "empty-config")
    cmd = [
        str(Path(__file__).resolve().parents[1] / "target/release/nullfetch"),
        "--config", str(target), "--no-color", "--no-cache",
    ]
    r3 = subprocess.run(cmd, capture_output=True, text=True, env=e)
    assert r3.returncode == 0, r3.stderr
    assert "OS:" in r3.stdout
    assert "T " in r3.stdout


def test_save_config_includes_v33_fields(tmp_path):
    xdg = tmp_path / "config"
    r = run_cfg(
        "--logo", "none", "--only", "user", "--no-color", "--no-cache",
        "--title", "T {user}", "--footer", "F",
        "--gap", "4", "--key-align", "left", "--key-width", "8",
        "--padding-left", "2", "--padding-top", "1",
        "--color-slot", "key=#123456",
        "--save-config",
        xdg=xdg,
    )
    assert r.returncode == 0, r.stderr
    p = xdg / "nullfetch" / "config.json"
    data = json.loads(p.read_text())
    assert data["title"] == "T {user}"
    assert data["footer"] == "F"
    assert data["gap"] == 4
    assert data["key-align"] == "left"
    assert data["key-width"] == 8
    assert data["padding-left"] == 2
    assert data["padding-top"] == 1
    assert data["colors"]["key"] == ["#123456"]
    assert data["modules"] == ["user"]

    exp = run_cfg("--explain", xdg=xdg)
    assert exp.returncode == 0, exp.stderr
    assert "gap=4 key-align=left key-width=8 padding=2/1/0" in exp.stdout
    assert "colors: key=#123456" in exp.stdout


def test_template_dependencies_and_titles(tmp_path):
    xdg = tmp_path / "config"
    write_cfg(xdg, {
        "logo": "none",
        "layout": {
            "title": "{user}@{kernel}",
            "footer": "RAM {ram.percent}%",
        },
        "modules": [
            {"type": "custom", "format": "CPU {cpu.cores} / RAM {ram.percent}% on {os}"},
            {"type": "os", "format": "OS {value}", "map": {"Arch Linux": "ARCH"}},
        ],
    })
    r = run_cfg("--no-cache", "--no-color", xdg=xdg)
    assert r.returncode == 0, r.stderr
    assert "{" not in r.stdout
    assert "CPU " in r.stdout and "RAM " in r.stdout and " on " in r.stdout
    lines = r.stdout.splitlines()
    assert "@" in lines[0]
    assert lines[-1].startswith("RAM ") and lines[-1].endswith("%")
    assert "OS Arch Linux" not in r.stdout
