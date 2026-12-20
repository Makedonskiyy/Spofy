use super::*;
use crate::update::{self, LABEL, Page, VERSION};

// Kept in the client so the very first frame works without an installed language pack.
fn strings(lang: &str) -> [&'static str; 9] {
    match lang.split('-').next().unwrap_or("") {
        "ru" => [
            "загружен",
            "Доступна новая версия",
            "Установить",
            "Пропустить",
            "Скачать вручную",
            "Загрузка обновления…",
            "Перезапустите игру",
            "Не удалось обновить",
            "Закрыть",
        ],
        "de" => [
            "geladen",
            "Neue Version verfügbar",
            "Installieren",
            "Überspringen",
            "Manueller Download",
            "Update wird geladen…",
            "Spiel neu starten",
            "Update fehlgeschlagen",
            "Schließen",
        ],
        "fr" => [
            "chargé",
            "Mise à jour disponible",
            "Installer",
            "Ignorer",
            "Télécharger manuellement",
            "Téléchargement…",
            "Relancez le jeu",
            "Échec de la mise à jour",
            "Fermer",
        ],
        "es" => [
            "cargado",
            "Nueva versión disponible",
            "Instalar",
            "Omitir",
            "Descarga manual",
            "Descargando…",
            "Reinicia el juego",
            "Error al actualizar",
            "Cerrar",
        ],
        "pt" => [
            "carregado",
            "Nova versão disponível",
            "Instalar",
            "Pular",
            "Download manual",
            "Baixando…",
            "Reinicie o jogo",
            "Falha na atualização",
            "Fechar",
        ],
        "tr" => [
            "yüklendi",
            "Yeni sürüm mevcut",
            "Yükle",
            "Atla",
            "Manuel indir",
            "İndiriliyor…",
            "Oyunu yeniden başlat",
            "Güncelleme başarısız",
            "Kapat",
        ],
        "it" => [
            "caricato",
            "Nuova versione disponibile",
            "Installa",
            "Salta",
            "Scarica manualmente",
            "Download in corso…",
            "Riavvia il gioco",
            "Aggiornamento fallito",
            "Chiudi",
        ],
        "zh" if lang == "zh-TW" => [
            "已載入",
            "有新版本可用",
            "安裝",
            "略過",
            "手動下載",
            "下載更新中…",
            "請重新啟動遊戲",
            "更新失敗",
            "關閉",
        ],
        "zh" => [
            "已加载",
            "有新版本可用",
            "安装",
            "跳过",
            "手动下载",
            "正在下载更新…",
            "请重新启动游戏",
            "更新失败",
            "关闭",
        ],
        _ => [
            "loaded",
            "New version available",
            "Install",
            "Skip",
            "Download manually",
            "Downloading update…",
            "Restart the game",
            "Update failed",
            "Close",
        ],
    }
}

impl MenyooRenderer {
    pub(in crate::render) fn draw_startup(
        &mut self,
        s: &MenyooState,
        version: &str,
        automatic: bool,
    ) {
        let page = s.startup.page;
        let [
            loaded,
            available,
            install,
            skip,
            manual,
            download,
            restart,
            failed,
            close,
        ] = strings(&s.cfg.language);
        let w = self.canvas.logical_w() as i32;
        let offer = matches!(page, Page::Offer | Page::Error);
        let navy = rgb(1, 9, 21);
        let muted = rgb(157, 164, 175);
        let title = if page == Page::Restart {
            format!("Spofy v{version}")
        } else {
            format!("Spofy v{VERSION} {loaded}")
        };
        let line = match page {
            Page::Download => download,
            Page::Restart => restart,
            _ if crate::is_proxy_mode() && !crate::hook::is_installed() => {
                match s.cfg.language.split('-').next().unwrap_or("") {
                    "ru" => "Только оверлей. Нет связи с игрой",
                    "fr" => "Interface seule. Jeu non connecté",
                    "de" => "Nur Overlay. Spiel nicht verbunden",
                    "es" => "Solo interfaz. Juego sin conexión",
                    "pt" => "Só interface. Jogo desconectado",
                    "it" => "Solo interfaccia. Gioco scollegato",
                    "tr" => "Yalnızca arayüz. Oyun bağlı değil",
                    "zh" if s.cfg.language.ends_with("TW") => "僅顯示介面，尚未連接遊戲",
                    "zh" => "仅显示界面，尚未连接游戏",
                    _ => "Overlay only. Game not connected",
                }
            }
            _ => LABEL,
        };
        let alert = if page == Page::Error {
            failed
        } else {
            available
        };
        let width = (self.text.measure(&title, BOLD, 23, true).0 + 56)
            .max(self.text.measure(alert, REG, 14, false).0 + 76)
            .max(self.text.measure(line, REG, 17, false).0 + 52)
            .max(306)
            .min(w - 36);
        let height = if offer { 144 } else { 100 };
        let x = w - width - 24;
        let y = 1080 - height - 48;
        self.panel_fill(Rect(x, y, width, height), 21., navy);
        self.panel_text(&title, x + 26, y + 34, width - 40, 23, true, INK);
        self.panel_text(line, x + 26, y + 65, width - 38, 17, false, muted);
        if !offer {
            return;
        }
        self.panel_fill(Rect(x + 20, y + 88, width - 40, 33), 16., rgb(221, 53, 53));
        self.panel_fill(Rect(x + 31, y + 99, 11, 11), 5.5, rgb(121, 1, 1));
        self.panel_text(alert, x + 49, y + 104, width - 72, 14, false, rgb(16, 3, 4));
        self.canvas.commit_dirty_region();

        let (box_rect, buttons) = update::geometry(w);
        self.panel_fill(box_rect, 30., navy);
        self.panel_outline(box_rect, 30., rgb(8, 38, 70));
        let centered = |y| Rect(box_rect.0 + 10, y - 23, box_rect.2 - 20, 46);
        self.panel_center(alert, centered(474), 36, INK);
        let versions = format!("v{VERSION} → v{version}");
        self.panel_center(&versions, centered(511), 23, muted);
        let labels = [
            if automatic { install } else { manual },
            if page == Page::Error { close } else { skip },
            manual,
        ];
        for i in 0..if automatic { 3 } else { 2 } {
            let b = buttons[i];
            let focus = if s.startup.pointing {
                s.panel.pointer.is_some_and(|p| b.hit(p))
            } else {
                s.startup.selected == i
            };
            if i < 2 {
                self.panel_fill(
                    b,
                    b.3 as f32 / 2.,
                    if i == 0 {
                        rgb(7, 40, 25)
                    } else {
                        Rgba::new(255, 255, 255, if focus { 19 } else { 10 })
                    },
                );
            }
            if focus && i != 1 {
                self.panel_outline(b, b.3 as f32 / 2., if i == 0 { GREEN } else { ACCENT });
            }
            let mut size = if i == 2 { 18 } else { 23 };
            while size > 14 && self.text.measure(labels[i], BOLD, size, true).0 > b.2 - 28 {
                size -= 1;
            }
            self.panel_center(
                labels[i],
                b,
                size,
                match i {
                    0 => rgb(53, 211, 52),
                    1 if focus => rgb(185, 192, 202),
                    1 => rgb(140, 148, 160),
                    _ => muted,
                },
            );
        }
        self.canvas.commit_dirty_region();
        if s.startup.pointing
            && !s.panel.native_cursor
            && s.cfg.mouse_support
            && !s.using_controller
        {
            self.panel_cache
                .draw_cursor(&mut self.canvas, s.panel.pointer);
        }
    }
}
