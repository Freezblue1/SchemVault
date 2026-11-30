//! Minecraft data version → release label.
//!
//! Values through 1.21.11 are from the Minecraft Wiki's data version list; 26.2 and 26.3 were read from
//! the game jars' `version.json` (`world_version`). The final 26.1.x data versions were not
//! available, so files between 26.1 snapshot 1 and 26.2 are labelled "26.1.x".

/// (data version, label), ascending.
const RELEASES: &[(i32, &str)] = &[
    (1139, "1.12"), (1241, "1.12.1"), (1343, "1.12.2"),
    (1519, "1.13"), (1628, "1.13.1"), (1631, "1.13.2"),
    (1952, "1.14"), (1957, "1.14.1"), (1963, "1.14.2"), (1968, "1.14.3"), (1976, "1.14.4"),
    (2225, "1.15"), (2227, "1.15.1"), (2230, "1.15.2"),
    (2566, "1.16"), (2567, "1.16.1"), (2578, "1.16.2"), (2580, "1.16.3"), (2584, "1.16.4"), (2586, "1.16.5"),
    (2724, "1.17"), (2730, "1.17.1"),
    (2860, "1.18"), (2865, "1.18.1"), (2975, "1.18.2"),
    (3105, "1.19"), (3117, "1.19.1"), (3120, "1.19.2"), (3218, "1.19.3"), (3337, "1.19.4"),
    (3463, "1.20"), (3465, "1.20.1"), (3578, "1.20.2"), (3698, "1.20.3"), (3700, "1.20.4"), (3837, "1.20.5"), (3839, "1.20.6"),
    (3953, "1.21"), (3955, "1.21.1"), (4080, "1.21.2"), (4082, "1.21.3"), (4189, "1.21.4"), (4325, "1.21.5"),
    (4435, "1.21.6"), (4438, "1.21.7"), (4440, "1.21.8"), (4554, "1.21.9"), (4556, "1.21.10"), (4671, "1.21.11"),
    (4903, "26.2"), (5023, "26.3"),
];

/// First 26.1 snapshot; data versions from here until 26.2 are some 26.1.x build.
const FIRST_26_1: i32 = 4764;
const FIRST_26_2: i32 = 4903;

/// One entry in the version picker: a release ("1.20.4") or a whole release line ("1.20.x").
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionChoice {
    pub label: String,
    /// For a line, its first data version.
    pub data_version: i32,
    pub is_line: bool,
}

/// `major.minor` of a release label: "1.20.4" → "1.20", "26.2" → "26.2".
fn line_of(label: &str) -> String {
    label.split('.').take(2).collect::<Vec<_>>().join(".")
}

/// (line label like "1.20.x", first data version), ascending.
fn lines() -> Vec<(String, i32)> {
    let mut out: Vec<(String, i32)> = Vec::new();
    for (dv, label) in RELEASES {
        let line = format!("{}.x", line_of(label));
        if out.last().map(|(l, _)| l != &line).unwrap_or(true) {
            out.push((line, *dv));
        }
    }
    // 26.1 has no exact release entries (see module docs), only its first snapshot.
    out.push(("26.1.x".into(), FIRST_26_1));
    out.sort_by_key(|(_, dv)| *dv);
    out
}

/// Every release plus one entry per release line, ascending; a line comes right before its first release.
pub fn version_choices() -> Vec<VersionChoice> {
    let mut out = Vec::new();
    for (line, first) in lines() {
        out.push(VersionChoice { label: line.clone(), data_version: first, is_line: true });
        let prefix = line.trim_end_matches(".x");
        for (dv, label) in RELEASES.iter().filter(|(_, l)| line_of(l) == prefix) {
            out.push(VersionChoice { label: label.to_string(), data_version: *dv, is_line: false });
        }
    }
    out
}

/// Data version of an exact release, or the first data version of a line ("1.21.x").
pub fn data_version_of(label: &str) -> Option<i32> {
    RELEASES
        .iter()
        .find(|(_, l)| *l == label)
        .map(|(dv, _)| *dv)
        .or_else(|| lines().into_iter().find(|(l, _)| l == label).map(|(_, dv)| dv))
}

/// Inclusive data-version bounds of a range. A line as the upper end covers all its patches
/// (up to the next line); the newest line, or no upper end, is open (`None`).
/// `None` if a label is unknown or the range is backwards.
pub fn range_bounds(from: &str, to: Option<&str>) -> Option<(i32, Option<i32>)> {
    let lo = data_version_of(from)?;
    let hi = match to {
        None => None,
        Some(t) => {
            let lines = lines();
            match lines.iter().position(|(l, _)| l == t) {
                Some(i) => lines.get(i + 1).map(|(_, next)| next - 1),
                None => Some(RELEASES.iter().find(|(_, l)| *l == t)?.0),
            }
        }
    };
    match hi {
        Some(h) if h < lo => None,
        _ => Some((lo, hi)),
    }
}

pub fn mc_version_label(data_version: i32) -> String {
    if data_version <= 0 {
        return "unknown".into();
    }
    if (FIRST_26_1..FIRST_26_2).contains(&data_version) {
        return "26.1.x".into();
    }
    match RELEASES.binary_search_by_key(&data_version, |(dv, _)| *dv) {
        Ok(i) => RELEASES[i].1.to_string(),
        Err(0) => "pre-1.12".into(),
        Err(i) => format!("~{}", RELEASES[i - 1].1),
    }
}

#[cfg(test)]
mod range_tests {
    use super::*;

    #[test]
    fn range_of_releases() {
        assert_eq!(range_bounds("1.17", Some("1.20.4")), Some((2724, Some(3700))));
    }
    #[test]
    fn line_end_includes_patches() {
        assert_eq!(range_bounds("1.20", Some("1.21.x")), Some((3463, Some(4763))));
    }
    #[test]
    fn open_end() {
        assert_eq!(range_bounds("1.20", None), Some((3463, None)));
    }
    #[test]
    fn newest_line_is_open() {
        assert_eq!(range_bounds("1.21", Some("26.3.x")), Some((3953, None)));
        assert_eq!(range_bounds("1.21", Some("26.2.x")), Some((3953, Some(5022))));
    }
    #[test]
    fn line_26_1_bounds() {
        assert_eq!(range_bounds("26.1.x", Some("26.1.x")), Some((4764, Some(4902))));
    }
    #[test]
    fn bad_ranges() {
        assert_eq!(range_bounds("1.99", None), None);
        assert_eq!(range_bounds("1.21", Some("1.20")), None);
    }
    #[test]
    fn choices_have_lines_before_releases() {
        let c = version_choices();
        let i = c.iter().position(|v| v.label == "1.20.x").unwrap();
        assert_eq!(c[i + 1].label, "1.20");
        assert!(c[i].is_line && !c[i + 1].is_line);
        assert!(c.iter().any(|v| v.label == "26.1.x"));
        assert!(!c.iter().any(|v| v.label == "26.1"));
    }
    #[test]
    fn data_version_of_release_and_line() {
        assert_eq!(data_version_of("1.20.4"), Some(3700));
        assert_eq!(data_version_of("1.21.x"), Some(3953));
        assert_eq!(data_version_of("nope"), None);
    }
}
