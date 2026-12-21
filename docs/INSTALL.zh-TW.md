[← Spofy Trainer + Online](../README.md)

[English](INSTALL.md) / [Русский](INSTALL.ru.md) / [Français](INSTALL.fr.md) / [Español](INSTALL.es.md) / [Deutsch](INSTALL.de.md) / [Português](INSTALL.pt-BR.md) / [Italiano](INSTALL.it.md) / [Türkçe](INSTALL.tr.md) / [简体中文](INSTALL.zh-CN.md) / **繁體中文**

# 如何在 Windows 上安裝 Spofy，與好友連線玩 GTA 6

> 自 v4.6.1 起，Windows 用戶端包含 GTA VI 1.0.2.1 的位址對應表與目錄。請在主選單確認遊戲連線。僅顯示介面時無法產生載具或連線遊玩。
>
> `mods` / v4.5.0 → Both / v4.6.0+ → Both, Trainer, Online

Spofy 是《俠盜獵車手 VI》（Grand Theft Auto VI）的非官方模組，提供遊戲修改器與多人連線合作功能。本指南說明如何安裝模組、建立私人房間，並透過簡短的邀請碼邀請好友加入。

**[下載 Windows x64 版本](https://github.com/Makedonskiyy/Spofy/releases/latest)** 你需要 Windows x64、遊戲檔案和獨立的啟動器。安裝程式只會讀取遊戲目錄，並將模組寫入啟動器的 `mods` 資料夾。

## 該下載哪個版本？

**`Spofy-v…-Windows-x64.zip`** — 2–5 人連線時，每台電腦都下載 Windows 完整版 ZIP，安裝時選擇 **Both**。一人建立房間，其他人輸入房間代碼即可加入。無需租用 VPS。

- [`Spofy-Online-v…-Windows-x64.zip`](DEDICATED_SERVERS.md#1-windows-x64) — Windows 連線啟動器與專用伺服器。
- [`spofy-server`](HOSTING.md#dedicated-server) — 支援 SQLite 與 Lua 的常駐伺服器。
- [`spofy-relay`](RELAY_HOSTING.md) — 透過房間代碼尋找房間，無法直接連線時轉送資料。

[Linux VPS 安裝與驗證](HOSTING.md) / Intel & AMD → `x86_64` / ARM64 → `aarch64`.

## 使用 AI 助理安裝

```text
請用按鈕或編號清單讓我選擇穩定版本及功能包（Both、Trainer 或 Online）。
請依下方指南安裝 Spofy。先詢問啟動器名稱、版本，以及遊戲和啟動器的路徑。搜尋電腦、安裝工具或編譯之前，請先取得我的同意。確認啟動器支援載入 x64 DLL。
https://raw.githubusercontent.com/Makedonskiyy/Spofy/main/skills/install-spofy/SKILL.md
```

[SKILL.md](../skills/install-spofy/SKILL.md) / [Install-Spofy.ps1](../skills/install-spofy/scripts/Install-Spofy.ps1)

## 1. 準備環境

關閉遊戲和啟動器。解壓縮完整 ZIP 並執行 `Install-Spofy.cmd`。若要使用以下方法，請解壓縮原始碼 ZIP 並在根目錄開啟 PowerShell 5.1+。只有本機編譯才需要 Rust 和 Build Tools。

[ZIP](https://github.com/Makedonskiyy/Spofy/archive/refs/heads/main.zip) / [Rust](https://rustup.rs/) / [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

```powershell
git clone https://github.com/Makedonskiyy/Spofy.git
cd Spofy
```

## 2. 替換兩個範例路徑

```powershell
$installer = '.\skills\install-spofy\scripts\Install-Spofy.ps1'
$setup = @{
    Edition   = 'Both'  # Both | Trainer | Online
    ReleaseTag = 'latest'  # latest | v4.6.1
    GameDir   = 'D:\Games\GTA VI\Game'
    RunnerDir = 'E:\Tools\VODKA'
}
```

`GameDir` 是含有 `.rpf` 檔案的遊戲資料夾，`RunnerDir` 是含有 `vodka.exe` 的資料夾。**使用 VODKA 時請略過下一個程式碼區塊。** 若使用其他啟動器，請查閱說明文件或載入記錄，確認目前版本會從現有的 `mods` 子資料夾載入 x64 DLL，再填入實際的執行檔名稱。若無法確認，請停止。

```powershell
$setup.RunnerExe = 'Other Runner.exe'
$setup.ConfirmModsSupport = $true
```

預覽安裝位置，這一步不會下載或安裝檔案。如有衝突，請先確認 DLL 屬於哪個模組，再將舊模組備份到 `mods` 之外。請勿移動其他程式的程式庫。

```powershell
& $installer @setup -WhatIf
```

## 3. 安裝 Trainer + Online

安裝程式會驗證 SHA-256。日後更新時，在 Spofy 中選擇「安裝」，然後重新啟動遊戲。

```powershell
& $installer @setup
```

<details><summary>選用的本機編譯</summary>

關閉遊戲和啟動器。安裝適用於 `x86_64-pc-windows-msvc` 的 Rust 穩定版 1.88 或更新版本。透過「使用 C++ 的桌面開發」工作負載安裝 MSVC x64 和 Windows SDK。將 ZIP 解壓縮到遊戲和啟動器目錄以外的位置，或使用 Git 複製儲存庫。在 `Cargo.toml` 所在目錄開啟 Developer PowerShell for VS。

```powershell
$setup.Remove('ReleaseTag')
& $installer @setup -BuildFromSource
```

</details>

## 4. 比對雜湊值與安裝程式的輸出

```powershell
Get-FileHash -LiteralPath (Join-Path $setup.RunnerDir 'mods\Spofy.dll') -Algorithm SHA256
```

透過啟動器進入遊戲，按下 **F7** 或 **RB/R1 + 方向鍵下**。在 **Online** 中建立私人房間並分享邀請碼。好友須使用相同版本並透過邀請碼加入。選單無法開啟時，請檢查 `mods\Spofy\spofy_proxy.log`。

在 main 分支建置的版本中，按 **F5** 或按住 **RB/R1** 再按**方向鍵右**可直接開啟 Online。

**更新或移除。** 關閉遊戲和啟動器，將 `mods\Spofy.dll` 移出啟動器目錄。保留 `Spofy` 中的設定與翻譯。更新時請使用新版檔案重新安裝。

> [!WARNING]
> 若防毒軟體封鎖檔案，請停止操作，檢查保護歷程記錄並確認檔案來源。請保持防護開啟。

---

本專案為獨立的非官方專案，與 Rockstar Games 或 Take-Two Interactive 無隸屬關係。 [MIT](../LICENSE)
