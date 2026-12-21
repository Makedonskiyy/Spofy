[← Spofy Trainer + Online](../README.md)

[English](INSTALL.md) / [Русский](INSTALL.ru.md) / [Français](INSTALL.fr.md) / [Español](INSTALL.es.md) / [Deutsch](INSTALL.de.md) / [Português](INSTALL.pt-BR.md) / [Italiano](INSTALL.it.md) / **Türkçe** / [简体中文](INSTALL.zh-CN.md) / [繁體中文](INSTALL.zh-TW.md)

# PC’de arkadaşlarla GTA 6 oynamak için Spofy kurulumu

> v4.6.1 sürümünden itibaren Windows istemcisi GTA VI 1.0.2.1 adres haritasını ve kataloğunu içerir. Ana menüde oyun bağlantısını kontrol edin. Yalnızca arayüz modunda araç oluşturma ve birlikte oynama kullanılamaz.
>
> `mods` / v4.5.0 → Both / v4.6.0+ → Both, Trainer, Online

Spofy, Grand Theft Auto VI için oyun içi ayarlar ve çevrimiçi eşli oyun sunan resmî olmayan bir moddur. Bu rehberde modu Windows’a kurmayı, özel bir oturum oluşturmayı ve kısa bir kodla arkadaşlarını davet etmeyi öğrenebilirsin.

**[Windows x64 sürümünü indir](https://github.com/Makedonskiyy/Spofy/releases/latest)** Windows x64, oyun dosyaları ve ayrı bir başlatıcı gerekir. Yükleyici oyun klasörünü yalnızca okur ve modu başlatıcının `mods` klasörüne kurar.

## Hangi paketi indirmeliyim?

**`Spofy-v…-Windows-x64.zip`** — 2–5 kişi için her bilgisayara tam Windows ZIP paketini kurup **Both** seçeneğini seçin. Bir kişi oda açar, diğerleri kodla katılır. VPS gerekmez.

- [`Spofy-Online-v…-Windows-x64.zip`](DEDICATED_SERVERS.md#1-windows-x64) — Windows için çevrimiçi başlatıcı ve özel sunucu.
- [`spofy-server`](HOSTING.md#dedicated-server) — SQLite ve Lua destekli kalıcı sunucu.
- [`spofy-relay`](RELAY_HOSTING.md) — Odayı kodla bulur ve doğrudan bağlantı kurulamazsa verileri iletir.

[Linux VPS kurulumu ve kontrolü](HOSTING.md) / Intel & AMD → `x86_64` / ARM64 → `aarch64`.

## Yapay zekâ aracısıyla kurulum

```text
Kararlı sürümü ve paketi (Both, Trainer veya Online) düğmelerle ya da numaralı listeyle seçmemi iste.
Bu kılavuza göre Spofy’ı kur. Başlatıcının adını, sürümünü ve her iki klasörün yolunu sor. Bilgisayarımda arama yapmadan, araç yüklemeden veya derlemeden önce izin iste. x64 DLL desteğini doğrula.
https://raw.githubusercontent.com/Makedonskiyy/Spofy/main/skills/install-spofy/SKILL.md
```

[SKILL.md](../skills/install-spofy/SKILL.md) / [Install-Spofy.ps1](../skills/install-spofy/scripts/Install-Spofy.ps1)

## 1. Bilgisayarı hazırlayın

Oyunu ve başlatıcıyı kapatın. Tam ZIP paketini açıp `Install-Spofy.cmd` dosyasını çalıştırın. Aşağıdaki yöntem için kaynak kod ZIP dosyasını açın ve kök klasörde PowerShell 5.1+ başlatın. Rust ve Build Tools yalnızca yerel derleme için gereklidir.

[ZIP](https://github.com/Makedonskiyy/Spofy/archive/refs/heads/main.zip) / [Rust](https://rustup.rs/) / [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

```powershell
git clone https://github.com/Makedonskiyy/Spofy.git
cd Spofy
```

## 2. Örnek yolları kendi klasörlerinizle değiştirin

```powershell
$installer = '.\skills\install-spofy\scripts\Install-Spofy.ps1'
$setup = @{
    Edition   = 'Both'  # Both | Trainer | Online
    ReleaseTag = 'latest'  # latest | v4.6.1
    GameDir   = 'D:\Games\GTA VI\Game'
    RunnerDir = 'E:\Tools\VODKA'
}
```

`GameDir` içinde `.rpf` dosyaları, `RunnerDir` içinde `vodka.exe` bulunur. **VODKA kullanıyorsanız sonraki bloğu atlayın.** Başka bir başlatıcı için kullandığınız sürümün mevcut `mods` alt klasöründen x64 DLL dosyaları yüklediğini belgelerden veya günlükten doğrulayın. Ardından gerçek çalıştırılabilir dosya adını girin. Emin değilseniz durun.

```powershell
$setup.RunnerExe = 'Other Runner.exe'
$setup.ConfirmModsSupport = $true
```

İndirme veya kurulum yapmadan hedefi kontrol edin. Çakışma olursa DLL dosyasının hangi moda ait olduğunu belirleyin ve eski modu `mods` dışında yedekleyin. Diğer kütüphaneleri taşımayın.

```powershell
& $installer @setup -WhatIf
```

## 3. Trainer + Online kurulumu

Yükleyici SHA-256 değerini doğrular. Sonraki güncellemeler için Spofy içinde “Yükle” seçeneğini seçin ve oyunu yeniden başlatın.

```powershell
& $installer @setup
```

<details><summary>İsteğe bağlı yerel derleme</summary>

Oyunu ve başlatıcıyı kapatın. `x86_64-pc-windows-msvc` için kararlı Rust 1.88+ sürümünü kurun. C++ ile masaüstü geliştirme iş yükünden MSVC x64 ve Windows SDK bileşenlerini yükleyin. ZIP dosyasını iki klasörün dışında bir yere çıkartın veya depoyu Git ile klonlayın. `Cargo.toml` klasöründe Developer PowerShell for VS açın.

```powershell
$setup.Remove('ReleaseTag')
& $installer @setup -BuildFromSource
```

</details>

## 4. Özet değerini yükleyicinin çıktısıyla karşılaştırın

```powershell
Get-FileHash -LiteralPath (Join-Path $setup.RunnerDir 'mods\Spofy.dll') -Algorithm SHA256
```

Oyunu başlatıcıdan açın. **F7** veya **RB/R1 + yön tuşlarında aşağı** kombinasyonunu kullanın. **Online** bölümünde özel oturum oluşturup kodu paylaşın. Arkadaşınız aynı sürümle kod üzerinden katılmalıdır. Menü açılmazsa `mods\Spofy\spofy_proxy.log` dosyasına bakın.

main sürümlerinde Online için **F5** tuşuna basın veya **RB/R1** düğmesini basılı tutup **yön tuşlarında sağa** basın.

**Güncelleme veya kaldırma.** İki programı da kapatın ve `mods\Spofy.dll` dosyasını başlatıcı klasörünün dışına taşıyın. Ayarlar ve çeviriler için `Spofy` klasörünü saklayın. Güncellemek için yeni sürümle kurulumu tekrarlayın.

> [!WARNING]
> Antivirüs bir dosyayı engellerse durun, koruma geçmişini ve dosyanın kaynağını kontrol edin. Korumayı açık tutun.

---

Rockstar Games veya Take-Two Interactive ile bağlantısı olmayan bağımsız, resmî olmayan bir projedir. [MIT](../LICENSE)
