#!/usr/bin/env python3
"""Syntax-check Redline scripts and ensure UI commands exist in the native allowlist."""

from __future__ import annotations

from html.parser import HTMLParser
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
HTML = ROOT / "web" / "index.html"


class ScriptCollector(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=False)
        self.script_type: str | None = None
        self.parts: list[str] = []
        self.scripts: list[tuple[str, str]] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag.lower() == "script" and self.script_type is None:
            self.script_type = (dict(attrs).get("type") or "").strip().lower()
            self.parts = []

    def handle_data(self, data: str) -> None:
        if self.script_type is not None:
            self.parts.append(data)

    def handle_endtag(self, tag: str) -> None:
        if tag.lower() == "script" and self.script_type is not None:
            kind = self.script_type
            source = "".join(self.parts)
            if kind not in {"application/json", "application/ld+json"} and source.strip():
                self.scripts.append((kind or "text/javascript", source))
            self.script_type = None
            self.parts = []


def main() -> int:
    if not HTML.is_file():
        raise SystemExit(f"Missing bundled Web UI: {HTML}")
    node = shutil.which("node")
    if not node:
        raise SystemExit("Node.js is required to syntax-check the bundled Web UI.")

    source = HTML.read_text(encoding="utf-8")
    parser = ScriptCollector()
    parser.feed(source)
    parser.close()
    if len(parser.scripts) < 2:
        raise SystemExit(f"Expected at least two inline JavaScript blocks; found {len(parser.scripts)}.")

    with tempfile.TemporaryDirectory(prefix="boostopia-web-check-") as temp_dir:
        for index, (kind, script) in enumerate(parser.scripts, start=1):
            path = Path(temp_dir) / f"inline-{index}.js"
            path.write_text(script, encoding="utf-8")
            result = subprocess.run(
                [node, "--check", str(path)],
                check=False,
                capture_output=True,
                text=True,
            )
            if result.returncode:
                print(f"JavaScript block {index} ({kind}) failed syntax validation:")
                print(result.stdout)
                print(result.stderr)
                return result.returncode

    required = (
        "boostopia:v1:req|",
        "receiveResponse",
        "receiveNativeEvent",
        "app.connect",
        "settings.set-option",
        "games.set-flag",
    )
    missing = [marker for marker in required if marker not in source]
    if missing:
        raise SystemExit("Web UI/native bridge markers missing: " + ", ".join(missing))

    webview_file = ROOT / "src" / "webui.rs"
    if not webview_file.is_file():
        raise SystemExit(f"Missing WebView2 host bridge: {webview_file}")
    webview_source = webview_file.read_text(encoding="utf-8")
    if "postMessage(String(action));return true;" not in webview_source:
        raise SystemExit("Native WebView invoke() must return true after a successful postMessage.")

    main_file = ROOT / "src" / "main.rs"
    if not main_file.is_file():
        raise SystemExit(f"Missing native command router: {main_file}")
    native_source = main_file.read_text(encoding="utf-8")
    route_start = native_source.find("match request.command.as_str()")
    if route_start < 0:
        raise SystemExit("Could not find the native Web UI command router.")
    route_body = native_source[route_start:]
    route_end = route_body.find(chr(10) + "    }" + chr(10) + "}")
    if route_end < 0:
        raise SystemExit("Could not find the end of the native Web UI command router.")
    route_body = route_body[:route_end]

    native_commands: set[str] = set()
    allowed = set("abcdefghijklmnopqrstuvwxyz0123456789.-")
    for line in route_body.splitlines():
        if "=>" not in line:
            continue
        left = line.split("=>", 1)[0]
        for part in left.split("|"):
            command = part.strip().strip('"')
            if command and all(char in allowed for char in command):
                native_commands.add(command)

    javascript_source = "\n".join(script for _, script in parser.scripts)
    command_pattern = r"""([a-z][a-z0-9]*[.-][a-z0-9.-]*)"""
    ui_commands = set(re.findall(
        r"""nativeRequest[(] *['"]""" + command_pattern + r"""['"]""",
        javascript_source,
    ))
    ui_commands.update(re.findall(
        r"""['"][^'"]+['"] *: *['"]""" + command_pattern + r"""['"]""",
        javascript_source,
    ))
    ui_commands.update(re.findall(
        r"""data-native-command=['"]""" + command_pattern + r"""['"]""",
        javascript_source,
    ))

    missing_routes = sorted(ui_commands - native_commands)
    if missing_routes:
        raise SystemExit(
            "Web UI commands missing native allowlist handlers: "
            + ", ".join(missing_routes)
        )

    print(
        f"Web UI validation passed: {len(parser.scripts)} inline JavaScript block(s), "
        f"{len(ui_commands)} UI command(s) matched to native handlers."
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
