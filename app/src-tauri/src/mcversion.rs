//! Minecraft data version → release label.
//!
//! Values through 1.21.11 are from the Minecraft Wiki's data version list; 26.2 was read from
//! the client jar's `version.json` (`world_version`). The final 26.1.x data versions were not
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
    (4903, "26.2"),
];

/// First 26.1 snapshot; data versions from here until 26.2 are some 26.1.x build.
const FIRST_26_1: i32 = 4764;
const FIRST_26_2: i32 = 4903;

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
