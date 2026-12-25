use crate::core::bookmarks::Bookmark;
use crate::core::config::AppConfig;
use crate::core::search::{
    compute_clusters, filter_windows, matches_search, Cluster, LaunchItem, WindowItem,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Switcher,
    Launcher,
    Bookmarks,
}

impl Mode {
    pub fn cycle(self) -> Self {
        match self {
            Self::Switcher => Self::Launcher,
            Self::Launcher => Self::Bookmarks,
            Self::Bookmarks => Self::Switcher,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SwitcherState {
    pub cfg: AppConfig,
    pub base_mode: Mode,
    pub alttab_mode: bool,
    pub query: String,
    pub windows: Vec<WindowItem>,
    pub launch_items: Vec<LaunchItem>,
    pub bookmarks: Vec<Bookmark>,
    pub clusters: Vec<Cluster>,
    pub cluster_index: usize,
    pub filtered_indices: Vec<usize>,
    pub selected: usize,
    pub scroll_offset: usize,
}

impl SwitcherState {
    pub fn new(cfg: AppConfig) -> Self {
        Self {
            cfg,
            base_mode: Mode::Switcher,
            alttab_mode: false,
            query: String::new(),
            windows: Vec::new(),
            launch_items: Vec::new(),
            bookmarks: Vec::new(),
            clusters: Vec::new(),
            cluster_index: 0,
            filtered_indices: Vec::new(),
            selected: 0,
            scroll_offset: 0,
        }
    }

    pub fn effective_mode(&self) -> Mode {
        let mut chars = self.query.chars();
        if let (Some(c0), Some(':')) = (chars.next(), chars.next()) {
            match c0 {
                'b' | 'B' => return Mode::Bookmarks,
                's' | 'S' => return Mode::Launcher,
                _ => {}
            }
        }
        self.base_mode
    }

    pub fn effective_query(&self) -> &str {
        let mut chars = self.query.chars();
        if let (Some(c0), Some(':')) = (chars.next(), chars.next()) {
            if matches!(c0, 'b' | 'B' | 's' | 'S') {
                return &self.query[2..];
            }
        }
        &self.query
    }

    pub fn set_windows(&mut self, windows: Vec<WindowItem>) {
        self.windows = windows;
        self.clusters = compute_clusters(&self.windows, self.cfg.cluster_threshold);
        if self.cluster_index > self.clusters.len() {
            self.cluster_index = 0;
        }
        self.refilter();
    }

    pub fn push_char(&mut self, ch: char) {
        if ch < ' ' || ch == '\x7f' {
            return;
        }
        if self.query.chars().count() < 127 {
            self.query.push(ch);
            self.selected = 0;
            self.refilter();
        }
    }

    pub fn pop_char(&mut self) {
        if self.query.pop().is_some() {
            self.selected = 0;
            self.refilter();
        }
    }

    pub fn clear_query(&mut self) {
        self.query.clear();
        self.selected = 0;
        self.scroll_offset = 0;
        self.refilter();
    }

    pub fn refilter(&mut self) {
        let mode = self.effective_mode();
        let q = self.effective_query();
        self.filtered_indices = match mode {
            Mode::Switcher => {
                let cluster_exe = if self.cluster_index == 0 {
                    None
                } else {
                    self.clusters
                        .get(self.cluster_index - 1)
                        .map(|c| c.exe_name.as_str())
                };
                filter_windows(&self.windows, q, cluster_exe)
            }
            Mode::Launcher => self
                .launch_items
                .iter()
                .enumerate()
                .filter(|(_, item)| matches_search(&item.name, q))
                .map(|(i, _)| i)
                .collect(),
            Mode::Bookmarks => self
                .bookmarks
                .iter()
                .enumerate()
                .filter(|(_, bm)| matches_search(&bm.name, q) || matches_search(&bm.url, q))
                .map(|(i, _)| i)
                .collect(),
        };

        if self.filtered_indices.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.filtered_indices.len() {
            self.selected = self.filtered_indices.len() - 1;
        }
        self.scroll_offset = 0;
    }

    pub fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
            self.sync_scroll();
        }
    }

    pub fn move_down(&mut self) {
        if !self.filtered_indices.is_empty() && self.selected + 1 < self.filtered_indices.len() {
            self.selected += 1;
            self.sync_scroll();
        }
    }

    pub fn cycle_next(&mut self) {
        let len = self.filtered_indices.len();
        if len == 0 {
            return;
        }
        self.selected = (self.selected + 1) % len;
        self.sync_scroll();
    }

    pub fn cycle_prev(&mut self) {
        let len = self.filtered_indices.len();
        if len == 0 {
            return;
        }
        self.selected = if self.selected == 0 {
            len - 1
        } else {
            self.selected - 1
        };
        self.sync_scroll();
    }

    pub fn remove_selected_window(&mut self) -> Option<WindowItem> {
        if self.effective_mode() != Mode::Switcher || self.filtered_indices.is_empty() {
            return None;
        }
        let real_idx = self.filtered_indices[self.selected];
        let removed = self.windows.remove(real_idx);
        self.clusters = compute_clusters(&self.windows, self.cfg.cluster_threshold);
        if self.cluster_index > self.clusters.len() {
            self.cluster_index = 0;
        }
        self.refilter();
        Some(removed)
    }

    pub fn selected_target_index(&self) -> Option<usize> {
        self.filtered_indices.get(self.selected).copied()
    }

    pub fn visible_rows(&self) -> usize {
        if self.filtered_indices.is_empty() {
            1
        } else {
            self.filtered_indices
                .len()
                .min(self.cfg.max_visible_rows)
                .max(1)
        }
    }

    fn sync_scroll(&mut self) {
        let max_vis = self.cfg.max_visible_rows.max(1);
        if self.selected < self.scroll_offset {
            self.scroll_offset = self.selected;
        } else if self.selected >= self.scroll_offset + max_vis {
            self.scroll_offset = self.selected + 1 - max_vis;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefix_switches_effective_mode_and_strips_prefix() {
        let mut st = SwitcherState::new(AppConfig::default());
        st.bookmarks = vec![Bookmark {
            name: "GitHub".to_string(),
            url: "https://github.com".to_string(),
        }];
        st.query = "b:git".to_string();
        assert_eq!(st.effective_mode(), Mode::Bookmarks);
        assert_eq!(st.effective_query(), "git");
        st.refilter();
        assert_eq!(st.filtered_indices, vec![0]);

        st.query = "s:term".to_string();
        assert_eq!(st.effective_mode(), Mode::Launcher);
        assert_eq!(st.effective_query(), "term");
    }
}
