use schematic_vault_lib::blocks::{newest, table_for, tables, unknown_in_newest, TableNote};
use schematic_vault_lib::mcversion::{mc_version_label, version_choices};

const VERSIONS: [&str; 18] = [
    "1.17", "1.18", "1.19", "1.19.3", "1.19.4", "1.20", "1.20.3", "1.20.5", "1.21", "1.21.2", "1.21.4", "1.21.5",
    "1.21.6", "1.21.9", "1.21.11", "26.1", "26.2", "26.3",
];

#[test]
fn eighteen_tables_in_order() {
    let t = tables();
    assert_eq!(t.iter().map(|t| t.version.as_str()).collect::<Vec<_>>(), VERSIONS);
    assert!(t.windows(2).all(|w| w[0].data_version < w[1].data_version));
    assert_eq!(t[0].data_version, 2724);
    assert_eq!(newest().version, "26.3");
    assert_eq!(newest().data_version, 5023);
}

#[test]
fn stairs_properties_in_1_17() {
    let stairs = tables()[0].get("stone_brick_stairs").unwrap();
    let props: Vec<(&str, Vec<&str>)> = stairs
        .properties
        .iter()
        .map(|(k, v)| (k.as_str(), v.iter().map(String::as_str).collect()))
        .collect();
    assert_eq!(
        props,
        vec![
            ("facing", vec!["north", "south", "west", "east"]),
            ("half", vec!["top", "bottom"]),
            ("shape", vec!["straight", "inner_left", "inner_right", "outer_left", "outer_right"]),
            ("waterlogged", vec!["true", "false"]),
        ]
    );
    assert_eq!(stairs.defaults.get("half").map(String::as_str), Some("bottom"));
    assert_eq!(stairs.defaults.get("shape").map(String::as_str), Some("straight"));
}

#[test]
fn concrete_slab_only_from_26_3() {
    let by = |v: &str| tables().iter().find(|t| t.version == v).unwrap();
    assert!(!by("26.2").contains("gray_concrete_slab"));
    let slab = by("26.3").get("gray_concrete_slab").unwrap();
    assert_eq!(slab.properties.keys().collect::<Vec<_>>(), ["type", "waterlogged"]);
    assert_eq!(slab.defaults.get("type").map(String::as_str), Some("bottom"));
}

#[test]
fn table_for_boundaries() {
    let pick = |dv| {
        let (t, note) = table_for(dv);
        (t.version.as_str(), note)
    };
    assert_eq!(pick(0), ("1.17", Some(TableNote::UnknownVersion)));
    assert_eq!(pick(2000), ("1.17", Some(TableNote::OlderThanTables)));
    assert_eq!(pick(2724), ("1.17", None));
    assert_eq!(pick(2730), ("1.17", None));
    assert_eq!(pick(4903), ("26.2", None));
    assert_eq!(pick(5022), ("26.2", None));
    assert_eq!(pick(5023), ("26.3", None));
    assert_eq!(pick(9999), ("26.3", None));
}

#[test]
fn namespace_handling() {
    let t = &tables()[0];
    assert!(t.contains("glass"));
    assert!(t.contains("minecraft:glass"));
    assert!(!t.contains("create:glass"));
    assert!(t.get("not_a_block").is_none());
}

#[test]
fn version_label_26_3() {
    assert_eq!(mc_version_label(5023), "26.3");
    assert_eq!(mc_version_label(5000), "~26.2");
    let c = version_choices();
    assert!(c.iter().any(|v| v.label == "26.3.x" && v.is_line));
    assert!(c.iter().any(|v| v.label == "26.3" && !v.is_line));
}

#[test]
fn unknown_in_newest_lists_missing_ids() {
    let ids = ["glass".to_string(), "minecraft:gray_concrete_slab".into(), "old_thing".into(), "create:glass".into()];
    assert_eq!(unknown_in_newest(&ids), ["old_thing", "create:glass"]);
}
