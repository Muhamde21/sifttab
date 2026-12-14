use std::time::Instant;
use wry::WebView;

/// Lifecycle state of a tab. Step 0 only uses `Live`;
/// `Suspended` and `Sleeping` will be added in later steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabState {
    Live,
}

/// Represents a single browser tab and its optional child WebView.
pub struct Tab {
    pub id: u32,
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
    pub last_active: Instant,
    pub state: TabState,
    pub view: Option<WebView>,
}

impl Tab {
    pub fn new(id: u32, url: String, view: Option<WebView>) -> Self {
        Self {
            id,
            url,
            title: String::from("New Tab"),
            favicon: None,
            last_active: Instant::now(),
            state: TabState::Live,
            view,
        }
    }
}
