//! A grid's cells are named by column letter and read row by row across panes.

use accesskit::{NodeId, Role, TreeUpdate};
use rustc_hash::FxHashMap;

use crate::{AccessibilityLink, Cx, El, Env, Runtime, col, row, text};

fn node<'a>(tree: &'a TreeUpdate, key: &str) -> &'a accesskit::Node {
    tree.nodes.iter().find(|(_, n)| n.author_id() == Some(key)).map(|(_, n)| n).unwrap_or_else(|| panic!("no node {key}"))
}

fn cell(key: &'static str, r: usize, c: usize, letter: &'static str) -> El {
    text("42").key(key).role("gridcell").label(format!("{letter}{r}, 42")).row_index(r).column_index(c).column_index_text(letter)
}

#[test]
fn column_letters_reach_the_accesskit_tree_and_its_dump() {
    fn view(_: &(), _: &mut Cx<()>) -> El {
        col().size(400.0, 200.0).child(
            col().key("sheet").role("grid").label("Sheet").row_count(1_048_576).column_count(16_384).child(
                row().role("row").row_index(3)
                    .child(text("B").key("head-b").role("columnheader").column_index(2).column_index_text("B"))
                    .child(cell("b3", 3, 2, "B"))
                    .child(text("3").key("row-3").role("rowheader").row_index(3).row_index_text("3")),
            ),
        )
    }
    let mut rt = Runtime::new((), view, (400.0, 200.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let tree = rt.accessibility_tree();
    let b3 = node(&tree, "b3");
    assert_eq!(b3.role(), Role::GridCell);
    assert_eq!(b3.column_index_text(), Some("B"));
    assert_eq!((b3.row_index(), b3.column_index()), (Some(2), Some(1)));
    assert_eq!(node(&tree, "head-b").column_index_text(), Some("B"));
    assert_eq!(node(&tree, "row-3").row_index_text(), Some("3"));
    assert_eq!(node(&tree, "sheet").column_index_text(), None);
    let json = rt.accessibility_json();
    let dumped = serde_json::to_string(&json).unwrap();
    assert!(dumped.contains("\"columnIndexText\":\"B\""), "{dumped}");
}

#[test]
fn reading_order_interleaves_panes_row_by_row_and_reaches_the_adapter() {
    struct S { ordered: bool }
    // Two unnamed panes, as a sheet with a frozen column draws: the frozen one holds column A of
    // every row, the other the rest, each cell a `gridcell` of the grid. Tree order is pane by
    // pane; the order (row times the column count, plus the column) makes it row by row.
    fn view(s: &S, _: &mut Cx<S>) -> El {
        let cell = |r: usize, c: usize, key: &'static str| {
            let e = text(key).key(key).role("gridcell").row_index(r).column_index(c);
            if s.ordered { e.reading_order((r * 10 + c) as i64) } else { e }
        };
        col().size(400.0, 200.0).child(
            col().key("sheet").role("grid").label("Sheet").row_count(2).column_count(2)
                .child(col().children([cell(1, 1, "a1"), cell(2, 1, "a2")]))
                .child(col().children([cell(1, 2, "b1"), cell(2, 2, "b2")])),
        )
    }
    let mut rt = Runtime::new(S { ordered: false }, view, (400.0, 200.0), Env::new(true, 1.0));
    rt.frame(0.0);
    let mut link = AccessibilityLink::new();
    link.activate();
    let mut sent: FxHashMap<NodeId, accesskit::Node> = FxHashMap::default();
    let take = |update: accesskit::TreeUpdate, sent: &mut FxHashMap<NodeId, accesskit::Node>| {
        for (id, node) in update.nodes { sent.insert(id, node); }
    };
    let order = |sent: &FxHashMap<NodeId, accesskit::Node>| -> Vec<String> {
        let sheet = sent.values().find(|n| n.author_id() == Some("sheet")).expect("the grid");
        sheet.children().iter().map(|id| sent[id].author_id().unwrap_or("").to_string()).collect()
    };
    take(link.service(&mut rt, "Window").expect("initial tree"), &mut sent);
    assert_eq!(order(&sent), ["a1", "a2", "b1", "b2"], "tree order without an order");

    rt.update(|s, _| s.ordered = true);
    rt.frame(1.0 / 60.0);
    take(link.service(&mut rt, "Window").expect("the order changed the grid's children"), &mut sent);
    assert_eq!(order(&sent), ["a1", "b1", "a2", "b2"], "row by row with an order");

    rt.update(|s, _| s.ordered = false);
    rt.frame(2.0 / 60.0);
    take(link.service(&mut rt, "Window").expect("and back"), &mut sent);
    assert_eq!(order(&sent), ["a1", "a2", "b1", "b2"]);
}
