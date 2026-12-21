[← Spofy Trainer + Online](../README.md)

[English](INSTALL.md) / [Русский](INSTALL.ru.md) / [Français](INSTALL.fr.md) / [Español](INSTALL.es.md) / [Deutsch](INSTALL.de.md) / **Português** / [Italiano](INSTALL.it.md) / [Türkçe](INSTALL.tr.md) / [简体中文](INSTALL.zh-CN.md) / [繁體中文](INSTALL.zh-TW.md)

# Como instalar o Spofy para jogar GTA 6 online no PC

> A partir da v4.6.1 o cliente Windows inclui o mapa de endereços e o catálogo para GTA VI 1.0.2.1. Confira a integração no menu principal. O modo de interface isolada não permite criar veículos nem jogar em modo cooperativo.
>
> `mods` / v4.5.0 → Both / v4.6.0+ → Both, Trainer, Online

O Spofy é um mod não oficial para Grand Theft Auto VI com um menu de opções de jogo e um modo cooperativo online. Veja como instalar o mod no Windows, criar uma sessão privada e convidar amigos com um código curto.

**[Baixar para Windows x64](https://github.com/Makedonskiyy/Spofy/releases/latest)** Você precisa do Windows x64, dos arquivos do jogo e de um inicializador separado. O instalador apenas lê a pasta do jogo e grava o mod na pasta `mods` do inicializador.

## Qual pacote baixar?

**`Spofy-v…-Windows-x64.zip`** — Para jogar com 2–5 amigos, use o ZIP completo do Windows em cada PC e escolha **Both**. Uma pessoa cria a sala e as outras entram com o código. Não é necessário alugar um VPS.

- [`Spofy-Online-v…-Windows-x64.zip`](DEDICATED_SERVERS.md#1-windows-x64) — Inicializador online e servidor dedicado para Windows.
- [`spofy-server`](HOSTING.md#dedicated-server) — Servidor persistente com SQLite e Lua.
- [`spofy-relay`](RELAY_HOSTING.md) — Localiza a sala pelo código e retransmite os dados se a conexão direta falhar.

[Instalação e testes em um VPS Linux](HOSTING.md) / Intel & AMD → `x86_64` / ARM64 → `aarch64`.

## Instalação com um agente de IA

```text
Peça que eu escolha uma versão estável e uma edição (Both, Trainer ou Online) com botões ou uma lista numerada.
Instale o Spofy seguindo este guia. Pergunte o nome e a versão do inicializador e os dois caminhos. Peça autorização antes de pesquisar no PC, instalar ferramentas ou compilar. Verifique o suporte a DLLs x64.
https://raw.githubusercontent.com/Makedonskiyy/Spofy/main/skills/install-spofy/SKILL.md
```

[SKILL.md](../skills/install-spofy/SKILL.md) / [Install-Spofy.ps1](../skills/install-spofy/scripts/Install-Spofy.ps1)

## 1. Preparar o PC

Feche o jogo e o inicializador. Extraia o ZIP completo e execute `Install-Spofy.cmd`. Para o método abaixo, extraia o ZIP do código-fonte e abra o PowerShell 5.1+ na raiz. Rust e Build Tools são necessários apenas para compilar.

[ZIP](https://github.com/Makedonskiyy/Spofy/archive/refs/heads/main.zip) / [Rust](https://rustup.rs/) / [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

```powershell
git clone https://github.com/Makedonskiyy/Spofy.git
cd Spofy
```

## 2. Substituir os dois caminhos de exemplo

```powershell
$installer = '.\skills\install-spofy\scripts\Install-Spofy.ps1'
$setup = @{
    Edition   = 'Both'  # Both | Trainer | Online
    ReleaseTag = 'latest'  # latest | v4.6.1
    GameDir   = 'D:\Games\GTA VI\Game'
    RunnerDir = 'E:\Tools\VODKA'
}
```

`GameDir` contém arquivos `.rpf` e `RunnerDir` contém `vodka.exe`. **Se usar o VODKA, pule o próximo bloco.** Para outro inicializador, confirme na documentação ou no log que sua versão carrega DLLs x64 da subpasta `mods` existente. Só então informe o nome real do executável. Se houver dúvidas, pare.

```powershell
$setup.RunnerExe = 'Other Runner.exe'
$setup.ConfirmModsSupport = $true
```

Confira o destino sem baixar nem instalar arquivos. Se houver conflito, identifique a DLL antes de salvar o mod antigo fora de `mods`. Não mova bibliotecas de terceiros.

```powershell
& $installer @setup -WhatIf
```

## 3. Instalar Trainer + Online

O instalador verifica o SHA-256. Para futuras atualizações, selecione “Instalar” no Spofy e reinicie o jogo.

```powershell
& $installer @setup
```

<details><summary>Compilação local opcional</summary>

Feche o jogo e o inicializador. Instale o Rust estável 1.88+ para `x86_64-pc-windows-msvc`, o MSVC x64 e o Windows SDK com a carga de trabalho Desenvolvimento para desktop com C++. Extraia o ZIP fora das duas pastas ou clone o repositório com Git. Abra o Developer PowerShell for VS na pasta de `Cargo.toml`.

```powershell
$setup.Remove('ReleaseTag')
& $installer @setup -BuildFromSource
```

</details>

## 4. Comparar o hash com a saída do instalador

```powershell
Get-FileHash -LiteralPath (Join-Path $setup.RunnerDir 'mods\Spofy.dll') -Algorithm SHA256
```

Inicie o jogo pelo inicializador. Pressione **F7** ou **RB/R1 + direcional para baixo**. Em **Online**, crie uma sessão privada e compartilhe o código. Seu amigo precisa da mesma versão e deve entrar pelo código. Se o menu não abrir, consulte `mods\Spofy\spofy_proxy.log`.

Nas versões da branch main, abra Online com **F5** ou segure **RB/R1** e pressione **direita no direcional**.

**Atualizar ou remover.** Feche os dois programas e mova `mods\Spofy.dll` para fora da pasta do inicializador. Mantenha `Spofy` para preservar configurações e traduções. Para atualizar, repita a instalação com a nova versão.

> [!WARNING]
> Se o antivírus bloquear um arquivo, pare e verifique o histórico de proteção e a origem do arquivo. Mantenha a proteção ativada.

---

Projeto independente e não oficial, sem vínculo com a Rockstar Games ou a Take-Two Interactive. [MIT](../LICENSE)
