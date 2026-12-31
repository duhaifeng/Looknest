//! Finder 风格的键盘快速定位：连续按键组成前缀，跳到匹配的列表项。

/// 两次按键间隔超过这个时间，就重新开始收集前缀。
/// Finder 用系统「按键重复延迟」的两倍，最长约 2 秒；常见默认大约 1 秒。
pub const TYPEAHEAD_TIMEOUT_SECS: f64 = 1.0;

/// 在当前可见名称里找出快速定位应选中的下标。
///
/// `extend` 为 true 表示这次按键接在尚未超时的前缀后面。
/// 当前项仍匹配时保持不动；否则按列表顺序找前缀，找不到再落到名称不小于查询的最近一项。
pub fn typeahead_index(
    names: &[&str],
    query: &str,
    current: Option<usize>,
    extend: bool,
) -> Option<usize> {
    if names.is_empty() || query.is_empty() {
        return None;
    }
    let query = query.to_lowercase();

    if let Some(index) = current.filter(|&index| index < names.len()) {
        if starts_with_query(names[index], &query) {
            return Some(index);
        }
        if extend {
            if let Some(index) = find_prefix(names, &query, index + 1) {
                return Some(index);
            }
            return closest_not_before(names, &query);
        }
    }

    find_prefix(names, &query, 0).or_else(|| closest_not_before(names, &query))
}

fn starts_with_query(name: &str, query: &str) -> bool {
    name.to_lowercase().starts_with(query)
}

fn find_prefix(names: &[&str], query: &str, start: usize) -> Option<usize> {
    let len = names.len();
    (0..len).find_map(|offset| {
        let index = (start + offset) % len;
        starts_with_query(names[index], query).then_some(index)
    })
}

/// 没有前缀命中时，选名称不小于查询的最近一项，和 Finder 跳到后面最近文件一致。
fn closest_not_before(names: &[&str], query: &str) -> Option<usize> {
    names
        .iter()
        .enumerate()
        .filter(|(_, name)| name.to_lowercase().as_str() >= query)
        .min_by(|(left_index, left), (right_index, right)| {
            left.to_lowercase()
                .cmp(&right.to_lowercase())
                .then(left_index.cmp(right_index))
        })
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> [&'static str; 5] {
        ["AAA", "CCC", "CDD", "CEE", "DDD"]
    }

    #[test]
    fn letter_jumps_to_first_prefix_match() {
        assert_eq!(typeahead_index(&names(), "C", None, false), Some(1));
    }

    #[test]
    fn missing_prefix_jumps_to_next_name() {
        // Finder：没有以 B 开头的项时，落到后面最近的 CCC。
        assert_eq!(typeahead_index(&names(), "B", None, false), Some(1));
    }

    #[test]
    fn repeating_the_same_letter_keeps_the_current_match() {
        assert_eq!(typeahead_index(&names(), "C", Some(1), false), Some(1));
    }

    #[test]
    fn extending_the_prefix_moves_to_the_longer_match() {
        assert_eq!(typeahead_index(&names(), "CD", Some(1), true), Some(2));
    }

    #[test]
    fn unmatched_extension_falls_through_to_the_next_name() {
        let names = ["saad", "sfoo", "szoo", "tail"];
        // 没有以 SS 开头的项时，落到名称不小于 SS 的最近一项。
        assert_eq!(typeahead_index(&names, "SS", Some(0), true), Some(2));
    }

    #[test]
    fn match_is_case_insensitive() {
        let names = ["Documents", "Downloads"];
        assert_eq!(typeahead_index(&names, "do", None, false), Some(0));
        assert_eq!(typeahead_index(&names, "dow", Some(0), true), Some(1));
    }

    #[test]
    fn folders_on_top_still_match_in_visual_order() {
        let names = ["beta", "zeta", "alpha.txt", "gamma.txt"];
        assert_eq!(typeahead_index(&names, "a", None, false), Some(2));
        assert_eq!(typeahead_index(&names, "g", None, false), Some(3));
    }

    #[test]
    fn chinese_prefix_selects_the_matching_name() {
        let names = ["文档", "下载", "照片"];
        assert_eq!(typeahead_index(&names, "下", None, false), Some(1));
    }

    #[test]
    fn query_past_the_last_name_selects_nothing() {
        assert_eq!(typeahead_index(&names(), "Z", None, false), None);
    }
}
