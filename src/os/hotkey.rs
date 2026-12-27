use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyAction {
    Next,
    Prev,
}

pub struct HotkeyController {
    manager: GlobalHotKeyManager,
    next_id: Option<u32>,
    prev_id: Option<u32>,
    next_hk: Option<HotKey>,
    prev_hk: Option<HotKey>,
}

impl HotkeyController {
    pub fn new(next_spec: &str, prev_spec: &str) -> Option<Self> {
        let manager = GlobalHotKeyManager::new().ok()?;
        let mut ctrl = Self {
            manager,
            next_id: None,
            prev_id: None,
            next_hk: None,
            prev_hk: None,
        };
        ctrl.update(next_spec, prev_spec);
        Some(ctrl)
    }

    pub fn update(&mut self, next_spec: &str, prev_spec: &str) {
        if let Some(hk) = self.next_hk.take() {
            let _ = self.manager.unregister(hk);
        }
        if let Some(hk) = self.prev_hk.take() {
            let _ = self.manager.unregister(hk);
        }
        self.next_id = None;
        self.prev_id = None;

        if !next_spec.trim().is_empty()
            && let Ok(hk) = HotKey::from_str(next_spec.trim())
            && self.manager.register(hk).is_ok()
        {
            self.next_id = Some(hk.id());
            self.next_hk = Some(hk);
        }

        if !prev_spec.trim().is_empty()
            && let Ok(hk) = HotKey::from_str(prev_spec.trim())
            && self.manager.register(hk).is_ok()
        {
            self.prev_id = Some(hk.id());
            self.prev_hk = Some(hk);
        }
    }

    pub fn poll_action(&self) -> Option<HotkeyAction> {
        while let Ok(ev) = GlobalHotKeyEvent::receiver().try_recv() {
            if ev.state != HotKeyState::Pressed {
                continue;
            }
            if Some(ev.id) == self.next_id {
                return Some(HotkeyAction::Next);
            } else if Some(ev.id) == self.prev_id {
                return Some(HotkeyAction::Prev);
            }
        }
        None
    }
}
