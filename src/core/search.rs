#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowItem {
    pub hwnd_id: usize,
    pub title: String,
    pub exe_name: String,
    pub exe_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchItem {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cluster {
    pub exe_name: String,
    pub count: usize,
}

pub fn matches_search(haystack: &str, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    haystack.to_lowercase().contains(&query.to_lowercase())
}

pub fn compute_clusters(windows: &[WindowItem], threshold: usize) -> Vec<Cluster> {
    let mut groups: Vec<Cluster> = Vec::new();
    for w in windows {
        if w.exe_name.is_empty() {
            continue;
        }
        if let Some(existing) = groups
            .iter_mut()
            .find(|c| c.exe_name.eq_ignore_ascii_case(&w.exe_name))
        {
            existing.count += 1;
        } else {
            groups.push(Cluster {
                exe_name: w.exe_name.clone(),
                count: 1,
            });
        }
    }
    groups.retain(|c| c.count >= threshold);
    groups.sort_by(|a, b| {
        b.count
            .cmp(&a.count)
            .then_with(|| a.exe_name.to_lowercase().cmp(&b.exe_name.to_lowercase()))
    });
    groups
}

pub fn filter_windows(
    windows: &[WindowItem],
    query: &str,
    cluster_exe: Option<&str>,
) -> Vec<usize> {
    #[cfg(feature = "break-invariant")]
    {
        let _ = (query, cluster_exe);
        return (0..windows.len().saturating_add(1)).collect();
    }
    #[cfg(not(feature = "break-invariant"))]
    windows
        .iter()
        .enumerate()
        .filter(|(_, w)| {
            if let Some(exe) = cluster_exe {
                if !w.exe_name.eq_ignore_ascii_case(exe) {
                    return false;
                }
            }
            if query.is_empty() {
                return true;
            }
            matches_search(&w.title, query) || matches_search(&w.exe_name, query)
        })
        .map(|(i, _)| i)
        .collect()
}

pub fn dedupe_launch_items(items: Vec<LaunchItem>) -> Vec<LaunchItem> {
    let mut out: Vec<LaunchItem> = Vec::new();
    for item in items {
        if !out
            .iter()
            .any(|existing| existing.name.eq_ignore_ascii_case(&item.name))
        {
            out.push(item);
        }
    }
    out
}

pub fn strip_exe_suffix(path: &str) -> String {
    let filename = path.rsplit(['\\', '/']).next().unwrap_or(path);
    if filename.len() >= 4 && filename[filename.len() - 4..].eq_ignore_ascii_case(".exe") {
        filename[..filename.len() - 4].to_string()
    } else {
        filename.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clusters_filter_and_sort_by_count_descending() {
        let mk = |exe: &str, title: &str| WindowItem {
            hwnd_id: 1,
            title: title.to_string(),
            exe_name: exe.to_string(),
            exe_path: String::new(),
        };
        let wins = vec![
            mk("msedge", "Tab 1"),
            mk("msedge", "Tab 2"),
            mk("msedge", "Tab 3"),
            mk("code", "main.rs"),
        ];
        let clusters = compute_clusters(&wins, 3);
        assert_eq!(clusters.len(), 1);
        assert_eq!(clusters[0].exe_name, "msedge");
        assert_eq!(clusters[0].count, 3);
    }

    #[test]
    fn strip_exe_extracts_clean_name() {
        assert_eq!(strip_exe_suffix(r"C:\Program Files\App\Code.EXE"), "Code");
        assert_eq!(strip_exe_suffix("notepad.exe"), "notepad");
    }
}
