use std::cell::Cell;

use crate::{Cx, El, Env, Runtime, TextEdit, TextStyle, col, text_input};

thread_local! {
    static READ: Cell<Option<[f32; 4]>> = const { Cell::new(None) };
}

struct Two {
    doc: TextEdit,
    query: TextEdit,
    range: std::ops::Range<usize>,
}

fn view(s: &Two, cx: &mut Cx<Two>) -> El {
    READ.with(|r| r.set(cx.field_range_rect("doc", s.range.clone())));
    let style = TextStyle::new(15.0, 400.0);
    col()
        .w_full()
        .h_full()
        .padding(20.0)
        .gap(10.0)
        .child(text_input(&s.query, style).key("query").w_full().on_edit(|s: &mut Two| &mut s.query))
        .child(text_input(&s.doc, style).key("doc").w_full().on_edit(|s: &mut Two| &mut s.doc))
}

fn two(range: std::ops::Range<usize>) -> Runtime<Two> {
    let text = "first line\nsecond line\nthird line with the word here";
    let mut query = TextEdit::new("word");
    query.focused = true;
    Runtime::new(Two { doc: TextEdit::new(text), query, range }, view, (400.0, 300.0), Env::new(true, 2.0))
}

#[test]
fn an_unfocused_field_tells_where_its_bytes_are() {
    let text = "first line\nsecond line\nthird line with the word here";
    let at = text.find("word").unwrap();
    let mut rt = two(at..at + 4);
    rt.frame(0.0);
    rt.frame(0.016);
    let word = READ.with(Cell::get).expect("the word's box");
    let els = rt.elements();
    let doc = els.iter().find(|e| e.key.as_deref() == Some("doc")).expect("doc").rect;
    assert!(!els.iter().find(|e| e.key.as_deref() == Some("doc")).unwrap().focused, "the doc field has no keyboard");
    // On the third line of the field, inside it, and about four letters wide.
    assert!(word[1] > doc[1] + 2.0 * 15.0 && word[1] + word[3] <= doc[1] + doc[3] + 1.0, "{word:?} in {doc:?}");
    assert!(word[0] > doc[0] && word[2] > 15.0 && word[2] < 60.0, "{word:?}");

    // The same bytes, selected while the field has the keyboard, have the same box.
    rt.update(|s, _| {
        s.query.focused = false;
        s.doc.focused = true;
        s.doc.set_selection(at, at + 4);
    });
    rt.frame(0.032);
    rt.frame(0.048);
    let boxes = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("doc")).and_then(|e| e.caret);
    assert!(boxes.is_some_and(|c| (c[1] - word[1]).abs() < 1.0), "caret {boxes:?} on the word's line {word:?}");
}

#[test]
fn an_empty_or_out_of_range_read_is_none() {
    let mut rt = two(3..3);
    rt.frame(0.0);
    assert_eq!(READ.with(Cell::get), None);
    let mut rt = two(500..504);
    rt.frame(0.0);
    rt.frame(0.016);
    assert_eq!(READ.with(Cell::get), None);
}
