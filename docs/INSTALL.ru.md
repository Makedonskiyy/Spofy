[← Spofy Trainer + Online](../README.md)

[English](INSTALL.md) / **Русский** / [Français](INSTALL.fr.md) / [Español](INSTALL.es.md) / [Deutsch](INSTALL.de.md) / [Português](INSTALL.pt-BR.md) / [Italiano](INSTALL.it.md) / [Türkçe](INSTALL.tr.md) / [简体中文](INSTALL.zh-CN.md) / [繁體中文](INSTALL.zh-TW.md)

# Как установить Spofy и играть в GTA 6 онлайн на ПК

Spofy — неофициальный трейнер и мод для совместной игры в Grand Theft Auto VI на Windows. В этом руководстве разберём, как установить мод, создать закрытую сессию и пригласить друзей по короткому коду.

**Пока доступны только исходники.** Нужны Windows x64, файлы игры и отдельный раннер. Установщик только читает папку игры. Мод попадёт в `mods` раннера.

## Установка через ИИ-агента

```text
Установи Spofy по инструкции ниже. Спроси название и версию раннера, пути к нему и игре. Спроси разрешение перед поиском, установкой инструментов и сборкой. Проверь поддержку DLL x64.
https://raw.githubusercontent.com/Makedonskiyy/Spofy/main/skills/install-spofy/SKILL.md
```

[SKILL.md](../skills/install-spofy/SKILL.md) / [Install-Spofy.ps1](../skills/install-spofy/scripts/Install-Spofy.ps1)

## 1. Подготовьте компьютер

Закройте игру и раннер. Нужны стабильный Rust 1.88+ для `x86_64-pc-windows-msvc`, MSVC x64 и Windows SDK из набора «Разработка классических приложений на C++». Распакуйте ZIP вне обеих папок или клонируйте проект через Git. Откройте Developer PowerShell for VS в папке с `Cargo.toml`.

[ZIP](https://github.com/Makedonskiyy/Spofy/archive/refs/heads/main.zip) / [Rust](https://rustup.rs/) / [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

```powershell
git clone https://github.com/Makedonskiyy/Spofy.git
cd Spofy
```

## 2. Замените оба пути своими

```powershell
$installer = '.\skills\install-spofy\scripts\Install-Spofy.ps1'
$setup = @{
    GameDir   = 'D:\Games\GTA VI\Game'
    RunnerDir = 'E:\Tools\VODKA'
}
```

В `GameDir` лежат файлы `.rpf`, в `RunnerDir` — файл `vodka.exe`. **Для VODKA пропустите следующий блок.** Для другого раннера найдите в документации или журнале загрузчика подтверждение, что ваша версия загружает DLL x64 из существующей подпапки `mods`. Только после этого подставьте точное имя исполняемого файла. Если подтверждения нет, остановитесь.

```powershell
$setup.RunnerExe = 'Other Runner.exe'
$setup.ConfirmModsSupport = $true
```

Проверьте путь без загрузки и записи файлов. При конфликте выясните, какому моду принадлежит DLL. Резервную копию прежнего меню храните вне `mods`. Не перемещайте чужие библиотеки.

```powershell
& $installer @setup -WhatIf
```

## 3. Соберите Trainer и Online на своём ПК

```powershell
& $installer @setup -BuildFromSource
```

После выхода [стабильной версии](https://github.com/Makedonskiyy/Spofy/releases) используйте следующую команду **вместо сборки**. PowerShell 5.1+ сверит SHA-256 архива с данными GitHub. Для готового выпуска Git и Rust не понадобятся.

```powershell
& $installer @setup
```

## 4. Сверьте хеш с выводом установщика

```powershell
Get-FileHash -LiteralPath (Join-Path $setup.RunnerDir 'mods\Spofy.dll') -Algorithm SHA256
```

Запустите игру через раннер. Нажмите **F7** или **RB/R1 + вниз на крестовине**. В разделе **Online → Играть** создайте приватную сессию и отправьте код другу. Другу нужна та же сборка и пункт **Войти по коду**. Если меню не открывается, проверьте `mods\Spofy\spofy_proxy.log`.

[![Spofy Online](screenshots/spofy-play.png)](screenshots/spofy-play.png)

[Ввод кода](screenshots/spofy-code.png) / [Карточка игрока](screenshots/spofy-player.png) / [Диагностика](diagnostics-ru.md)

**Переход с Menyoo.** Закройте игру и раннер. Перенесите старую DLL за пределы раннера. Сохраните папку `mods\menyooStuff`. Установщик скопирует из неё недостающие настройки, привязки клавиш, избранное, точки телепортации, комплекты одежды и стартовый профиль. Существующие файлы Spofy сохранятся. Превью и сохранённые машины можно перенести вручную. Новая конфигурация записывается в `mods\Spofy\spofyConfig.ini`.

**Обновление и удаление.** Закройте обе программы и перенесите `mods\Spofy.dll` за пределы раннера. Оставьте `Spofy` с настройками и переводами. Для обновления повторите установку с новой версией.

> [!WARNING]
> Если антивирус заблокировал файл, остановитесь, проверьте журнал защиты и источник файла. Оставьте защиту включённой.

---

Независимый неофициальный проект. Мы не связаны с Rockstar Games или Take-Two Interactive и не претендуем на права на игру или её материалы. [MIT](../LICENSE)
