[← Spofy Trainer + Online](../README.md)

[English](INSTALL.md) / [Русский](INSTALL.ru.md) / [Français](INSTALL.fr.md) / [Español](INSTALL.es.md) / [Deutsch](INSTALL.de.md) / [Português](INSTALL.pt-BR.md) / **Italiano** / [Türkçe](INSTALL.tr.md) / [简体中文](INSTALL.zh-CN.md) / [繁體中文](INSTALL.zh-TW.md)

# Come installare Spofy per giocare a GTA 6 online su PC

> Dalla v4.6.1 il client Windows include la mappa degli indirizzi e il catalogo per GTA VI 1.0.2.1. Verifica l’integrazione nel menu principale. In modalità solo interfaccia non puoi creare veicoli né giocare in cooperativa.
>
> `mods` / v4.5.0 → Both / v4.6.0+ → Both, Trainer, Online

Spofy è una mod non ufficiale per Grand Theft Auto VI che include un trainer e una modalità cooperativa online. Questa guida spiega come installarla su Windows, creare una sessione privata e invitare gli amici con un breve codice.

**[Scarica per Windows x64](https://github.com/Makedonskiyy/Spofy/releases/latest)** Servono Windows x64, i file del gioco e un launcher separato. Il programma legge la cartella del gioco e installa la mod in `mods` nel launcher.

## Quale pacchetto scaricare?

**`Spofy-v…-Windows-x64.zip`** — Per giocare con 2–5 amici, installate lo ZIP completo per Windows su ogni PC e scegliete **Both**. Una persona crea la stanza, le altre entrano con il codice. Il VPS è facoltativo.

- [`Spofy-Online-v…-Windows-x64.zip`](DEDICATED_SERVERS.md#1-windows-x64) — Launcher online e server dedicato per Windows.
- [`spofy-server`](HOSTING.md#dedicated-server) — Server persistente con SQLite e Lua.
- [`spofy-relay`](RELAY_HOSTING.md) — Trova la stanza tramite codice e inoltra i dati se la connessione diretta fallisce.

[Installazione e verifica su VPS Linux](HOSTING.md) / Intel & AMD → `x86_64` / ARM64 → `aarch64`.

## Installazione con un agente IA

```text
Fammi scegliere una versione stabile e un’edizione (Both, Trainer o Online) con pulsanti o una lista numerata.
Installa Spofy seguendo questa guida. Chiedi nome e versione del launcher ed entrambi i percorsi. Chiedi il permesso prima di cercare sul PC, installare strumenti o compilare. Verifica il supporto per DLL x64.
https://raw.githubusercontent.com/Makedonskiyy/Spofy/main/skills/install-spofy/SKILL.md
```

[SKILL.md](../skills/install-spofy/SKILL.md) / [Install-Spofy.ps1](../skills/install-spofy/scripts/Install-Spofy.ps1)

## 1. Preparare il PC

Chiudi il gioco e il launcher. Estrai lo ZIP completo ed esegui `Install-Spofy.cmd`. Per il metodo seguente estrai lo ZIP del codice sorgente e apri PowerShell 5.1+ nella cartella principale. Rust e Build Tools servono solo per compilare.

[ZIP](https://github.com/Makedonskiyy/Spofy/archive/refs/heads/main.zip) / [Rust](https://rustup.rs/) / [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

```powershell
git clone https://github.com/Makedonskiyy/Spofy.git
cd Spofy
```

## 2. Sostituire entrambi i percorsi di esempio

```powershell
$installer = '.\skills\install-spofy\scripts\Install-Spofy.ps1'
$setup = @{
    Edition   = 'Both'  # Both | Trainer | Online
    ReleaseTag = 'latest'  # latest | v4.6.1
    GameDir   = 'D:\Games\GTA VI\Game'
    RunnerDir = 'E:\Tools\VODKA'
}
```

`GameDir` contiene i file `.rpf` e `RunnerDir` contiene `vodka.exe`. **Con VODKA salta il prossimo blocco.** Per un altro launcher, verifica nella documentazione o nel registro che la tua versione carichi DLL x64 dalla sottocartella `mods` esistente. Solo allora inserisci il vero nome dell’eseguibile. In caso di dubbi, fermati.

```powershell
$setup.RunnerExe = 'Other Runner.exe'
$setup.ConfirmModsSupport = $true
```

Verifica la destinazione senza scaricare o installare file. Se c’è un conflitto, identifica la DLL prima di salvare la vecchia mod fuori da `mods`. Non spostare librerie di altri programmi.

```powershell
& $installer @setup -WhatIf
```

## 3. Installa Trainer + Online

Il programma verifica SHA-256. Per gli aggiornamenti successivi seleziona «Installa» in Spofy e riavvia il gioco.

```powershell
& $installer @setup
```

<details><summary>Compilazione locale facoltativa</summary>

Chiudi il gioco e il launcher. Installa Rust stabile 1.88+ per `x86_64-pc-windows-msvc`, MSVC x64 e Windows SDK tramite il carico di lavoro Sviluppo di applicazioni desktop con C++. Estrai lo ZIP fuori da entrambe le cartelle o clona il repository con Git. Apri Developer PowerShell for VS nella cartella di `Cargo.toml`.

```powershell
$setup.Remove('ReleaseTag')
& $installer @setup -BuildFromSource
```

</details>

## 4. Confrontare l’hash con il risultato dell’installazione

```powershell
Get-FileHash -LiteralPath (Join-Path $setup.RunnerDir 'mods\Spofy.dll') -Algorithm SHA256
```

Avvia il gioco dal launcher. Premi **F7** o **RB/R1 + giù sulla croce direzionale**. In **Online**, crea una sessione privata e condividi il codice. Il tuo amico deve usare la stessa versione e accedere con il codice. Se il menu non si apre, consulta `mods\Spofy\spofy_proxy.log`.

Nelle build di main, apri Online con **F5** oppure tieni premuto **RB/R1** e premi **destra sulla croce direzionale**.

**Aggiornamento o rimozione.** Chiudi entrambi i programmi e sposta `mods\Spofy.dll` fuori dal launcher. Conserva `Spofy` con le impostazioni e le traduzioni. Per aggiornare, ripeti l’installazione con la nuova versione.

> [!WARNING]
> Se l’antivirus blocca un file, fermati e controlla la cronologia della protezione e la provenienza del file. Lascia attiva la protezione.

---

Progetto indipendente e non ufficiale, senza affiliazione con Rockstar Games o Take-Two Interactive. [MIT](../LICENSE)
