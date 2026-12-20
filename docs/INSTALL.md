# Установка Spofy на Windows x64

[← На главную](../README.md) · [Установка через агента](../skills/install-spofy/SKILL.md) · [Диагностика](diagnostics-ru.md)

Установщик рассчитан на **VODKA с поддержкой модов**. Он ставит общее меню с Online в `mods` раннера. Папка игры используется только для проверки пути. Сохранения, настройки и уже установленные переводы остаются на месте.

## 1. Подготовьте папки

Закройте игру и раннер. Найдите папку игры с файлами `.rpf` и отдельную папку раннера с `vodka.exe`. Если раннера ещё нет, подготовьте совместимый раннер перед установкой. Не используйте вместо него папку игры.

Скачайте [исходники Spofy](https://github.com/Makedonskiyy/Spofy/archive/refs/heads/main.zip) и распакуйте их в отдельную папку или клонируйте репозиторий.

```powershell
git clone https://github.com/Makedonskiyy/Spofy.git
cd Spofy
```

Откройте PowerShell в корне исходников рядом с `Cargo.toml`. Замените примеры путей своими. Команда с `-WhatIf` только проверяет пути и выводит место установки.

```powershell
$game = 'D:\Games\GTA6\Game'
$runner = Join-Path $env:LOCALAPPDATA 'VODKA'
$installer = '.\skills\install-spofy\scripts\Install-Spofy.ps1'
& $installer -GameDir $game -RunnerDir $runner -WhatIf
```

Если обнаружена возможная вторая копия меню, выясните, какому моду принадлежит файл. Сохраните резервную копию прежнего меню вне `mods`. Переименование DLL внутри этой папки может оставить обе версии активными. Не удаляйте чужие библиотеки.

## 2. Выберите способ установки

### Сейчас доступна сборка из исходников

Нужны [Rust](https://rustup.rs/) stable для `x86_64-pc-windows-msvc` от 1.88 и [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) с компонентами C++ x64 и Windows SDK. Git нужен только для клонирования. Запустите команды из шага 1 в **Developer PowerShell for VS**, затем выполните команду ниже.

```powershell
& $installer -GameDir $game -RunnerDir $runner -BuildFromSource
```

Cargo скачает зависимости и соберёт вариант `coop,proxy-asi` в `target\spofy-runner`. Скрипт скопирует его в `mods` под совместимым именем `MenyooDX12.dll`. Первая сборка может занять несколько минут.

### Когда выйдет первый стабильный релиз

Для [готовой версии](https://github.com/Makedonskiyy/Spofy/releases) достаточно PowerShell 5.1 или новее. Используйте тот же скрипт без параметра сборки.

```powershell
& $installer -GameDir $game -RunnerDir $runner
```

Скрипт сверит SHA-256 архива `Spofy-vX.Y.Z-Windows-x64.zip` с данными GitHub. Он извлечёт только `bins/both/MenyooDX12.dll` и языковые файлы. Если стабильного релиза нет, установка остановится. Отдельный архив Online и корневой `dxgi.dll` для этого способа не подходят.

## 3. Проверьте результат

```text
VODKA\
├── vodka.exe
└── mods\
    ├── MenyooDX12.dll
    └── menyooStuff\
        └── languages\
            ├── ru-RU.json
            └── …
```

Сравните хеш с последней строкой вывода установщика.

```powershell
Get-FileHash -LiteralPath (Join-Path $runner 'mods\MenyooDX12.dll') -Algorithm SHA256
```

Запустите игру через раннер и нажмите **F7**. Если клавиша переназначена, проверьте `open_key` в `mods\menyooStuff\menyooConfig.ini`. [Как создать первую сессию](../README.md#первая-сессия).

**При блокировке антивирусом** прекратите установку, сохраните текст предупреждения и проверьте журнал защиты Windows. Сверьте источник и хеш файла. Оставьте защиту включённой.

## Обновление и удаление

Закройте игру и раннер. Перенесите установленную этим скриптом `mods\MenyooDX12.dll` в резервную папку вне раннера. Для удаления этого достаточно. Для обновления повторите установку с новой версией. Не удаляйте `menyooStuff`, чтобы сохранить профили, настройки и переводы. При откате сначала уберите новую DLL, затем верните предыдущую.
