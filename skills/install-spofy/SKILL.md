---
name: install-spofy
description: Install or check Spofy Trainer + Online in a Windows x64 runner's mods directory, including custom VODKA paths and other runners with documented DLL support. Use for installation requests or a requested local build.
---

# Install Spofy Trainer + Online

Use the user's language. Work on their Windows PC. If you have no filesystem access, link to the [installation guides](https://github.com/Makedonskiyy/Spofy#installation) and say that no files were installed.

## Identify the game and runner

Ask for missing details together. Accept any custom path. Never assume a default installation.

- Where is the game data folder containing `.rpf` files?
- Is a runner installed? What is its name and version? Which executable starts it, and where is its folder?
- If a path is unknown, may I search for the named runner or game in specific locations? Offer a short list of locations. Let the user enter the path instead.

**Only search with permission.** Check the agreed locations read-only. For example, look at the target of a named shortcut, a matching installed-app entry or `%LOCALAPPDATA%\VODKA` if approved for VODKA. For a custom library, limit the search to the approved folder and named executable. Do not scan unrelated drives or run an unknown executable. If there are multiple matches, ask which one is active. If no runner exists, explain the prerequisite and ask which compatible runner the user wants. Do not place DLLs in the game folder.

## Verify the loader

Check the installed version, its documentation and, if available, its local settings or loader log. Identify the **active** mods folder. The runner must load x64 DLLs from `<runner>\mods` and allow data beside the DLL. A directory name alone proves nothing.

- For VODKA, use the directory containing `vodka.exe`. A compatible build can use a newly created `mods` folder. Check for disabled mod loading or a redirected folder before proceeding.
- For another runner, confirm the exact executable and an existing `mods` subfolder. Cite the evidence for x64 DLL support to the user. Only then add `RunnerExe` (filename only) and `ConfirmModsSupport = $true` to the parameters below. The switch records your check. It cannot detect compatibility on its own.
- If support is uncertain, the runner only loads another format or the active folder is elsewhere, stop and explain the mismatch. Do not rename a proxy DLL, guess the target or substitute another runner.

## Preview and install

Use the bundled [Install-Spofy.ps1](scripts/Install-Spofy.ps1). When working from a URL, resolve the current `main` commit of `Makedonskiyy/Spofy` and read the instruction and script at that same revision. Inspect the script before running it locally. Use normal user permissions. Close the game and runner first, asking the user to exit them if running.

Set `$game`, `$runner` and `$installer` to the verified absolute paths. For a different runner set `$verifiedExe` to its filename, otherwise leave it empty.

```powershell
$setup = @{ GameDir = $game; RunnerDir = $runner }
if ($verifiedExe) {
    $setup.RunnerExe = $verifiedExe
    $setup.ConfirmModsSupport = $true
}
& $installer @setup -WhatIf
```

Report the selected game folder, runner, evidence and full target path. If there is a possible duplicate loader, identify it first. Agree on a backup outside `mods` before moving an older copy. Leave unrelated mods and proxies untouched. Repeat the preview after any change.

Run `& $installer @setup` for a stable release. PowerShell 5.1+ and .NET suffice. The script checks the GitHub asset digest and extracts only the mods DLL and language packs. If there is no stable release, say so and offer a local build. Never silently substitute an old Menyoo release. Stop on network errors, checksum failures or security alerts.

## Build only when requested

Check `cargo --version`, `rustc -Vv`, MSVC x64 and the Windows SDK. Check `git --version` if cloning. Use stable Rust for `x86_64-pc-windows-msvc`, at least 1.88. Explain which tools are missing and get approval for installing them. Use `winget install -e --id Git.Git` or `winget install -e --id Rustlang.Rustup` as needed. For MSVC use Visual Studio Installer with Desktop development with C++ and Windows SDK. Recheck the tools.

Clone `https://github.com/Makedonskiyy/Spofy.git` into a new directory outside the game and runner or use a clean, verified checkout. Record `git rev-parse HEAD`. In Developer PowerShell for VS, from that checkout, run `& .\skills\install-spofy\scripts\Install-Spofy.ps1 @setup -BuildFromSource` with the same verified parameters. Do not publish a release or create a tag.

## Verify

Compare `Get-FileHash -LiteralPath (Join-Path $runner 'mods\MenyooDX12.dll') -Algorithm SHA256` with the installer output. Check `mods\menyooStuff\languages`. Report the version or revision, path, hash, any preserved files and how to remove the DLL. The default key is F7. Do not start the game unless requested.

If security software blocks a file, report the path and warning, check protection history and verify the source. Keep protection enabled and do not add exclusions or restore quarantined files. Report remaining files after any partial installation.
