[← Spofy Trainer + Online](../README.md)

[English](INSTALL.md) / [Русский](INSTALL.ru.md) / [Français](INSTALL.fr.md) / [Español](INSTALL.es.md) / **Deutsch** / [Português](INSTALL.pt-BR.md) / [Italiano](INSTALL.it.md) / [Türkçe](INSTALL.tr.md) / [简体中文](INSTALL.zh-CN.md) / [繁體中文](INSTALL.zh-TW.md)

# Spofy für GTA 6 unter Windows installieren

> Ab v4.6.1 enthält der Windows-Client die Adresstabelle und den Katalog für GTA VI 1.0.2.1. Prüfe die Spielanbindung im Hauptmenü. Im reinen Overlay-Modus sind Fahrzeugerstellung und Koop nicht verfügbar.
>
> `mods` / v4.5.0 → Both / v4.6.0+ → Both, Trainer, Online

Spofy ist ein inoffizieller Trainer und eine Online-Koop-Mod für Grand Theft Auto VI. Hier erfährst du, wie du eine private Sitzung einrichtest und Freunde mit einem kurzen Code zum gemeinsamen Spielen einlädst.

**[Version für Windows x64 herunterladen](https://github.com/Makedonskiyy/Spofy/releases/latest)** Du brauchst Windows x64, die Spieldateien und einen separaten Launcher. Das Installationsskript liest den Spielordner und schreibt die Mod in den Ordner `mods` des Launchers.

## Welches Paket brauche ich?

**`Spofy-v…-Windows-x64.zip`** — Für 2–5 Freunde reicht die vollständige Windows-ZIP auf jedem PC. Wählt **Both**. Einer erstellt den Raum, die anderen treten per Code bei. Ein VPS ist optional.

- [`Spofy-Online-v…-Windows-x64.zip`](DEDICATED_SERVERS.md#1-windows-x64) — Online-Launcher und dedizierter Server für Windows.
- [`spofy-server`](HOSTING.md#dedicated-server) — Dauerhafter Server mit SQLite und Lua.
- [`spofy-relay`](RELAY_HOSTING.md) — Vermittelt Raumcodes und leitet Daten weiter, wenn die direkte Verbindung scheitert.

[Linux-VPS einrichten und prüfen](HOSTING.md) / Intel & AMD → `x86_64` / ARM64 → `aarch64`.

## Installation mit einem KI-Agenten

```text
Lass mich per Schaltflächen oder nummerierter Liste eine stabile Version und eine Edition (Both, Trainer oder Online) wählen.
Installiere Spofy nach dieser Anleitung. Frage nach Name und Version des Launchers und beiden Pfaden. Bitte vor der Suche, der Installation von Werkzeugen und dem Kompilieren um Erlaubnis. Prüfe, ob der Launcher x64-DLLs lädt.
https://raw.githubusercontent.com/Makedonskiyy/Spofy/main/skills/install-spofy/SKILL.md
```

[SKILL.md](../skills/install-spofy/SKILL.md) / [Install-Spofy.ps1](../skills/install-spofy/scripts/Install-Spofy.ps1)

## 1. PC vorbereiten

Schließe Spiel und Launcher. Entpacke das vollständige ZIP und starte `Install-Spofy.cmd`. Für die folgende Methode entpacke das Quellcode-ZIP und öffne dort PowerShell 5.1+. Nur lokale Builds erfordern Rust und Build Tools.

[ZIP](https://github.com/Makedonskiyy/Spofy/archive/refs/heads/main.zip) / [Rust](https://rustup.rs/) / [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

```powershell
git clone https://github.com/Makedonskiyy/Spofy.git
cd Spofy
```

## 2. Beide Beispielpfade ersetzen

```powershell
$installer = '.\skills\install-spofy\scripts\Install-Spofy.ps1'
$setup = @{
    Edition   = 'Both'  # Both | Trainer | Online
    ReleaseTag = 'latest'  # latest | v4.6.1
    GameDir   = 'D:\Games\GTA VI\Game'
    RunnerDir = 'E:\Tools\VODKA'
}
```

`GameDir` enthält die `.rpf`-Dateien, `RunnerDir` enthält `vodka.exe`. **Überspringe bei VODKA den nächsten Block.** Bei anderen Launchern muss die Dokumentation oder das Protokoll bestätigen, dass deine Version x64-DLLs aus dem vorhandenen Unterordner `mods` lädt. Gib erst dann den tatsächlichen Dateinamen ein. Halte bei Unklarheiten an.

```powershell
$setup.RunnerExe = 'Other Runner.exe'
$setup.ConfirmModsSupport = $true
```

Prüfe das Ziel ohne Download oder Installation. Kläre bei einem Konflikt, zu welcher Mod die DLL gehört. Sichere die alte Mod außerhalb von `mods` und lasse fremde Bibliotheken unverändert.

```powershell
& $installer @setup -WhatIf
```

## 3. Trainer + Online installieren

Das Skript prüft SHA-256. Wähle für spätere Updates in Spofy „Installieren“ und starte das Spiel neu.

```powershell
& $installer @setup
```

<details><summary>Optionaler lokaler Build</summary>

Schließe Spiel und Launcher. Installiere Rust Stable ab 1.88 für `x86_64-pc-windows-msvc` sowie MSVC x64 und das Windows SDK über „Desktopentwicklung mit C++“. Entpacke die ZIP-Datei außerhalb beider Ordner oder klone das Repository mit Git. Öffne Developer PowerShell for VS im Ordner mit `Cargo.toml`.

```powershell
$setup.Remove('ReleaseTag')
& $installer @setup -BuildFromSource
```

</details>

## 4. Prüfsumme mit der Ausgabe des Installers vergleichen

```powershell
Get-FileHash -LiteralPath (Join-Path $setup.RunnerDir 'mods\Spofy.dll') -Algorithm SHA256
```

Starte das Spiel über den Launcher. Drücke **F7** oder **RB/R1 + Steuerkreuz nach unten**. Erstelle unter **Online** eine private Sitzung und teile den Code. Dein Mitspieler braucht dieselbe Version und tritt per Code bei. Bleibt das Menü geschlossen, prüfe `mods\Spofy\spofy_proxy.log`.

In Builds aus main öffnet **F5** Online direkt. Alternativ **RB/R1** halten und **Steuerkreuz rechts** drücken.

**Update oder Deinstallation.** Schließe beide Programme und verschiebe `mods\Spofy.dll` aus dem Launcher-Ordner. Behalte `Spofy` für Einstellungen und Übersetzungen. Für ein Update wiederhole die Installation mit der neuen Version.

> [!WARNING]
> Falls der Virenschutz eine Datei blockiert, halte an und prüfe Schutzverlauf und Dateiquelle. Lass den Schutz eingeschaltet.

---

Unabhängiges, inoffizielles Projekt ohne Verbindung zu Rockstar Games oder Take-Two Interactive. [MIT](../LICENSE)
