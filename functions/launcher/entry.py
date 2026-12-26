"""Resolve a built native client without intercepting legacy subprocess modes."""

from __future__ import annotations

import os
import subprocess
import sys
from pathlib import Path


def native_client(root, argv):
    if not set(argv) <= {"--gpui", "--debug"}:
        return None
    root = Path(root).absolute()
    target = Path(os.environ.get("CARGO_TARGET_DIR") or root / "target")
    filename = "faust-launcher.exe" if os.name == "nt" else "faust-launcher"
    candidates = [
        root / "FaustLauncher.exe",
        target / "release" / filename,
        target / "debug" / filename,
    ]
    return next(
        (
            file
            for file in candidates
            if file.is_file() and file.resolve() != Path(sys.executable).resolve()
        ),
        None,
    )


def run_native(root, argv):
    exe = native_client(root, argv)
    if exe:
        env = dict(os.environ, FAUST_ROOT=os.fspath(root))
        if not getattr(sys, "frozen", False):
            local = Path(root) / ".venv" / ("Scripts/python.exe" if os.name == "nt" else "bin/python")
            env.setdefault("FAUST_PYTHON", os.fspath(local) if local.exists() else sys.executable)
        return subprocess.call([str(exe)], env=env, cwd=root)
    if "--gpui" in argv:
        raise SystemExit("未找到 GPUI 客户端。请运行 cargo build --release --locked。")
    return None
