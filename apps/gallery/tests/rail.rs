use gallery::{Section, TABS};

fn all_sections() -> impl Iterator<Item = &'static Section> {
    TABS.iter()
        .flat_map(|tab| tab.groups)
        .flat_map(|group| group.sections)
}

/// Two rows with the same key would open the same page, and the rail would
/// highlight both.
#[test]
fn rail_keys_are_unique() {
    let mut seen = std::collections::HashSet::new();
    for section in all_sections() {
        assert!(
            seen.insert(section.key),
            "duplicate rail key {}",
            section.key
        );
    }
}

/// The header prints a source path as documentation. A moved or renamed
/// file turns that into a lie, silently — so check every one resolves.
#[test]
fn every_section_names_a_file_that_exists() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|apps| apps.parent())
        .expect("workspace root");
    for section in all_sections() {
        let path = root.join(section.source);
        assert!(
            path.exists(),
            "{} points at {}, which does not exist",
            section.key,
            path.display()
        );
    }
}
