[← Spofy Trainer + Online](../README.md)

[English](INSTALL.md) / [Русский](INSTALL.ru.md) / **Français** / [Español](INSTALL.es.md) / [Deutsch](INSTALL.de.md) / [Português](INSTALL.pt-BR.md) / [Italiano](INSTALL.it.md) / [Türkçe](INSTALL.tr.md) / [简体中文](INSTALL.zh-CN.md) / [繁體中文](INSTALL.zh-TW.md)

# Installer Spofy pour jouer à GTA 6 en ligne sur PC

> À partir de la v4.6.1, le client Windows inclut la table d’adresses et le catalogue pour GTA VI 1.0.2.1. Vérifiez la connexion au jeu dans le menu principal. La surcouche seule ne permet ni de faire apparaître des véhicules ni de jouer en coopération.
>
> `mods` / v4.5.0 → Both / v4.6.0+ → Both, Trainer, Online

Spofy est un mod non officiel pour Grand Theft Auto VI qui combine un menu de triche et un mode coopératif en ligne. Ce guide explique comment installer Spofy sous Windows, créer une partie privée et inviter des amis avec un code court.

**[Télécharger pour Windows x64](https://github.com/Makedonskiyy/Spofy/releases/latest)** Il faut Windows x64, les fichiers du jeu et un lanceur distinct. Le programme lit le dossier du jeu et installe le mod dans le dossier `mods` du lanceur.

## Quelle archive choisir ?

**`Spofy-v…-Windows-x64.zip`** — Pour jouer à 2–5, installez le ZIP Windows complet sur chaque PC et choisissez **Both**. Une personne crée la session, les autres la rejoignent avec le code. Aucun VPS requis.

- [`Spofy-Online-v…-Windows-x64.zip`](DEDICATED_SERVERS.md#1-windows-x64) — Lanceur en ligne et serveur dédié pour Windows.
- [`spofy-server`](HOSTING.md#dedicated-server) — Serveur persistant avec SQLite et Lua.
- [`spofy-relay`](RELAY_HOSTING.md) — Retrouve les sessions par code et relaie le trafic si la connexion directe échoue.

[Installer et vérifier sur un VPS Linux](HOSTING.md) / Intel & AMD → `x86_64` / ARM64 → `aarch64`.

## Installation avec un agent IA

```text
Propose-moi de choisir une version stable et une édition (Both, Trainer ou Online) avec des boutons ou une liste numérotée.
Installe Spofy en suivant ce guide. Demande le nom et la version du lanceur et les deux chemins. Demande mon accord avant toute recherche, installation d’outils ou compilation. Vérifie la prise en charge des DLL x64.
https://raw.githubusercontent.com/Makedonskiyy/Spofy/main/skills/install-spofy/SKILL.md
```

[SKILL.md](../skills/install-spofy/SKILL.md) / [Install-Spofy.ps1](../skills/install-spofy/scripts/Install-Spofy.ps1)

## 1. Préparer le PC

Fermez le jeu et le lanceur. Extrayez le ZIP complet et lancez `Install-Spofy.cmd`. Pour la méthode suivante, extrayez le ZIP du code source et ouvrez PowerShell 5.1+ à la racine. Seule la compilation locale nécessite Rust et Build Tools.

[ZIP](https://github.com/Makedonskiyy/Spofy/archive/refs/heads/main.zip) / [Rust](https://rustup.rs/) / [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

```powershell
git clone https://github.com/Makedonskiyy/Spofy.git
cd Spofy
```

## 2. Remplacer les deux chemins d’exemple

```powershell
$installer = '.\skills\install-spofy\scripts\Install-Spofy.ps1'
$setup = @{
    Edition   = 'Both'  # Both | Trainer | Online
    ReleaseTag = 'latest'  # latest | v4.6.1
    GameDir   = 'D:\Games\GTA VI\Game'
    RunnerDir = 'E:\Tools\VODKA'
}
```

`GameDir` contient les fichiers `.rpf` et `RunnerDir` contient `vodka.exe`. **Avec VODKA, ignorez le bloc suivant.** Pour un autre lanceur, vérifiez dans sa documentation ou son journal que votre version charge les DLL x64 depuis le sous-dossier `mods` existant. Indiquez alors le nom exact de l’exécutable. En cas de doute, arrêtez-vous.

```powershell
$setup.RunnerExe = 'Other Runner.exe'
$setup.ConfirmModsSupport = $true
```

Vérifiez la destination sans téléchargement ni installation. En cas de conflit, identifiez la DLL avant de sauvegarder l’ancien mod hors de `mods`. Ne déplacez pas les autres bibliothèques.

```powershell
& $installer @setup -WhatIf
```

## 3. Installer Trainer + Online

Le programme vérifie le SHA-256. Pour les mises à jour suivantes, cliquez sur « Installer » dans Spofy puis redémarrez le jeu.

```powershell
& $installer @setup
```

<details><summary>Compilation locale facultative</summary>

Fermez le jeu et le lanceur. Installez Rust stable 1.88+ pour `x86_64-pc-windows-msvc`, MSVC x64 et le SDK Windows via la charge de travail Développement Desktop en C++. Extrayez le ZIP hors des deux dossiers ou clonez le dépôt avec Git. Ouvrez Developer PowerShell for VS dans le dossier de `Cargo.toml`.

```powershell
$setup.Remove('ReleaseTag')
& $installer @setup -BuildFromSource
```

</details>

## 4. Comparer le SHA-256 au résultat de l’installation

```powershell
Get-FileHash -LiteralPath (Join-Path $setup.RunnerDir 'mods\Spofy.dll') -Algorithm SHA256
```

Lancez le jeu et appuyez sur **F7** ou **RB/R1 + bas de la croix directionnelle**. Dans **Online**, créez une session privée et partagez le code. Votre ami doit utiliser la même version et choisir de rejoindre par code. Si le menu reste fermé, consultez `mods\Spofy\spofy_proxy.log`.

Sur les versions de main, ouvrez Online avec **F5** ou maintenez **RB/R1** et appuyez sur **droite** sur la croix directionnelle.

**Mise à jour ou suppression.** Fermez les deux programmes et déplacez `mods\Spofy.dll` hors du lanceur. Gardez `Spofy` pour les réglages et traductions. Pour mettre à jour, répétez l’installation avec la nouvelle version.

> [!WARNING]
> Si l’antivirus bloque un fichier, arrêtez-vous et vérifiez l’historique de protection et la source du fichier. Gardez la protection activée.

---

Projet indépendant et non officiel, sans affiliation avec Rockstar Games ou Take-Two Interactive. [MIT](../LICENSE)
