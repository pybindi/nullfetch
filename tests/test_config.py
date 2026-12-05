import json
from pathlib import Path
from conftest import run, ENV
import os, subprocess
import pytest

def run_cfg(*args, xdg):
    e = ENV.copy(); e["XDG_CONFIG_HOME"]=str(xdg)
    cmd = [str(Path(__file__).resolve().parents[1]/"target/release/nullfetch"), *args]
    return subprocess.run(cmd, capture_output=True, text=True, env=e)


def test_save_and_load(tmp_path):
    xdg = tmp_path/"config"
    r = run_cfg("--logo","linux","--save-config", xdg=xdg)
    assert r.returncode == 0
    p = xdg/"nullfetch"/"config.json"
    data = json.loads(p.read_text())
    assert data["logo"] == "linux"
    r2 = run_cfg("--only","user","--no-color","--logo","none", xdg=xdg)
    assert "USER:" in r2.stdout


def test_reset_config(tmp_path):
    xdg = tmp_path/"config"
    run_cfg("--save-config", xdg=xdg)
    p = xdg/"nullfetch"/"config.json"
    assert p.exists()
    r = run_cfg("--reset-config", xdg=xdg)
    assert r.returncode == 0
    assert not p.exists()


def test_show_config(tmp_path):
    xdg = tmp_path/"config"
    run_cfg("--logo","linux","--save-config", xdg=xdg)
    r = run_cfg("--show-config", xdg=xdg)
    assert r.returncode == 0
    assert "logo" in r.stdout


def test_init_and_set(tmp_path):
    xdg = tmp_path/"config"
    r = run_cfg("--init-config", xdg=xdg)
    assert r.returncode == 0, r.stderr
    r = run_cfg("--set","theme=dracula", xdg=xdg)
    assert r.returncode == 0
    data = json.loads((xdg/"nullfetch"/"config.json").read_text())
    assert data["theme"] == "dracula"


def _write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def test_config_include_and_deep_merge(tmp_path):
    xdg = tmp_path / "config"
    _write(xdg / "nullfetch" / "base.jsonc",
           '{\n // base layer\n "theme": "nord",\n "logo": "linux",\n "bar": {"width": 20},\n}\n')
    _write(xdg / "nullfetch" / "config.json", json.dumps({
        "include": ["./base"],
        "theme": "dracula",
        "modules": ["user", "os"],
    }))
    r = run_cfg("--explain", xdg=xdg)
    assert r.returncode == 0, r.stderr
    assert "theme: dracula [config]" in r.stdout
    assert "logo: linux [config]" in r.stdout
    assert "bar: blocks x 20 [config]" in r.stdout
    assert "include:" in r.stdout


def test_config_include_cycle_is_reported(tmp_path):
    xdg = tmp_path / "config"
    a = xdg / "nullfetch" / "a.json"
    b = xdg / "nullfetch" / "b.json"
    _write(a, json.dumps({"include": ["./b"]}))
    _write(b, json.dumps({"include": ["./a"]}))
    r = run_cfg("--config", str(a), xdg=xdg)
    assert r.returncode == 2
    assert "cycle" in r.stderr


def test_module_object_options(tmp_path):
    xdg = tmp_path / "config"
    _write(xdg / "nullfetch" / "config.json", json.dumps({
        "modules": [
            {"type": "user", "key": "login", "prefix": ">> ", "suffix": " <<"},
            {"type": "host", "hide": True},
            {"type": "os", "maxWidth": 12},
        ]
    }))
    r = run_cfg("--no-cache", "--no-color", "--logo", "none", xdg=xdg)
    assert r.returncode == 0, r.stderr
    lines = r.stdout.splitlines()
    assert lines[0].startswith(">> ")
    assert lines[0].endswith(" <<")
    assert "HOST:" not in r.stdout
    assert len(lines[1]) <= 12


def test_settings_block_and_unknown_keys(tmp_path):
    xdg = tmp_path / "config"
    _write(xdg / "nullfetch" / "config.json", json.dumps({
        "settings": {"theme": "gruvbox", "bar": {"width": 9}},
        "futureOption": "ignored",
        "modules": ["os"],
    }))
    r = run_cfg("--explain", xdg=xdg)
    assert r.returncode == 0, r.stderr
    assert "theme: gruvbox [config]" in r.stdout
    assert "bar: blocks x 9 [config]" in r.stdout


def test_module_format_keeps_extra_fields(tmp_path):
    xdg = tmp_path / "config"
    _write(xdg / "nullfetch" / "config.json", json.dumps({
        "modules": [{"type": "cpu", "format": "{cores} cores / {vendor}"}],
    }))
    r = run_cfg("--no-cache", "--no-color", "--logo", "none", xdg=xdg)
    assert r.returncode == 0, r.stderr
    assert "{" not in r.stdout
    assert "cores /" in r.stdout


def test_json_only_cpu_keeps_extras():
    r = run("--only", "cpu", "--logo", "none", "--json")
    assert r.returncode == 0, r.stderr
    assert "vendor" in json.loads(r.stdout)["cpu"]


def test_detailed_json_keeps_extras():
    has_thermal = any(
        os.path.exists(p)
        for p in (
            "/sys/class/thermal/thermal_zone0/temp",
            "/sys/class/hwmon/hwmon0/temp1_input",
        )
    )
    if not has_thermal:
        pytest.skip("no thermal sensor available")
    r = run("--only", "cpu", "--logo", "none", "--json=detailed")
    assert r.returncode == 0, r.stderr
    assert "temp_c" in json.loads(r.stdout)["cpu"]


def test_custom_preset(tmp_path):
    xdg = tmp_path / "config"
    _write(xdg / "nullfetch" / "config.json", json.dumps({
        "presets": {
            "tiny": {"logo": "none", "modules": ["kernel"]},
        }
    }))
    r = run_cfg("--preset", "tiny", "--no-color", "--no-cache", xdg=xdg)
    assert r.returncode == 0, r.stderr
    assert "kernel:" in r.stdout
    assert "USER:" not in r.stdout


def test_env_overrides(tmp_path):
    xdg = tmp_path / "config"
    _write(xdg / "nullfetch" / "config.json", json.dumps({"theme": "default", "logo": "linux"}))
    e = ENV.copy()
    e["XDG_CONFIG_HOME"] = str(xdg)
    e["NULLFETCH_THEME"] = "matrix"
    e["NULLFETCH_NO_COLOR"] = "1"
    e["NULLFETCH_FORMAT"] = "oneline"
    cmd = [str(Path(__file__).resolve().parents[1] / "target/release/nullfetch"),
           "--no-cache", "--only", "user,os"]
    r = subprocess.run(cmd, capture_output=True, text=True, env=e)
    assert r.returncode == 0, r.stderr
    assert len(r.stdout.splitlines()) == 1
    assert "USER:" in r.stdout
    assert "\033" not in r.stdout


def test_explain_sources(tmp_path):
    xdg = tmp_path / "config"
    _write(xdg / "nullfetch" / "config.json", json.dumps({"theme": "nord"}))
    r = run_cfg("--explain", "--theme", "dracula", xdg=xdg)
    assert r.returncode == 0, r.stderr
    assert "theme: dracula [cli]" in r.stdout
    assert "modules (" in r.stdout


def test_json_modes():
    compact = run("--only", "user", "--logo", "none", "--json=compact")
    assert compact.returncode == 0, compact.stderr
    assert len(compact.stdout.strip().splitlines()) == 1
    data = json.loads(compact.stdout)
    assert data["user"]["name"]
    detailed = run("--only", "user", "--logo", "none", "--json=detailed")
    assert detailed.returncode == 0, detailed.stderr
    data = json.loads(detailed.stdout)
    assert data["schemaVersion"] == 1
    assert data["user"]["text"]


def test_generated_config_is_jsonc_and_usable(tmp_path):
    xdg = tmp_path / "config"
    r = run_cfg("--gen-config", xdg=xdg)
    assert r.returncode == 0, r.stderr
    p = xdg / "nullfetch" / "config.json"
    assert "//" in p.read_text()
    r = run_cfg("--explain", xdg=xdg)
    assert r.returncode == 0, r.stderr
    assert "presets" not in r.stdout  # explain prints resolved settings, not raw keys


def test_set_dotted_path(tmp_path):
    xdg = tmp_path / "config"
    assert run_cfg("--gen-config", xdg=xdg).returncode == 0
    assert run_cfg("--set", "bar.width=17", xdg=xdg).returncode == 0
    assert run_cfg("--set", 'presets.custom.modules=["os","kernel"]', xdg=xdg).returncode == 0
    data = json.loads((xdg / "nullfetch" / "config.json").read_text())
    assert data["bar"]["width"] == 17
    assert data["presets"]["custom"]["modules"] == ["os", "kernel"]
    r = run_cfg("--preset", "custom", "--no-color", "--logo", "none", "--no-cache", xdg=xdg)
    assert r.returncode == 0, r.stderr
    assert "OS:" in r.stdout
    assert "USER:" not in r.stdout


def test_list_presets_includes_config(tmp_path):
    xdg = tmp_path / "config"
    _write(xdg / "nullfetch" / "config.json", json.dumps({
        "presets": {"tiny": {"modules": ["kernel"]}}
    }))
    r = run_cfg("--list-presets", xdg=xdg)
    assert r.returncode == 0, r.stderr
    assert "tiny (config): kernel" in r.stdout
