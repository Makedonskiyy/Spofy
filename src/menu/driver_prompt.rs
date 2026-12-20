//! A passive offer never consumes gameplay input. Only the player's existing
//! menu shortcut can focus this small dialog.
use super::*;
use crate::coop::handoff;

pub(crate) struct DriverPrompt {
    pub choice: handoff::Choice,
    pub since: Instant,
}

impl MenyooState {
    fn prompt_allowed(&self) -> bool {
        self.text_prompt.is_none()
            && self.pending_rebind.is_none()
            && !crate::is_spooner_or_detached_cam_active()
            && !hook::should_suppress_coop_hud()
    }

    pub(super) fn focus_driver_prompt(&mut self) -> bool {
        if !self.prompt_allowed() {
            return false;
        }
        if self
            .driver_prompt
            .as_ref()
            .is_some_and(|p| !p.choice.current())
        {
            self.driver_prompt = None;
        }
        if self.driver_prompt.is_none() {
            let Some(choice) = handoff::choose(None, 0) else {
                return false;
            };
            self.driver_prompt = Some(DriverPrompt {
                choice,
                since: Instant::now(),
            });
        }
        crate::KEY_TIMER_NEEDS_SYNC.store(true, Ordering::Release);
        crate::PAD_TIMER_NEEDS_SYNC.store(true, Ordering::Release);
        self.is_open = true;
        self.pending_confirm = None;
        self.sync_bridge();
        self.dirty = true;
        true
    }

    pub(super) fn refresh_driver_prompt(&mut self, now: Instant) {
        if let Some(prompt) = &self.driver_prompt {
            if !self.prompt_allowed() || !prompt.choice.current() {
                self.dismiss_driver_prompt();
            } else if now.saturating_duration_since(prompt.since) < Duration::from_millis(220) {
                self.dirty = true;
            }
        } else if !self.is_open
            && handoff::has_invite()
            && self.prompt_allowed()
            && let Some(choice) = handoff::choose(None, 0)
            && choice.incoming()
        {
            self.driver_prompt = Some(DriverPrompt { choice, since: now });
            self.dirty = true;
        }
    }

    pub(super) fn dismiss_driver_prompt(&mut self) {
        self.driver_prompt = None;
        self.is_open = false;
        self.sync_bridge();
        self.dirty = true;
    }

    pub(crate) fn driver_response(&mut self, yes: bool, pad: bool) {
        if !self.driver_focused() || !self.prompt_allowed() {
            return;
        }
        if let Some(p) = &self.driver_prompt
            && handoff::respond(&p.choice, yes)
        {
            self.using_controller = pad;
            self.dismiss_driver_prompt();
        }
    }

    pub(crate) fn cycle_driver_target(&mut self, dir: i32, pad: bool) {
        if let Some(p) = &mut self.driver_prompt
            && p.choice.multiple
            && let Some(next) = handoff::choose(Some(&p.choice), dir)
        {
            p.choice = next;
            self.using_controller = pad;
            self.dirty = true;
        }
    }
}
