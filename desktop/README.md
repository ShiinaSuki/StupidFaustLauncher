# FaustLauncher GPUI 桌面版

本分支基于 [f0lkskill/FaustLauncher](https://github.com/f0lkskill/FaustLauncher)。Windows 主窗口由 Rust 和 GPUI 渲染，Python 服务沿用原有汉化、扩展、成就和工具链。两个进程通过私有标准输入输出通信。原有 Web/Tk 入口和独立工具仍可使用。

## 运行

从 [Releases](https://github.com/ShiinaSuki/StupidFaustLauncher/releases) 下载 Windows x64 ZIP，完整解压到可写目录。双击 `FaustLauncher.exe`，首次使用时选择包含 `LimbusCompany.exe` 的游戏目录。用户资料入口位于侧栏底部。没有游戏资料缓存时，等级和脑啡肽显示为横杠。

旧版默认会最小化到托盘。换版本前先从托盘退出，避免再次激活旧窗口。升级时保留旧目录备份，再迁移需要的设置和扩展。若原来使用了依赖特定宿主的插件，请保留与插件匹配的运行文件。此包不携带第三方插件或个人配置。

| 操作 | 快捷键 |
| --- | --- |
| 快速搜索 | Ctrl + K |
| 页内搜索 | Ctrl + F |
| 收起或展开侧栏 | Ctrl + B |
| 终端 | Ctrl + L |
| 设置 | Ctrl + , |
| 前一页或后一页 | Page Up / Page Down |
| 刷新 | F5 |
| 关闭弹窗或清空搜索 | Esc |

下载中心和资源管理每页最多 5 条。筛选按钮在搜索框左侧。点图标或更多按钮查看详情，右侧云朵按钮直接下载。请只安装可信来源的扩展，插件可能在本机运行代码。

## 兼容与配置

- 继续使用原有 `config/settings.json`、`lang`、`addons` 和 `mods`。桌面专属外观偏好保存在已有的用户状态文件内。缺失的资源或无法解析的清单不会自动删除。
- 原版角色图片放在 `assets/images/character`，或 `_internal/assets/images/character`。台词根据 `config/character_greetings.json` 中的文件名匹配。点击角色收起，点击气泡换一句。显示、出现间隔、说话间隔和停留时长均在「设置 → 外观」中调整。
- GPUI 读取已安装皮肤的背景和主题色。原版网页的 CSS、脚本和高级工具仍由兼容窗口处理。缺少可用皮肤图片时使用内置背景。
- 发布版包含公开目录的只读配置。自备的 `config/web_config.json` 优先。修改后需要完全退出并重启。离线时目录可以使用此前成功读取的缓存，未缓存的图标会先显示启动器标志。
- 没有配置汉化镜像时，零协会更新回退到项目的 GitHub Releases。额外资源包、第三方扩展和部分游戏功能可能需要原版资源或相应服务配置。

## 从源码启动

安装 Git LFS、Python 3.13、Rustup、Visual Studio C++ 构建工具和 Windows SDK。仓库固定 Rust 1.100.1，Cargo.lock 固定 GPUI 0.3.0、gpui_platform 0.3.0 和 gpui-component 1.1.0。

```powershell
git lfs pull
py -3.13 -m venv .venv
.venv\Scripts\python.exe -m pip install -r requirements/native.txt
cargo build --release --locked
.venv\Scripts\python.exe main.py --gpui
```

原生界面不需要安装 pywebview。需要原版独立窗口时运行 `.venv\Scripts\python.exe -m pip install -r requirements.txt`。使用 `main.py --web-ui` 或 `main.py --tk-ui` 可直接进入兼容模式。默认入口优先查找项目根目录的 `FaustLauncher.exe`，再查找 Cargo 的 release 和 debug 产物。若设置了其他构建目录，可使用 `CARGO_TARGET_DIR`。另可用 `FAUST_ROOT` 指定服务目录，用 `FAUST_PYTHON` 指定解释器。

原版角色图沿用独立资源包的分发方式，可从已有安装的角色目录复制到项目的 `assets/images/character`。仅从源码运行时若没有图片，角色会隐藏。原版素材由 Git LFS 管理。GPUI 的默认背景和徽标直接随源码分发。

## Windows 打包

```powershell
.venv\Scripts\python.exe -m pip install -r requirements/build.txt
.venv\Scripts\python.exe tools/build/build_native.py --output dist/FaustLauncher-GPUI
```

构建脚本校验原版角色文件、编译原生客户端、冻结 Python 服务，然后从 Git 中读取默认配置。它在独立的中文路径下测试打包结果，并生成 ZIP 和 SHA-256 文件。若目录已存在，使用新的输出名。支持 `--character-dir` 指向原版角色目录，`--offline` 使用本地 Cargo 缓存。

打包默认不读取开发者本机的云配置。需要公开目录时用 `--public-catalog <路径>` 提供单独的公开客户端清单。顶层仅允许 `api_base` 和 `webnote`。后者包含 `addon_info`、`mod_info`、`notice`、`version_info`、`themes` 五个公开名称。不要放入账号、提取码、令牌或写入路由。源码仓库不保存该清单。

## 测试与预览

```powershell
cargo fmt --all -- --check
cargo test --locked --features preview
cargo clippy --locked --all-targets --features preview -- -D warnings
.venv\Scripts\python.exe tests/test_native_launcher.py -v
.venv\Scripts\python.exe tests/test_native_entry.py -v
```

下面的预览使用 GPUI 渲染器生成真实窗口画面。环境变量仅在当前 PowerShell 会话中生效，建议在独立终端中运行。

```powershell
$env:APPDATA = Join-Path (Get-Location) ".local/preview-profile"
$env:FAUST_PREVIEW_DIR = Join-Path (Get-Location) ".local/preview"
$env:FAUST_PREVIEW_SIZE = "1180x740"
$env:FAUST_SCENES = "home,visitor,settings,appearance,library,tools"
cargo run --locked --features preview

$env:FAUST_INTERACTION_TEST = "1"
cargo run --locked --features preview
Get-Content "$env:FAUST_PREVIEW_DIR/interaction.txt"
```

仅当 `FAUST_PREVIEW_CATALOG=1` 时预览会主动请求远程下载目录。交互测试会打开一个窗口，请等待它自行关闭。测试通过 GPUI 窗口内部事件检查导航、快捷键、弹窗焦点、角色和分页。普通发布版不编译预览模块。
