"""Build a Windows GPUI client and a self-contained, clean Python service."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parents[1]
NAME = "FaustLauncher-GPUI"
CONFIG = ("settings", "character_greetings", "contributors", "loadingText", "nyos_prescript")


def run(args, **kwargs):
    print(">", " ".join(map(str, args)), flush=True)
    return subprocess.run(args, cwd=ROOT, check=True, **kwargs)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def originals(directory):
    """Keep personal/custom files out of the portable distribution."""
    manifest = json.loads((TOOLS / "character-assets.json").read_text(encoding="utf-8"))
    result = []
    for name, checksum in manifest.items():
        path = directory / name
        if (
            Path(name).name != name
            or path.suffix.lower() != ".png"
            or not path.is_file()
            or digest(path) != checksum
        ):
            raise ValueError(f"原版角色素材缺失或版本不符，请检查 {path}")
        result.append(path)
    return result


def defaults(folder):
    # Use the tracked config schema, never the developer's active settings.
    folder.mkdir()
    for name in CONFIG:
        raw = run(["git", "show", f"HEAD:config/{name}.json"], capture_output=True).stdout
        data = json.loads(raw)
        if name == "settings":
            for field in data.values():
                if isinstance(field, dict) and "value" in field:
                    field["value"] = field["default"]
            if data["game_path"]["value"] or data["user_name"]["value"] != "Player":
                raise ValueError("打包设置不能包含本机路径或自定义用户名。")
        (folder / f"{name}.json").write_text(
            json.dumps(data, ensure_ascii=False, indent=4) + "\n", encoding="utf-8", newline="\n"
        )


def compile_client(offline, jobs):
    args = ["cargo", "build", "--release", "--locked", "--jobs", str(jobs)]
    if offline:
        args.append("--offline")
    run(args)
    metadata = run(
        ["cargo", "metadata", "--locked", "--offline", "--no-deps", "--format-version", "1"],
        capture_output=True,
    )
    target = Path(json.loads(metadata.stdout)["target_directory"])
    return target / "release" / "faust-launcher.exe"


def public_catalog(file):
    """Only explicitly selected, read-only public metadata may enter the native bundle."""
    if file is None:
        return {}
    from urllib.parse import urlsplit

    source = json.loads(file.read_text(encoding="utf-8-sig"))
    allowed = {"addon_info", "mod_info", "notice", "version_info", "themes"}
    if not isinstance(source, dict) or set(source) != {"api_base", "webnote"}:
        raise ValueError("请单独提供公开目录配置，不可传入完整的私有配置。")
    base = urlsplit(source["api_base"])
    if (
        base.scheme != "https"
        or not base.hostname
        or base.username
        or base.password
        or base.path not in {"", "/"}
        or base.query
        or base.fragment
    ):
        raise ValueError("公开服务地址必须是 HTTPS 站点根地址。")
    notes = source["webnote"]
    if (
        not isinstance(notes, dict)
        or set(notes) != allowed
        or not all(
            isinstance(name, str) and re.fullmatch(r"[A-Za-z0-9_.-]{1,80}", name)
            for name in notes.values()
        )
    ):
        raise ValueError("只接受五项公开只读目录名。")
    return {"api_base": source["api_base"].rstrip("/"), "webnote": notes}


def freeze_service(catalog):
    # Separate onedir output and work tree from the original Web build.
    base = ROOT / ".local" / "native-build"
    env = dict(
        os.environ,
        FAUST_BUILD_SERVICE="1",
        PYTHONUTF8="1",
        FAUST_PUBLIC_CATALOG=json.dumps(catalog) if catalog else "",
    )
    run(
        [
            sys.executable,
            "-m",
            "PyInstaller",
            "--noconfirm",
            "--workpath",
            base / "work",
            "--distpath",
            base / "dist",
            TOOLS / "FaustLauncher.spec",
        ],
        env=env,
    )
    return base / "dist" / "FaustService"


def assemble(client, service, characters, dest):
    dest.mkdir()
    shutil.copy2(client, dest / "FaustLauncher.exe")
    shutil.copy2(service / "FaustService.exe", dest / "FaustService.exe")
    shutil.copytree(service / "_internal", dest / "_internal")
    defaults(dest / "config")
    for name in ("CHANGELOG.md", "LICENSE", "tools/workflow/VERSION"):
        (dest / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / name, dest / name)
    credits = json.loads((dest / "config/contributors.json").read_text(encoding="utf-8"))
    for person in credits.get("contributors", []):
        name = person.get("icon", "")
        source = ROOT / "previews/readme/contributors" / name
        if name and Path(name).name == name and source.is_file():
            target = dest / "previews/readme/contributors" / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, target)
    images = dest / "assets/images/character"
    images.mkdir(parents=True)
    for image in characters:
        shutil.copyfile(image, images / image.name)
    originals(images)
    for path in dest.rglob("*"):
        if path.is_symlink() or getattr(path, "is_junction", lambda: False)():
            raise ValueError(f"发布包中出现链接 {path.name}")
        if path.name.lower() in {
            "web_config.json",
            "web_config_data.py",
            "player.db",
            "user.json",
            "settings.json.bak",
            "note_write_token.key",
            "signing.json",
        }:
            raise ValueError(f"发布包中出现本机配置 {path.name}")


def smoke_check(folder, expect_cloud=False):
    """Run the shipped EXE entry point over real pipes using an isolated profile."""
    with tempfile.TemporaryDirectory(prefix="faust-qa-") as path:
        qa = Path(path)
        copy = qa / "浮士德 Launcher"
        shutil.copytree(folder, copy)
        env = dict(
            os.environ,
            APPDATA=str(qa / "appdata"),
            LOCALAPPDATA=str(qa / "local"),
            HTTP_PROXY="http://127.0.0.1:1",
            HTTPS_PROXY="http://127.0.0.1:1",
        )
        for key in ("FAUST_ROOT", "FAUST_PYTHON", "PYTHONPATH", "PYTHONHOME", "FAUST_PREVIEW_DIR"):
            env.pop(key, None)
        for action in ("snapshot", "achievements", "prescript", "font", "manual", "editor"):
            request = json.dumps({"v": 1, "id": 1, "action": action}) + "\n"
            result = subprocess.run(
                [copy / "FaustLauncher.exe", "--native-service"],
                cwd=qa,
                env=env,
                input=request.encode("utf-8"),
                timeout=30,
                capture_output=True,
                check=True,
            )
            logs = result.stderr.decode("utf-8")
            if "Traceback (most recent call last)" in logs:
                raise RuntimeError(f"{action} 后台出现异常。{logs[-500:]}")
            response = json.loads(result.stdout.decode("utf-8"))
            if response.get("id") != 1 or response.get("v") != 1 or "data" not in response:
                raise RuntimeError(f"{action} 回归失败 {response.get('error')}")
            data = response["data"]
            if action == "snapshot":
                if (
                    data["game"]["ready"]
                    or data["account"]["logged_in"]
                    or data["account"]["cloud"] != expect_cloud
                    or not data["settings"]
                    or data["items"]
                    or not data["contributors"]
                    or len(data["characters"]) != len(originals(copy / "assets/images/character"))
                    or not all(x["lines"] for x in data["characters"])
                ):
                    raise ValueError("首屏缺少素材，或包含了本机状态。")
                print(
                    "Clean snapshot",
                    len(data["settings"]),
                    "fields,",
                    len(data["characters"]),
                    "characters",
                )
            if action == "achievements" and not data:
                raise ValueError("成就数据缺失。")
            print("PASS", action, flush=True)


def build(output, offline, jobs, character_dir, catalog_file=None):
    output = output.resolve()
    archive = output.with_name(output.name + ".zip")
    checksum = archive.with_name(archive.name + ".sha256")
    if not re.fullmatch(r"[\w.-]+", output.name):
        raise ValueError("请使用字母、数字、点、下划线或连字符命名构建目录。")
    for path in (output, archive, checksum):
        if path.exists():
            raise FileExistsError(f"已有文件或目录，换用新的 --output 路径。{path}")
    output.parent.mkdir(parents=True, exist_ok=True)
    characters = originals(character_dir)
    catalog = public_catalog(catalog_file)
    client = compile_client(offline, jobs)
    service = freeze_service(catalog)
    with tempfile.TemporaryDirectory(prefix=".faust-release-", dir=output.parent) as path:
        work = Path(path)
        staging = work / NAME
        assemble(client, service, characters, staging)
        smoke_check(staging, expect_cloud=bool(catalog))
        bundle = work / archive.name
        with zipfile.ZipFile(bundle, "w", zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
            for file in sorted(staging.rglob("*")):
                if file.is_file():
                    zf.write(file, file.relative_to(work))
        with zipfile.ZipFile(bundle) as zf:
            invalid = zf.testzip()
            if invalid:
                raise ValueError(f"压缩包文件校验失败 {invalid}")
        sha = digest(bundle)
        staging.rename(output)
        bundle.rename(archive)
        checksum.write_text(f"{sha}  {archive.name}\n", encoding="ascii", newline="\n")
    print("Release", output)
    print("ZIP", archive, archive.stat().st_size, "bytes")
    print("SHA256", sha)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=ROOT / "dist" / NAME)
    parser.add_argument("--character-dir", type=Path, default=ROOT / "assets/images/character")
    parser.add_argument("--public-catalog", type=Path, help="Path to a public-only catalog manifest")
    parser.add_argument("--offline", action="store_true", help="Use cached Cargo dependencies")
    parser.add_argument("--jobs", type=int, default=min(os.cpu_count() or 1, 8))
    options = parser.parse_args()
    if sys.platform != "win32":
        parser.error("请在 Windows 上打包。")
    build(options.output, options.offline, options.jobs, options.character_dir, options.public_catalog)
