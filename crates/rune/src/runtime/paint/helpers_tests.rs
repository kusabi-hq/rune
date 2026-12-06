use super::*;
use crate::ParagraphAttrs;
use crate::edit::Block;

fn attrs(indent: f32, first: f32) -> ParagraphAttrs {
    let mut a = ParagraphAttrs::default();
    a.indent = indent;
    a.first_line_indent = first;
    a
}

#[test]
fn a_marker_starts_where_the_layout_starts_the_first_line() {
    // The layout rounds each indent on its own and never starts a line left of 0.
    assert_eq!(marker_x(0.0, Some(&attrs(10.25, 10.25)), 1.0), 20.0);
    assert_eq!(marker_x(4.0, Some(&attrs(10.4, 10.4)), 1.0), 24.0);
    assert_eq!(marker_x(0.0, Some(&attrs(0.0, -18.0)), 1.0), 0.0);
    assert_eq!(marker_x(10.0, Some(&attrs(0.0, -18.0)), 1.0), 0.0);
    assert_eq!(marker_x(10.0, Some(&attrs(36.0, -18.0)), 2.0), 46.0);
    assert_eq!(marker_x(10.0, None, 1.0), 10.0);
}

#[test]
fn a_list_item_shows_the_apps_label_in_place_of_the_fields_own() {
    assert_eq!(item_label(Block::Numbered(0), 3, None).as_deref(), Some("3."));
    assert_eq!(item_label(Block::Numbered(1), 3, Some("c)")).as_deref(), Some("c)"));
    assert_eq!(item_label(Block::Bullet(0), 0, Some("–")).as_deref(), Some("–"), "a bullet of the app's own is a label");
    assert_eq!(item_label(Block::Bullet(0), 0, None), None, "the field's bullet");
    assert_eq!(item_label(Block::Paragraph, 0, Some("1.")), None, "only a list item shows one");
}
