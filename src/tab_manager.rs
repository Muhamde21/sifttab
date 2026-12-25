use std::time::Instant;

use serde::Serialize;

use crate::tab::{Tab, TabState};

/// Lightweight snapshot of tab metadata sent to the top chrome UI.
#[derive(Debug, Clone, Serialize)]
pub struct TabInfo {
    pub id: u32,
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
    pub active: bool,
    pub state: String,
    pub no_sleep: bool,
    pub blocked_count: u32,
    pub is_private: bool,
    pub pinned: bool,
    pub group: Option<String>,
    pub muted: bool,
}

/// Manages open tabs, active/previous selection, and recently closed URLs (for Ctrl+Shift+T).
pub struct TabManager {
    pub tabs: Vec<Tab>,
    pub active_id: Option<u32>,
    pub previous_id: Option<u32>,
    next_id: u32,
    closed_urls: Vec<String>,
}

impl TabManager {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active_id: None,
            previous_id: None,
            next_id: 1,
            closed_urls: Vec::new(),
        }
    }

    pub fn allocate_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    pub fn push_tab(&mut self, tab: Tab, activate: bool) -> u32 {
        let id = tab.id;
        self.tabs.push(tab);
        if activate {
            self.switch_to(id);
        }
        id
    }

    pub fn switch_to(&mut self, id: u32) -> bool {
        if !self.tabs.iter().any(|t| t.id == id) {
            return false;
        }
        if self.active_id != Some(id) {
            self.previous_id = self.active_id;
            self.active_id = Some(id);
        }
        for tab in &mut self.tabs {
            let is_active = tab.id == id;
            if is_active {
                tab.last_active = Instant::now();
                if tab.state == TabState::Suspended {
                    if let Some(view) = &tab.view {
                        crate::webview2_ext::resume(view);
                        crate::webview2_ext::set_memory_target(
                            view,
                            crate::webview2_ext::MemoryTarget::Normal,
                        );
                    }
                    tab.state = TabState::Live;
                } else if tab.view.is_some() && tab.state != TabState::Sleeping && !tab.prewaking {
                    tab.state = TabState::Live;
                }
            }
            if let Some(view) = &tab.view {
                if !is_active || !tab.prewaking {
                    if let Err(err) = view.set_visible(is_active) {
                        log::warn!("Failed to set visibility for tab {}: {err}", tab.id);
                    }
                }
            }
        }
        true
    }

    /// Switches to 1-based tab index (`Ctrl+1..8`, and `Ctrl+9` selects the last tab).
    pub fn switch_to_number(&mut self, num: u8) -> Option<u32> {
        if self.tabs.is_empty() || num == 0 {
            return None;
        }
        let target_idx = if num == 9 {
            self.tabs.len() - 1
        } else {
            (num as usize).saturating_sub(1)
        };
        let id = self.tabs.get(target_idx)?.id;
        if self.switch_to(id) {
            Some(id)
        } else {
            None
        }
    }

    pub fn close_tab(&mut self, id: u32) -> Option<u32> {
        let pos = self.tabs.iter().position(|t| t.id == id)?;
        let removed = self.tabs.remove(pos);
        if !removed.is_private && !removed.url.is_empty() && removed.url != "about:blank" {
            self.closed_urls.push(removed.url);
            if self.closed_urls.len() > 10 {
                self.closed_urls.remove(0);
            }
        }

        if self.active_id == Some(id) {
            let next_active = self
                .previous_id
                .filter(|prev| self.tabs.iter().any(|t| t.id == *prev))
                .or_else(|| {
                    if self.tabs.is_empty() {
                        None
                    } else {
                        let idx = pos.min(self.tabs.len() - 1);
                        Some(self.tabs[idx].id)
                    }
                });
            self.active_id = None;
            self.previous_id = None;
            if let Some(next_id) = next_active {
                self.switch_to(next_id);
            }
            return next_active;
        } else if self.previous_id == Some(id) {
            self.previous_id = None;
        }
        self.active_id
    }

    pub fn pop_closed_url(&mut self) -> Option<String> {
        self.closed_urls.pop()
    }

    pub fn closed_urls(&self) -> &[String] {
        &self.closed_urls
    }

    pub fn set_closed_urls(&mut self, urls: Vec<String>) {
        self.closed_urls = urls;
        if self.closed_urls.len() > 10 {
            let drop_count = self.closed_urls.len() - 10;
            self.closed_urls.drain(0..drop_count);
        }
    }

    pub fn sync_next_id(&mut self, min_next: u32) {
        if self.next_id < min_next {
            self.next_id = min_next;
        }
    }

    pub fn next_tab(&mut self) -> Option<u32> {
        let active = self.active_id?;
        let idx = self.tabs.iter().position(|t| t.id == active)?;
        let next_idx = (idx + 1) % self.tabs.len();
        let next_id = self.tabs[next_idx].id;
        self.switch_to(next_id);
        Some(next_id)
    }

    pub fn prev_tab(&mut self) -> Option<u32> {
        let active = self.active_id?;
        let idx = self.tabs.iter().position(|t| t.id == active)?;
        let prev_idx = if idx == 0 {
            self.tabs.len() - 1
        } else {
            idx - 1
        };
        let prev_id = self.tabs[prev_idx].id;
        self.switch_to(prev_id);
        Some(prev_id)
    }

    pub fn active(&self) -> Option<&Tab> {
        let id = self.active_id?;
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn ui_state(&self) -> Vec<TabInfo> {
        self.tabs
            .iter()
            .map(|t| TabInfo {
                id: t.id,
                url: t.url.clone(),
                title: t.title.clone(),
                favicon: t.favicon.clone(),
                active: self.active_id == Some(t.id),
                state: match t.state {
                    TabState::Live => String::from("live"),
                    TabState::Suspended => String::from("suspended"),
                    TabState::Sleeping => String::from("sleeping"),
                },
                no_sleep: t.no_sleep,
                blocked_count: t.blocked_count,
                is_private: t.is_private,
                pinned: t.pinned,
                group: t.group.clone(),
                muted: t.muted,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapid_30_tabs_and_edge_closes_no_panic() {
        let mut tm = TabManager::new();
        for i in 1..=30 {
            let id = tm.allocate_id();
            tm.push_tab(Tab::new(id, format!("https://example.com/{i}"), None), true);
        }
        assert_eq!(tm.tabs.len(), 30);
        assert_eq!(tm.active_id, Some(30));

        // Close first, last (active), middle, and switch_to_number
        tm.close_tab(1);
        tm.close_tab(30);
        assert_eq!(tm.active_id, Some(29));
        assert_eq!(tm.switch_to_number(1), Some(2));
        assert_eq!(tm.switch_to_number(9), Some(29));

        // Close all remaining tabs in arbitrary order
        while let Some(first) = tm.tabs.first().map(|t| t.id) {
            tm.close_tab(first);
        }
        assert!(tm.tabs.is_empty());
        assert_eq!(tm.active_id, None);
    }

    #[test]
    fn sleep_wake_20_cycles_preserves_metadata_no_panic() {
        let mut tm = TabManager::new();
        let id = tm.allocate_id();
        let mut tab = Tab::new(id, String::from("https://example.com"), None);
        tab.scroll_x = 120.0;
        tab.scroll_y = 450.0;
        tab.form_state_json = Some(String::from(r#"[{"k":"q","v":"rust","c":false}]"#));
        tm.push_tab(tab, true);

        for _ in 0..20 {
            if let Some(t) = tm.get_mut(id) {
                t.view = None;
                t.state = TabState::Sleeping;
                t.has_snapshot = true;
            }
            if let Some(t) = tm.get_mut(id) {
                t.state = TabState::Live;
                t.has_snapshot = false;
            }
        }
        let t = tm.active().expect("active tab exists");
        assert_eq!(t.state, TabState::Live);
        assert_eq!(t.scroll_y, 450.0);
        assert!(t.form_state_json.is_some());
    }

    #[test]
    fn switch_to_preserves_sleeping_state_until_woken() {
        let mut tm = TabManager::new();
        let id1 = tm.allocate_id();
        tm.push_tab(
            Tab::new(id1, String::from("https://example.com/1"), None),
            true,
        );
        let id2 = tm.allocate_id();
        tm.push_tab(
            Tab::new(id2, String::from("https://example.com/2"), None),
            true,
        );

        if let Some(t1) = tm.get_mut(id1) {
            t1.view = None;
            t1.state = TabState::Sleeping;
        }
        assert!(tm.switch_to(id1));
        assert_eq!(tm.active_id, Some(id1));
        assert_eq!(tm.get_mut(id1).unwrap().state, TabState::Sleeping);
    }
}
