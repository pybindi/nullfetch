import json

from conftest import run

DEEP_FIELDS = [
    "cpu", "gpu", "ram", "disk", "disks", "network", "battery",
    "display", "de", "wm", "wm_theme", "theme", "icons", "font", "cursor",
]


def test_deep_modules_expose_structured_data():
    r = run("--only", ",".join(DEEP_FIELDS), "--no-cache", "--no-color",
            "--logo", "none", "--format", "json")
    assert r.returncode == 0, r.stderr
    data = json.loads(r.stdout)
    assert set(DEEP_FIELDS).issubset(data)
    for k in DEEP_FIELDS:
        assert isinstance(data[k], dict), k
        assert "text" in data[k], k
    assert "name" in data["cpu"]
    assert "count" in data["gpu"]
    assert "total" in data["ram"]
    assert "mount" in data["disk"]
    assert "count" in data["disks"]
    assert "ip" in data["network"] or "interface" in data["network"]
    assert "percent" in data["battery"] or "status" in data["battery"]
    assert "resolution" in data["display"]
    assert "session" in data["de"]
    assert "protocol" in data["wm"]
    assert "gtk" in data["theme"]


def test_list_fields_includes_new_modules():
    out = run("--list-fields").stdout.split()
    for k in ["theme", "icons", "font", "cursor", "wm_theme"]:
        assert k in out


def test_deep_placeholder_in_module_format(tmp_path):
    cfg = tmp_path / "config.json"
    cfg.write_text(json.dumps({
        "modules": [
            {"type": "cpu", "key": "CPU", "format": "{vendor}/{cores}/{freq_ghz}GHz"}
        ]
    }))
    r = run("--config", str(cfg), "--no-cache", "--no-color", "--logo", "none")
    assert r.returncode == 0, r.stderr
    assert "CPU:" in r.stdout
    assert "/" in r.stdout
    assert "GHz" in r.stdout
