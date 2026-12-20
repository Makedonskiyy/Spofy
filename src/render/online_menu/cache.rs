//! An opaque Online page already occupies the main canvas. Preserve only the small
//! patch under the software pointer so motion within a control needs no page redraw.
use super::*;
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(Default)]
pub(in crate::render) struct PanelCache {
    pub(super) key: Option<u64>,
    pub(super) loading: bool,
    pub(super) notices: u64,
    pub(super) selection: Option<(usize, usize)>,
    mouse: Option<(i32, i32)>,
    rect: Option<[usize; 4]>,
    under: Vec<u32>,
}

pub(super) fn surface_key(
    s: &MenyooState,
    items: &[MenuItem],
    quick: &[MenuItem],
    g: &Layout,
    mouse: Option<(i32, i32)>,
    hud: &crate::coop::CoopHudSnapshot,
    phase: f32,
) -> u64 {
    let mut h = DefaultHasher::new();
    (
        page_idx(s.current_sub),
        // Active row and visible window are compared separately for partial repaint.
        s.panel.first,
        s.coop_selected_peer_id,
        s.using_controller,
        state_use_playstation_glyphs(s),
        s.cfg.show_instructional,
        s.panel.reveal,
        &s.cfg.language,
        &s.cfg.coop_player_name,
        &s.cfg.coop_lobby_name,
        s.cfg.coop_story_party_size,
    )
        .hash(&mut h);
    (
        hud.active,
        &hud.lobby_name,
        hud.player_count,
        hud.max_players,
    )
        .hash(&mut h);
    // Compare visual content, never use a cached action for input.
    for item in items.iter().chain(quick) {
        (
            &item.label,
            &item.description,
            &item.right,
            item.is_break,
            std::mem::discriminant(&item.action),
        )
            .hash(&mut h);
    }
    let hover = |r: Rect| mouse.is_some_and(|p| r.hit(p));
    if let Some(p) = &s.text_prompt {
        s.panel.keys.hash(&mut h);
        (
            &p.title,
            &p.hint,
            &p.buffer,
            std::mem::discriminant(&p.kind),
            (phase * 2.) as u32 % 2,
        )
            .hash(&mut h);
    }
    if let Some((action, time)) = s.pending_confirm {
        (
            std::mem::discriminant(&action),
            time,
            time.elapsed().as_millis() / 100,
        )
            .hash(&mut h);
    }
    if s.text_prompt.is_some() || s.pending_confirm.is_some() {
        for r in [g.cancel, g.submit, g.eye, g.dismiss] {
            hover(r).hash(&mut h)
        }
    } else {
        for r in [g.close, g.back, g.profile] {
            hover(r).hash(&mut h)
        }
        for i in 0..PAGES.len() {
            hover(g.tab(i)).hash(&mut h)
        }
        for i in 0..quick.len() {
            (s.panel.hover_controls && hover(g.quick(i))).hash(&mut h)
        }
        if mouse.is_some_and(|p| g.profile.hit(p) || (0..PAGES.len()).any(|i| g.tab(i).hit(p))) {
            s.panel.hover_controls.hash(&mut h);
        }
    }
    // Only the empty/nonempty transition changes the available guide height.
    s.toasts.is_empty().hash(&mut h);
    h.finish()
}

impl PanelCache {
    pub(in crate::render) fn active(&self) -> bool {
        self.key.is_some()
    }

    #[cfg(test)]
    pub(super) fn scratch_bytes(&self) -> usize {
        self.under.capacity() * std::mem::size_of::<u32>()
    }
    pub(in crate::render) fn update_pointer(
        &mut self,
        canvas: &mut Canvas,
        pointer: Option<(i32, i32)>,
    ) -> bool {
        let Some(key) = self.key else { return false };
        if pointer == self.mouse {
            return false;
        }
        self.reuse(canvas, key, pointer)
    }

    pub(super) fn reuse(
        &mut self,
        canvas: &mut Canvas,
        key: u64,
        mouse: Option<(i32, i32)>,
    ) -> bool {
        canvas.reset_dirty();
        if self.key != Some(key) {
            self.key = Some(key);
            self.rect = None;
            self.mouse = None;
            return false;
        }
        crate::diagnostics::CACHE_HIT.add(1);
        if self.mouse != mouse {
            let _timer = crate::diagnostics::POINTER_US.time();
            if let Some([l, t, r, b]) = self.rect.take() {
                for (y, src) in (t..b).zip(self.under.chunks_exact(r - l)) {
                    let off = y * canvas.phys_w;
                    canvas.pixels[off + l..off + r].copy_from_slice(src);
                }
                canvas.mark_dirty_phys(l as i32, t as i32, r as i32, b as i32);
                canvas.commit_dirty_region();
            }
            self.draw_cursor(canvas, mouse);
            canvas.commit_dirty_region();
        }
        true
    }
    pub(super) fn draw_cursor(&mut self, canvas: &mut Canvas, mouse: Option<(i32, i32)>) {
        self.mouse = mouse;
        let Some((x, y)) = mouse else { return };
        let l = canvas.sx(x - 3).max(0) as usize;
        let t = canvas.sx(y - 4).max(0) as usize;
        let r = (canvas.sx(x + 21) as usize).min(canvas.phys_w);
        let b = (canvas.sx(y + 27) as usize).min(canvas.phys_h);
        if r <= l || b <= t {
            return;
        }
        self.rect = Some([l, t, r, b]);
        self.under.clear();
        self.under.reserve_exact((r - l) * (b - t));
        for row in t..b {
            let off = row * canvas.phys_w;
            self.under
                .extend_from_slice(&canvas.pixels[off + l..off + r]);
        }
        let (x, y) = (x as f32, y as f32);
        canvas.fill_triangle((x - 1., y - 2.), (x - 1., y + 24.), (x + 18., y + 16.), BG);
        canvas.fill_triangle((x, y), (x, y + 21.), (x + 15., y + 15.), INK);
    }
}
