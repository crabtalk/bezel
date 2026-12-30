use ui::{icons, menu::*};

/// `a · ─ · b(disabled) · c`
fn items() -> Vec<Item> {
    vec![
        Item::action("a"),
        Item::Separator,
        Item::action("b").disabled(true),
        Item::action("c"),
    ]
}

#[test]
fn entering_lands_on_the_first_row_the_direction_meets() {
    assert_eq!(next_selectable(&items(), None, 1), Some(0));
    assert_eq!(next_selectable(&items(), None, -1), Some(3));
    // Entering downward past a leading separator.
    let leading = vec![Item::Separator, Item::action("a")];
    assert_eq!(next_selectable(&leading, None, 1), Some(1));
}

#[test]
fn stepping_skips_what_cannot_be_chosen() {
    // 0 → past the separator AND the disabled row → 3.
    assert_eq!(next_selectable(&items(), Some(0), 1), Some(3));
    assert_eq!(next_selectable(&items(), Some(3), -1), Some(0));
}

#[test]
fn both_ends_wrap() {
    assert_eq!(next_selectable(&items(), Some(3), 1), Some(0));
    assert_eq!(next_selectable(&items(), Some(0), -1), Some(3));
}

#[test]
fn a_menu_with_nothing_to_choose_answers_none() {
    // The shape that would otherwise walk the ring forever.
    let dead = vec![Item::Separator, Item::action("x").disabled(true)];
    assert_eq!(next_selectable(&dead, None, 1), None);
    assert_eq!(next_selectable(&dead, Some(1), -1), None);
    assert_eq!(next_selectable(&[], None, 1), None);
}

#[test]
fn one_selectable_row_is_its_own_neighbour() {
    let lone = vec![Item::Separator, Item::action("only")];
    assert_eq!(next_selectable(&lone, Some(1), 1), Some(1));
    assert_eq!(next_selectable(&lone, Some(1), -1), Some(1));
}

#[test]
fn a_description_is_an_action_rows_second_line() {
    let described = Item::action("Open…").with_description("Choose a file to edit");
    assert!(
        matches!(&described, Item::Action { description: Some(copy), .. } if copy == "Choose a file to edit")
    );

    // Nothing to put one under: a submenu's second line is the panel it opens.
    assert_eq!(Item::Separator.with_description("x"), Item::Separator);
    let submenu = Item::submenu("Open Recent", vec![Item::action("a")]);
    assert_eq!(submenu.clone().with_description("x"), submenu);
}

#[test]
fn a_tooltip_is_an_action_rows_hover_text() {
    let hinted = Item::action("Open…").with_tooltip("Choose a file to edit");
    assert!(
        matches!(&hinted, Item::Action { tooltip: Some(hint), .. } if hint == "Choose a file to edit")
    );

    // A submenu row is hovered to open it, and a separator is not a row.
    assert_eq!(Item::Separator.with_tooltip("x"), Item::Separator);
    let submenu = Item::submenu("Open Recent", vec![Item::action("a")]);
    assert_eq!(submenu.clone().with_tooltip("x"), submenu);
}

#[test]
fn an_indent_moves_action_and_submenu_rows() {
    let nested = Item::action("Heading").indented(2);
    assert!(matches!(&nested, Item::Action { indent: 2, .. }));
    let submenu = Item::submenu("Section", vec![Item::action("a")]).indented(1);
    assert!(matches!(&submenu, Item::Submenu { indent: 1, .. }));

    assert_eq!(Item::Separator.indented(1), Item::Separator);
}

#[test]
fn a_long_description_is_its_own_tooltip() {
    // The row clips the sentence, so the pairing is what the caller wants —
    // and one string means the two cannot drift apart.
    let long = Item::action("Open…").with_long_description("Choose a file to edit");
    assert_eq!(
        long,
        Item::action("Open…")
            .with_description("Choose a file to edit")
            .with_tooltip("Choose a file to edit")
    );
}

#[test]
fn the_builders_leave_each_others_fields_alone() {
    // Every builder rewrites the row it is given, so one that reached for the
    // wrong field would silently drop what an earlier call had put there.
    let full = Item::action("Save")
        .with_icon(ui::icons::glyph::Bell)
        .with_keystroke("⌘S")
        .with_trailing("4 KB")
        .with_description("Write the file to disk")
        .with_tooltip("Write the file to disk, overwriting what is there")
        .checked(true)
        .disabled(true);
    assert!(matches!(
        &full,
        Item::Action {
            icon: Some(_),
            keystroke: Some(_),
            trailing: Some(_),
            description: Some(_),
            tooltip: Some(_),
            checked: true,
            enabled: false,
            ..
        }
    ));
    assert!(!full.selectable(), "and disabled still means disabled");
}

#[test]
fn an_inline_description_is_a_description_on_the_label_line() {
    let row = Item::action("/review").with_inline_description("Review the diff");
    assert!(matches!(
        &row,
        Item::Action {
            description: Some(_),
            inline: true,
            ..
        }
    ));
    assert!(matches!(
        Item::action("/review").with_description("Review the diff"),
        Item::Action { inline: false, .. }
    ));
    assert_eq!(
        Item::Separator.with_inline_description("x"),
        Item::Separator
    );
}

#[test]
fn a_separator_carries_nothing() {
    assert_eq!(Item::Separator.with_keystroke("⌘K"), Item::Separator);
    assert_eq!(Item::Separator.disabled(true), Item::Separator);
    assert!(!Item::Separator.selectable());
    assert!(Item::action("a").selectable());
    assert!(!Item::action("a").disabled(true).selectable());
}

#[test]
fn the_keyboard_steps_over_a_heading() {
    let heading = Item::Heading("Turn into".into());
    assert_eq!(heading.clone().with_icon(icons::glyph::Check), heading);
    assert!(!heading.selectable());
    let items = vec![heading, Item::action("a")];
    assert_eq!(next_selectable(&items, None, 1), Some(1));
    assert_eq!(next_selectable(&items, Some(1), 1), Some(1));
}

/// `a · Copy As › (Text · More › (Base64)) · ─ · b(disabled) · Empty ›() · c`
fn nested() -> Vec<Item> {
    vec![
        Item::action("a"),
        Item::submenu(
            "Copy As",
            vec![
                Item::action("Text"),
                Item::submenu("More", vec![Item::action("Base64")]),
            ],
        ),
        Item::Separator,
        Item::action("b").disabled(true),
        Item::submenu("Empty", vec![]),
        Item::action("c"),
    ]
}

#[test]
fn a_path_names_one_row_at_any_depth() {
    let items = nested();
    assert_eq!(at(&items, &[0]), Some(&Item::action("a")));
    assert_eq!(at(&items, &[1, 0]), Some(&Item::action("Text")));
    assert_eq!(at(&items, &[1, 1, 0]), Some(&Item::action("Base64")));
    // An index that runs off a level, and a level that is not a submenu.
    assert_eq!(at(&items, &[1, 9]), None);
    assert_eq!(at(&items, &[0, 0]), None);
    assert_eq!(at(&items, &[]), None);
    // The empty path is the menu itself.
    assert_eq!(items_at(&items, &[]).map(<[Item]>::len), Some(6));
    assert_eq!(items_at(&items, &[1, 1]).map(<[Item]>::len), Some(1));
}

#[test]
fn a_submenu_with_nothing_in_it_cannot_be_landed_on() {
    let items = nested();
    assert!(items[1].selectable());
    assert!(!items[4].selectable());
    assert!(
        !Item::submenu("x", vec![Item::action("y")])
            .disabled(true)
            .selectable()
    );
    // …and the keyboard steps over it like any other dead row: 1 → 5, not 4.
    assert_eq!(next_selectable(&items, Some(1), 1), Some(5));
}

#[test]
fn pointing_at_a_submenu_row_is_what_opens_it() {
    let items = nested();
    let mut cursor = Cursor::default();

    assert!(cursor.point_at(&items, &[0]));
    assert_eq!(cursor.open(), &[] as &[usize]);
    assert_eq!(cursor.row(), Some(0));
    // Reporting the same row again is not a repaint.
    assert!(!cursor.point_at(&items, &[0]));

    // The submenu row goes down instead of lighting, and nothing inside the
    // fresh panel is live until the pointer moves into it.
    assert!(cursor.point_at(&items, &[1]));
    assert_eq!(cursor.open(), &[1]);
    assert_eq!(cursor.row(), None);
    assert_eq!(cursor.path(), None);
    assert!(cursor.nested());

    // A row inside it, then the sibling that closes the whole chain again.
    assert!(cursor.point_at(&items, &[1, 0]));
    assert_eq!(cursor.path(), Some(vec![1, 0]));
    assert!(cursor.point_at(&items, &[0]));
    assert!(!cursor.nested());
}

#[test]
fn the_arrows_walk_levels() {
    let items = nested();
    let mut cursor = Cursor::default();

    // Nothing live, nothing to descend into.
    assert!(!cursor.descend(&items));
    assert!(!cursor.ascend());

    cursor.step(&items, 1);
    assert_eq!(cursor.row(), Some(0));
    // An action row is not a level.
    assert!(!cursor.descend(&items));

    cursor.step(&items, 1);
    assert_eq!(cursor.row(), Some(1));
    assert!(cursor.descend(&items));
    assert_eq!(cursor.open(), &[1]);
    // Descending lands on the first row the submenu has, unlike hovering.
    assert_eq!(cursor.row(), Some(0));

    // Two levels down, then all the way back out to where it started.
    cursor.step(&items, 1);
    assert!(cursor.descend(&items));
    assert_eq!(cursor.path(), Some(vec![1, 1, 0]));
    assert!(cursor.ascend());
    assert_eq!(cursor.path(), Some(vec![1, 1]));
    assert!(cursor.ascend());
    assert_eq!(cursor.path(), Some(vec![1]));
    assert!(!cursor.ascend());
}

#[test]
fn each_panel_lights_the_row_below_it() {
    let items = nested();
    let mut cursor = Cursor::default();
    cursor.point_at(&items, &[1, 1, 0]);
    // The two rows holding the chain open, then the live one, then nothing.
    assert_eq!(cursor.lit(0), Some(1));
    assert_eq!(cursor.lit(1), Some(1));
    assert_eq!(cursor.lit(2), Some(0));
    assert_eq!(cursor.lit(3), None);
}

#[test]
fn a_chain_that_no_longer_resolves_moves_nothing() {
    // The menus are re-shaped every render, so a cursor can outlive its rows.
    let mut cursor = Cursor::default();
    cursor.point_at(&nested(), &[1, 1, 0]);
    let flat = items();
    cursor.step(&flat, 1);
    assert_eq!(cursor.row(), Some(0));
    assert!(!cursor.descend(&flat));
}

fn segmented() -> Vec<Item> {
    vec![
        Item::action("above"),
        Item::segmented(
            [
                Segment::new(icons::glyph::Check, "Lanes"),
                Segment::new(icons::glyph::ChevronRight, "List"),
                Segment::new(icons::glyph::ChevronDown, "Table"),
            ],
            1,
        ),
        Item::action("below"),
    ]
}

#[test]
fn a_segmented_row_is_landed_on_at_its_selection() {
    let items = segmented();
    let mut cursor = Cursor::default();
    cursor.step(&items, 1);
    assert_eq!(cursor.segment(), None);
    assert!(!cursor.slide(&items, 1));

    cursor.step(&items, 1);
    assert_eq!(cursor.row(), Some(1));
    assert_eq!(cursor.segment(), Some(1));
    // A pick names the segment after the row.
    assert_eq!(cursor.path(), Some(vec![1, 1]));

    cursor.step(&items, 1);
    assert_eq!(cursor.segment(), None);
    assert_eq!(cursor.path(), Some(vec![2]));
}

#[test]
fn sliding_stops_at_either_end() {
    let items = segmented();
    let mut cursor = Cursor::default();
    cursor.point_at(&items, &[1]);
    assert!(cursor.slide(&items, 1));
    assert_eq!(cursor.segment(), Some(2));
    assert!(cursor.slide(&items, 1));
    assert_eq!(cursor.segment(), Some(2));
    assert!(cursor.slide(&items, -1));
    assert!(cursor.slide(&items, -1));
    assert!(cursor.slide(&items, -1));
    assert_eq!(cursor.path(), Some(vec![1, 0]));
}

#[test]
fn pointing_at_a_segment_lights_it() {
    let items = segmented();
    let mut cursor = Cursor::default();
    assert!(cursor.point_at(&items, &[1, 2]));
    assert_eq!(cursor.row(), Some(1));
    assert_eq!(cursor.segment(), Some(2));
    assert!(!cursor.point_at(&items, &[1, 2]));
    assert!(cursor.point_at(&items, &[1, 0]));
    assert!(cursor.point_at(&items, &[0]));
    assert_eq!(cursor.segment(), None);
    // A segment path names no item; less its last index it names the row.
    assert_eq!(at(&items, &[1, 0]), None);
    assert!(matches!(at(&items, &[1]), Some(Item::Segmented { .. })));
}

#[test]
fn a_disabled_or_empty_segmented_row_is_stepped_over() {
    assert!(!Item::segmented([], 0).selectable());
    assert!(!segmented()[1].clone().disabled(true).selectable());
    assert!(segmented()[1].selectable());
}

#[test]
fn a_note_is_read_and_never_landed_on() {
    let note = Item::Note("1,204 words".into());
    assert_eq!(note.clone().with_icon(icons::glyph::Check), note);
    assert_eq!(note.clone().disabled(true), note);
    assert!(!note.selectable());
}

#[test]
fn disabled_flag_can_reenable_menu_items() {
    for item in [
        Item::action("Open"),
        Item::submenu("More", vec![Item::action("Open")]),
    ] {
        assert!(!item.clone().disabled(true).selectable());
        assert!(item.disabled(true).disabled(false).selectable());
    }
}
