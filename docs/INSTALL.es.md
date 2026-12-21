[← Spofy Trainer + Online](../README.md)

[English](INSTALL.md) / [Русский](INSTALL.ru.md) / [Français](INSTALL.fr.md) / **Español** / [Deutsch](INSTALL.de.md) / [Português](INSTALL.pt-BR.md) / [Italiano](INSTALL.it.md) / [Türkçe](INSTALL.tr.md) / [简体中文](INSTALL.zh-CN.md) / [繁體中文](INSTALL.zh-TW.md)

# Cómo instalar Spofy para jugar a GTA 6 en línea en PC

> Desde la v4.6.1 el cliente de Windows incluye el mapa de direcciones y el catálogo para GTA VI 1.0.2.1. Comprueba la integración en el menú principal. En modo de solo interfaz no se pueden generar vehículos ni jugar en cooperativo.
>
> `mods` / v4.5.0 → Both / v4.6.0+ → Both, Trainer, Online

Spofy es un mod no oficial de Grand Theft Auto VI que incluye un menú de trucos y un modo cooperativo en línea. Aprende a instalarlo en Windows, crear una partida privada e invitar a tus amigos con un código corto.

**[Descargar para Windows x64](https://github.com/Makedonskiyy/Spofy/releases/latest)** Necesitas Windows x64, los archivos del juego y un lanzador independiente. El instalador solo lee la carpeta del juego y coloca el mod en `mods` del lanzador.

## ¿Qué paquete descargo?

**`Spofy-v…-Windows-x64.zip`** — Para 2–5 amigos, usen el ZIP completo de Windows en cada PC y elijan **Both**. Uno crea la sala y los demás entran con el código. No hace falta un VPS.

- [`Spofy-Online-v…-Windows-x64.zip`](DEDICATED_SERVERS.md#1-windows-x64) — Lanzador de juego en línea y servidor dedicado para Windows.
- [`spofy-server`](HOSTING.md#dedicated-server) — Servidor persistente con SQLite y Lua.
- [`spofy-relay`](RELAY_HOSTING.md) — Permite localizar salas por código y retransmite datos si falla la conexión directa.

[Instalación y pruebas en un VPS Linux](HOSTING.md) / Intel & AMD → `x86_64` / ARM64 → `aarch64`.

## Instalación con un agente de IA

```text
Pídeme que elija una versión estable y una edición (Both, Trainer u Online) con botones o una lista numerada.
Instala Spofy con esta guía. Pregunta por el nombre y la versión del lanzador y por ambas rutas. Pide permiso antes de buscar en mi PC, instalar herramientas o compilar. Comprueba si admite DLL x64.
https://raw.githubusercontent.com/Makedonskiyy/Spofy/main/skills/install-spofy/SKILL.md
```

[SKILL.md](../skills/install-spofy/SKILL.md) / [Install-Spofy.ps1](../skills/install-spofy/scripts/Install-Spofy.ps1)

## 1. Preparar el equipo

Cierra el juego y el lanzador. Extrae el ZIP completo y ejecuta `Install-Spofy.cmd`. Para el método siguiente, extrae el ZIP del código fuente y abre PowerShell 5.1+ en la raíz. Solo necesitas Rust y Build Tools si vas a compilar.

[ZIP](https://github.com/Makedonskiyy/Spofy/archive/refs/heads/main.zip) / [Rust](https://rustup.rs/) / [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

```powershell
git clone https://github.com/Makedonskiyy/Spofy.git
cd Spofy
```

## 2. Sustituir las dos rutas de ejemplo

```powershell
$installer = '.\skills\install-spofy\scripts\Install-Spofy.ps1'
$setup = @{
    Edition   = 'Both'  # Both | Trainer | Online
    ReleaseTag = 'latest'  # latest | v4.6.1
    GameDir   = 'D:\Games\GTA VI\Game'
    RunnerDir = 'E:\Tools\VODKA'
}
```

`GameDir` contiene los archivos `.rpf` y `RunnerDir` contiene `vodka.exe`. **Si usas VODKA, omite el siguiente bloque.** Para otro lanzador, verifica en su documentación o registro que tu versión carga DLL x64 desde la subcarpeta `mods` existente. Solo entonces introduce el nombre real del ejecutable. Si hay dudas, detente.

```powershell
$setup.RunnerExe = 'Other Runner.exe'
$setup.ConfirmModsSupport = $true
```

Comprueba el destino sin descargar ni instalar nada. En caso de conflicto, identifica la DLL antes de guardar una copia del mod anterior fuera de `mods`. No muevas bibliotecas de terceros.

```powershell
& $installer @setup -WhatIf
```

## 3. Instalar Trainer + Online

El instalador verifica SHA-256. Para futuras actualizaciones, selecciona «Instalar» en Spofy y reinicia el juego.

```powershell
& $installer @setup
```

<details><summary>Compilación local opcional</summary>

Cierra el juego y el lanzador. Instala Rust estable 1.88+ para `x86_64-pc-windows-msvc`, MSVC x64 y Windows SDK con la carga de trabajo Desarrollo para el escritorio con C++. Extrae el ZIP fuera de ambas carpetas o clona el repositorio con Git. Abre Developer PowerShell for VS junto a `Cargo.toml`.

```powershell
$setup.Remove('ReleaseTag')
& $installer @setup -BuildFromSource
```

</details>

## 4. Comparar el hash con el resultado del instalador

```powershell
Get-FileHash -LiteralPath (Join-Path $setup.RunnerDir 'mods\Spofy.dll') -Algorithm SHA256
```

Inicia el juego desde el lanzador. Pulsa **F7** o **RB/R1 + abajo en la cruceta**. En **Online**, crea una sesión privada y comparte el código. Tu amigo debe usar la misma versión y unirse por código. Si el menú no se abre, revisa `mods\Spofy\spofy_proxy.log`.

En las versiones de main, abre Online con **F5** o mantén pulsado **RB/R1** y pulsa **derecha en la cruceta**.

**Actualizar o desinstalar.** Cierra ambos programas y mueve `mods\Spofy.dll` fuera del lanzador. Conserva `Spofy` para mantener los ajustes y traducciones. Para actualizar, repite la instalación con la nueva versión.

> [!WARNING]
> Si el antivirus bloquea un archivo, detente y comprueba el historial de protección y el origen del archivo. Mantén la protección activada.

---

Proyecto independiente y no oficial, sin afiliación con Rockstar Games ni Take-Two Interactive. [MIT](../LICENSE)
