//! Object editor and flight HUD. Coordinates are in the shared 1080-unit canvas.
use super::*;
use crate::hook::SpoonerAimState;
const TEXT: MenuFont = MenuFont::HudText;
const BOLD: MenuFont = MenuFont::PlayerName;
const SURFACE: Rgba = Rgba::new(4, 7, 12, 222);
const INK: Rgba = Rgba::new(247, 249, 253, 255);
const SOFT: Rgba = Rgba::new(192, 201, 216, 255);
const BLUE: Rgba = Rgba::new(79, 181, 255, 255);

impl MenyooRenderer {
    pub(super) fn flight_hud(&mut self, state: &MenyooState) {
        let ru = state.cfg.language.starts_with("ru");
        let labels = if ru {
            ["Полёт", "Высота", "Ускорение", "Выход"]
        } else {
            ["Move", "Height", "Boost", "Exit"]
        };
        let key = |slot| {
            let code = state.freecam_vk(slot);
            if code == 0 {
                String::new()
            } else {
                crate::config::vk_name(code)
            }
        };
        let movement = format!("{} {} {} {}", key(0), key(2), key(1), key(3));
        let height = format!("{} {}", key(4), key(5));
        self.editor_hints(
            &[
                (movement.trim(), labels[0]),
                (height.trim(), labels[1]),
                (&key(6), labels[2]),
                (&key(7), labels[3]),
            ],
            0,
        );
    }
    fn editor_hints(&mut self, keys: &[(&str, &str)], reserved: i32) {
        let cw = self.canvas.logical_w() as i32;
        let mut widths = [(0, 0); 10];
        let mut total = 8;
        let mut count = 0;
        for ((key, label), item) in keys.iter().zip(&mut widths) {
            if key.is_empty() {
                continue;
            }
            let key_w = (self.text.measure(key, BOLD, 15, true).0 + 18).max(28);
            let label_w = self.text.measure(label, TEXT, 16, false).0;
            let w = key_w + label_w + 28;
            if total + w > cw - 48 - reserved * 2 {
                break;
            }
            *item = (key_w, label_w);
            total += w;
            count += 1;
        }
        if count == 0 {
            return;
        }
        let y = CANVAS_H as i32 - 78;
        let mut x = (cw - total) / 2;
        self.canvas.fill_rounded_rect(x, y, total, 50, 16., SURFACE);
        x += 12;
        for ((key, label), (kw, lw)) in keys.iter().zip(widths) {
            if kw == 0 {
                continue;
            }
            self.canvas
                .fill_rounded_rect(x, y + 11, kw, 28, 8., Rgba::new(255, 255, 255, 28));
            self.line_text(key, x, y + 25, kw, 15, BOLD, true, INK, true);
            self.line_text(label, x + kw + 9, y + 25, lw, 16, TEXT, false, SOFT, false);
            x += kw + lw + 28;
        }
    }

    pub(super) fn editor_label(&mut self, text: &str, cy: i32, color: Rgba) {
        let fit = fit_text_ellipsis(&mut self.text, text, BOLD, 18, true, 456);
        let width = self.text.measure(&fit, BOLD, 18, true).0 + 54;
        let x = (self.canvas.logical_w() as i32 - width) / 2;
        self.canvas
            .fill_rounded_rect(x, cy - 21, width, 42, 21., SURFACE);
        self.canvas
            .fill_circle((x + 21) as f32, cy as f32, 5., color);
        self.line_text(&fit, x + 34, cy, width - 48, 18, BOLD, true, INK, false);
    }

    pub(super) fn draw_spooner_hud(&mut self, state: &MenyooState) {
        let aim = crate::hook::spooner_aim_snapshot();
        if aim.spooner_cam_active {
            self.editor_camera(state, &aim);
            return;
        }
        let hud = crate::hook::spooner_hud_snapshot();
        let ru = state.cfg.language.starts_with("ru");
        let (obj, cam) = if ru {
            ("Объект", "Редактор объектов")
        } else {
            ("Object", "Object editor")
        };
        let label = if hud.pending_spawn {
            if ru {
                "Загрузка объекта…"
            } else {
                "Loading object…"
            }
            .to_owned()
        } else if hud.total_count == 0 {
            cam.to_owned()
        } else {
            let mode = match (hud.attached, hud.frozen, hud.invincible, ru) {
                (true, _, _, true) => "Привязан",
                (true, _, _, false) => "Attached",
                (_, true, _, true) => "Закреплён",
                (_, true, _, false) => "Frozen",
                (_, _, true, true) => "Неуязвим",
                (_, _, true, false) => "Invincible",
                (_, _, _, true) => "Свободен",
                _ => "Dynamic",
            };
            format!(
                "{obj} {}/{}   {mode}",
                hud.selected_idx.saturating_add(1),
                hud.total_count
            )
        };
        self.editor_label(
            &label,
            if state.cfg.display_compass || crate::coop::is_active() {
                120
            } else {
                52
            },
            BLUE,
        );
        if !state.is_open && state.cfg.show_instructional {
            let labels = if ru {
                ["Сдвиг", "Высота", "Поворот", "Удалить"]
            } else {
                ["Move", "Height", "Rotate", "Delete"]
            };
            self.editor_hints(
                &[
                    ("I J K L", labels[0]),
                    ("U O", labels[1]),
                    ("N M", labels[2]),
                    ("Del", labels[3]),
                ],
                0,
            );
        }
    }

    pub(super) fn editor_camera(&mut self, state: &MenyooState, aim: &SpoonerAimState) {
        let cw = self.canvas.logical_w() as i32;
        let (cx, cy) = (cw / 2, CANVAS_H as i32 / 2);
        let ru = state.cfg.language.starts_with("ru");
        let active = aim.dragging || aim.hovered_ptr != 0;
        let color = if aim.dragging {
            BLUE
        } else if active {
            Rgba::new(74, 214, 155, 255)
        } else {
            INK
        };
        if aim.obb_valid && state.spooner_box {
            for (a, b) in [
                (0, 1),
                (2, 3),
                (0, 2),
                (1, 3),
                (4, 5),
                (6, 7),
                (4, 6),
                (5, 7),
                (0, 4),
                (1, 5),
                (2, 6),
                (3, 7),
            ] {
                let p = aim.obb_corners_2d[a];
                let q = aim.obb_corners_2d[b];
                if p.iter().chain(&q).all(|n| n.is_finite() && n.abs() < 8.) {
                    self.canvas.draw_line(
                        p[0] * cw as f32,
                        p[1] * CANVAS_H as f32,
                        q[0] * cw as f32,
                        q[1] * CANVAS_H as f32,
                        1.6,
                        if aim.preview_active { BLUE } else { color },
                    );
                }
            }
        }
        self.canvas
            .stroke_circle(cx as f32, cy as f32, 10., 4., SURFACE);
        self.canvas
            .stroke_circle(cx as f32, cy as f32, 10., 2., color);
        self.canvas
            .fill_circle(cx as f32, cy as f32, if active { 4. } else { 2. }, color);
        if active {
            let target = match (aim.hovered_kind, ru) {
                (1, true) => "Транспорт",
                (1, false) => "Vehicle",
                (2, true) => "Персонаж",
                (2, false) => "Ped",
                (_, true) => "Объект",
                _ => "Object",
            };
            let name = if aim.hovered_name.is_empty() {
                target
            } else {
                aim.hovered_name.as_str()
            };
            let text = if aim.dragging && aim.drag_dist.is_finite() {
                format!(
                    "{}   {:.1} {}",
                    name,
                    aim.drag_dist,
                    if ru { "м" } else { "m" }
                )
            } else {
                name.to_owned()
            };
            self.editor_label(&text, cy + 54, color);
        }
        self.canvas.commit_dirty_region();
        if !state.is_open {
            let labels = if ru {
                ["Объекты", "Персонажи", "Транспорт"]
            } else {
                ["Objects", "Peds", "Vehicles"]
            };
            let x = cw - 32 - 266;
            let y = 28;
            self.canvas.fill_rounded_rect(x, y, 266, 126, 17., SURFACE);
            let title = if ru {
                "Редактор объектов"
            } else {
                "Object editor"
            };
            self.line_text(title, x + 18, y + 24, 184, 18, BOLD, true, INK, false);
            self.line_text(
                &aim.total_count.to_string(),
                x + 204,
                y + 24,
                48,
                18,
                BOLD,
                true,
                BLUE,
                true,
            );
            for (i, n) in [aim.objects_count, aim.peds_count, aim.vehicles_count]
                .iter()
                .enumerate()
            {
                let ay = y + 55 + i as i32 * 26;
                self.line_text(labels[i], x + 18, ay, 160, 16, TEXT, false, SOFT, false);
                self.line_text(&n.to_string(), x + 204, ay, 48, 16, BOLD, true, INK, true);
            }
            self.canvas.commit_dirty_region();
        }
        if (!state.is_open || aim.preview_active) && state.cfg.show_instructional {
            let exit = if state.cfg.detached_cam_hotkey_vk == 0 {
                String::new()
            } else {
                crate::config::vk_name(state.cfg.detached_cam_hotkey_vk)
            };
            let l = if ru {
                [
                    "Отмена",
                    "Создать",
                    "В избранное",
                    "Поворот",
                    "Наклон",
                    "Дистанция",
                    "Свойства",
                    "Меню",
                    "Переместить",
                    "Копия",
                    "Удалить",
                    "Метка",
                    "В базу",
                    "Выйти",
                    "ЛКМ",
                    "ПКМ",
                    "Колесо",
                    "Alt + колесо",
                    "Из базы",
                ]
            } else {
                [
                    "Cancel",
                    "Spawn",
                    "Favourite",
                    "Rotate",
                    "Pitch",
                    "Distance",
                    "Properties",
                    "Menu",
                    "Hold to move",
                    "Copy",
                    "Delete",
                    "Marker",
                    "Save",
                    "Exit",
                    "LMB",
                    "RMB",
                    "Wheel",
                    "Alt + wheel",
                    "Unsave",
                ]
            };
            let reserve = if state.speedo_should_draw() { 254 } else { 0 };
            if aim.preview_active {
                self.editor_hints(
                    &[("Bksp", l[0]), ("Enter", l[1]), ("B", l[2]), ("Q E", l[3])],
                    reserve,
                );
            } else if aim.dragging {
                self.editor_hints(
                    &[
                        ("Q E", l[3]),
                        (l[16], l[4]),
                        (l[17], l[5]),
                        (l[15], l[6]),
                        ("F", l[7]),
                        (&exit, l[13]),
                    ],
                    reserve,
                );
            } else {
                self.editor_hints(
                    &[
                        (l[14], l[8]),
                        (l[15], l[6]),
                        ("C", l[9]),
                        ("Del", l[10]),
                        ("M", l[11]),
                        ("Up", if aim.hovered_in_db { l[18] } else { l[12] }),
                        ("F", l[7]),
                        (&exit, l[13]),
                    ],
                    reserve,
                );
            }
        }
    }
}
