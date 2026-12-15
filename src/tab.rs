use std::time::Instant;
use wry::WebView;

/// Lifecycle state of a tab.
/// Step 2 defines all three states; only `Live` is active until Steps 4-5.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabState {
    Live,
    #[allow(dead_code)]
    Suspended,
    #[allow(dead_code)]
    Sleeping,
}

/// Represents a single browser tab and its optional child WebView.
pub struct Tab {
    pub id: u32,
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
    pub last_active: Instant,
    pub state: TabState,
    #[allow(dead_code)]
    pub no_sleep: bool,
    #[allow(dead_code)]
    pub scroll_x: f64,
    #[allow(dead_code)]
    pub scroll_y: f64,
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
            no_sleep: false,
            scroll_x: 0.0,
            scroll_y: 0.0,
            view,
        }
    }
}
