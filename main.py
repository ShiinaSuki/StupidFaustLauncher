"""
FaustLauncher 主入口
程序将从此处进行初始化和运行。
"""


import os
import sys


def _project_root():
    if getattr(sys, "frozen", False):
        return os.path.dirname(os.path.abspath(sys.executable))
    return os.path.dirname(os.path.abspath(__file__))


# 必须在任何 functions.* 导入之前切换工作目录。
try:
    os.chdir(_project_root())
except OSError as e:
    print(f"切换工作目录失败(继续使用当前目录): {e}")


if __name__ == "__main__" and "--acquire-steam-ticket" in sys.argv:
    # 打包后的取票子进程入口：必须在加载 app_initializer / 单实例检查之前
    # 分流，否则会按普通启动器启动并立即以 0 退出，给父进程空输出。
    from functions.base.player_core.steam_ticket import run_ticket_process

    raise SystemExit(run_ticket_process())

if __name__ == "__main__" and "--addon-host" in sys.argv:
    # 已废弃：启动器全面使用无头模式，不再拉起独立宿主。
    # 这里只为兼容旧版本遗留的宿主进程。
    from functions.extension.addon.addon_host import run_host

    run_host()
    raise SystemExit(0)


def launch_app():
    if "--native-service" in sys.argv:
        from functions.launcher.__main__ import main
        return main()
    from functions.launcher.entry import run_native
    result = run_native(_project_root(), sys.argv[1:])
    if result is not None:
        return result
    from functions.base.startup.app_initializer import launch_app as legacy
    return legacy()


if __name__ == "__main__":
    raise SystemExit(launch_app())
