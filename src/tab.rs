use std::time::Instant;
use wry::WebView;

/// Lifecycle state of a tab:
/// - `Live`: active or recently used with live WebView
/// - `Suspended`: hidden + `TrySuspend` + low memory target
/// - `Sleeping`: WebView dropped (`view = None`), metadata + JPEG snapshot on disk
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabState {
    Live,
    Suspended,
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
    pub no_sleep: bool,
    pub scroll_x: f64,
    pub scroll_y: f64,
    pub form_state_json: Option<String>,
    pub has_snapshot: bool,
    pub waking: bool,
    pub waking_since: Option<Instant>,
    pub prewaking: bool,
    pub prewake_painted: bool,
    pub sleeping_pending: bool,
    pub blocked_count: u32,
    pub is_private: bool,
    pub pinned: bool,
    pub group: Option<String>,
    pub muted: bool,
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
            form_state_json: None,
            has_snapshot: false,
            waking: false,
            waking_since: None,
            prewaking: false,
            prewake_painted: false,
            sleeping_pending: false,
            blocked_count: 0,
            is_private: false,
            pinned: false,
            group: None,
            muted: false,
            view,
        }
    }
}
