use proptest::prelude::*;

use zig_switch_rs::core::bookmarks::parse_edge_bookmarks_json;
use zig_switch_rs::core::config::AppConfig;
use zig_switch_rs::core::search::{
    compute_clusters, dedupe_launch_items, filter_windows, LaunchItem, WindowItem,
};
use zig_switch_rs::core::state::SwitcherState;

fn window_strategy() -> impl Strategy<Value = WindowItem> {
    (
        1usize..10_000,
        "[a-zA-Z0-9 _.-]{1,32}",
        prop_oneof![
            Just("msedge".to_string()),
            Just("Code".to_string()),
            Just("WindowsTerminal".to_string()),
            Just("notepad".to_string()),
        ],
    )
        .prop_map(|(hwnd_id, title, exe_name)| WindowItem {
            hwnd_id,
            title,
            exe_name,
            exe_path: String::new(),
        })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn filter_indices_always_valid_and_empty_query_returns_all(
        windows in prop::collection::vec(window_strategy(), 0..20),
        query in "[a-zA-Z0-9 ]{0,10}",
    ) {
        let all = filter_windows(&windows, "", None);
        let expected_all: Vec<usize> = (0..windows.len()).collect();
        prop_assert_eq!(all, expected_all);

        let filtered = filter_windows(&windows, &query, None);
        for &idx in &filtered {
            prop_assert!(idx < windows.len());
        }
        prop_assert!(filtered.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn clusters_meet_threshold_and_sort_descending(
        windows in prop::collection::vec(window_strategy(), 0..25),
        threshold in 1usize..6,
    ) {
        let clusters = compute_clusters(&windows, threshold);
        for c in &clusters {
            prop_assert!(c.count >= threshold);
        }
        prop_assert!(clusters.windows(2).all(|w| w[0].count >= w[1].count));
    }

    #[test]
    fn switcher_selection_always_in_bounds_under_typing_and_navigation(
        windows in prop::collection::vec(window_strategy(), 0..15),
        typed in "[a-zA-Z0-9 :]{0,16}",
        steps in prop::collection::vec(-3i8..=3, 0..20),
    ) {
        let mut st = SwitcherState::new(AppConfig::default());
        st.set_windows(windows);
        for ch in typed.chars() {
            st.push_char(ch);
            if st.filtered_indices.is_empty() {
                prop_assert_eq!(st.selected, 0);
                prop_assert_eq!(st.selected_target_index(), None);
            } else {
                prop_assert!(st.selected < st.filtered_indices.len());
                prop_assert!(st.selected_target_index().is_some());
            }
        }
        for step in steps {
            match step {
                s if s < 0 => st.cycle_prev(),
                s if s > 0 => st.cycle_next(),
                _ => st.pop_char(),
            }
            if !st.filtered_indices.is_empty() {
                prop_assert!(st.selected < st.filtered_indices.len());
            }
        }
    }

    #[test]
    fn bookmarks_parser_never_panics_on_arbitrary_input(raw in ".*") {
        let items = parse_edge_bookmarks_json(&raw);
        for item in items {
            prop_assert!(!item.url.is_empty());
        }
    }

    #[test]
    fn launcher_dedupe_leaves_unique_case_insensitive_names(
        names in prop::collection::vec("[a-zA-Z]{1,10}", 0..20)
    ) {
        let raw: Vec<LaunchItem> = names
            .into_iter()
            .enumerate()
            .map(|(i, n)| LaunchItem { name: n, path: format!("{i}.lnk") })
            .collect();
        let deduped = dedupe_launch_items(raw);
        let lower: Vec<String> = deduped.iter().map(|i| i.name.to_ascii_lowercase()).collect();
        let mut unique = lower.clone();
        unique.sort();
        unique.dedup();
        prop_assert_eq!(lower.len(), unique.len());
    }
}
