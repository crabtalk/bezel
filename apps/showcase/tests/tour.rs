use gallery::TABS;
use showcase::tour::{Cue, TOUR};

/// A page the tour opens by a key the gallery's rail lacks is skipped,
/// silently, and the take films whatever was open before it.
#[test]
fn the_tour_opens_pages_the_gallery_rail_lists() {
    for step in TOUR {
        if let Cue::Page(key) = step.cue {
            assert!(
                TABS.iter()
                    .flat_map(|tab| tab.groups)
                    .flat_map(|group| group.sections)
                    .any(|section| section.key == key),
                "the tour opens {key}, which no rail row lists"
            );
        }
    }
}
