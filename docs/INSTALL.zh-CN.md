[← Spofy Trainer + Online](../README.md)

[English](INSTALL.md) / [Русский](INSTALL.ru.md) / [Français](INSTALL.fr.md) / [Español](INSTALL.es.md) / [Deutsch](INSTALL.de.md) / [Português](INSTALL.pt-BR.md) / [Italiano](INSTALL.it.md) / [Türkçe](INSTALL.tr.md) / **简体中文** / [繁體中文](INSTALL.zh-TW.md)

# 如何在 Windows 上安装 Spofy，与好友联机玩 GTA 6

> 从 v4.6.1 开始，Windows 客户端包含适用于 GTA VI 1.0.2.1 的地址映射和目录。请在主菜单中检查游戏连接。仅显示界面时无法生成载具或联机。
>
> `mods` / v4.5.0 → Both / v4.6.0+ → Both, Trainer, Online

Spofy 是《侠盗猎车手 VI》（Grand Theft Auto VI）的非官方模组，集成了游戏修改器和多人联机合作功能。本指南介绍如何安装模组、创建私人房间，并通过简短的邀请码邀请好友加入。

**[下载 Windows x64 版本](https://github.com/Makedonskiyy/Spofy/releases/latest)** 你需要 Windows x64、游戏文件和单独安装的启动器。安装程序只读取游戏目录，将模组写入启动器的 `mods` 文件夹。

## 应该下载哪个版本？

**`Spofy-v…-Windows-x64.zip`** — 2–5 人联机时，每台电脑都下载 Windows 完整版 ZIP，安装时选择 **Both**。一人创建房间，其他人输入房间码即可加入。无需租用 VPS。

- [`Spofy-Online-v…-Windows-x64.zip`](DEDICATED_SERVERS.md#1-windows-x64) — Windows 联机启动器和专用服务器。
- [`spofy-server`](HOSTING.md#dedicated-server) — 支持 SQLite 和 Lua 的常驻服务器。
- [`spofy-relay`](RELAY_HOSTING.md) — 通过房间码查找房间，在无法直连时转发数据。

[Linux VPS 安装与验证](HOSTING.md) / Intel & AMD → `x86_64` / ARM64 → `aarch64`.

## 使用 AI 助手安装

```text
请用按钮或编号列表让我选择稳定版本和功能包（Both、Trainer 或 Online）。
请按照下方指南安装 Spofy。先询问我使用的启动器名称、版本以及游戏和启动器的路径。搜索电脑、安装工具或编译前请征得我的同意。确认启动器支持加载 x64 DLL。
https://raw.githubusercontent.com/Makedonskiyy/Spofy/main/skills/install-spofy/SKILL.md
```

[SKILL.md](../skills/install-spofy/SKILL.md) / [Install-Spofy.ps1](../skills/install-spofy/scripts/Install-Spofy.ps1)

## 1. 准备环境

关闭游戏和启动器。解压完整 ZIP 并运行 `Install-Spofy.cmd`。如需使用以下方法，请解压源代码 ZIP 并在根目录打开 PowerShell 5.1+。只有本地编译才需要 Rust 和 Build Tools。

[ZIP](https://github.com/Makedonskiyy/Spofy/archive/refs/heads/main.zip) / [Rust](https://rustup.rs/) / [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

```powershell
git clone https://github.com/Makedonskiyy/Spofy.git
cd Spofy
```

## 2. 替换两个示例路径

```powershell
$installer = '.\skills\install-spofy\scripts\Install-Spofy.ps1'
$setup = @{
    Edition   = 'Both'  # Both | Trainer | Online
    ReleaseTag = 'latest'  # latest | v4.6.1
    GameDir   = 'D:\Games\GTA VI\Game'
    RunnerDir = 'E:\Tools\VODKA'
}
```

`GameDir` 是包含 `.rpf` 文件的游戏数据目录，`RunnerDir` 是包含 `vodka.exe` 的目录。**使用 VODKA 时请跳过下一个代码块。** 如使用其他启动器，请查阅文档或加载日志，确认当前版本会从已有的 `mods` 子目录加载 x64 DLL，再填入实际的可执行文件名。无法确认时请停止。

```powershell
$setup.RunnerExe = 'Other Runner.exe'
$setup.ConfirmModsSupport = $true
```

预览安装路径，此步骤不会下载或安装文件。如有冲突，先查明 DLL 属于哪个模组，再将旧模组备份到 `mods` 以外的位置。请勿移动其他程序的库文件。

```powershell
& $installer @setup -WhatIf
```

## 3. 安装 Trainer + Online

安装程序会校验 SHA-256。以后更新时，在 Spofy 中选择“安装”，然后重启游戏。

```powershell
& $installer @setup
```

<details><summary>可选的本地编译</summary>

关闭游戏和启动器。安装适用于 `x86_64-pc-windows-msvc` 的稳定版 Rust 1.88 或更高版本。通过“使用 C++ 的桌面开发”工作负载安装 MSVC x64 和 Windows SDK。将 ZIP 解压到游戏和启动器目录之外，或用 Git 克隆仓库。在 `Cargo.toml` 所在目录打开 Developer PowerShell for VS。

```powershell
$setup.Remove('ReleaseTag')
& $installer @setup -BuildFromSource
```

</details>

## 4. 将哈希值与安装程序的输出进行比对

```powershell
Get-FileHash -LiteralPath (Join-Path $setup.RunnerDir 'mods\Spofy.dll') -Algorithm SHA256
```

通过启动器进入游戏，按 **F7** 或 **RB/R1 + 方向键下**。在 **Online** 中创建私人房间并分享邀请码。好友需使用相同版本并通过邀请码加入。如果无法打开菜单，请检查 `mods\Spofy\spofy_proxy.log`。

在 main 分支构建的版本中，按 **F5** 或按住 **RB/R1** 再按**方向键右**可直接打开 Online。

**更新或卸载。** 关闭游戏和启动器，将 `mods\Spofy.dll` 移出启动器目录。保留 `Spofy` 中的设置和翻译。更新时使用新版文件重复安装步骤。

> [!WARNING]
> 如果杀毒软件拦截了文件，请停止操作，检查保护历史记录并核实文件来源。保持防护开启。

---

本项目为独立的非官方项目，与 Rockstar Games 或 Take-Two Interactive 无隶属关系。 [MIT](../LICENSE)
