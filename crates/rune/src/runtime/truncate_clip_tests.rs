//! `El::truncate_clip`: one text node is a table cell, aligned in its fixed box and cut hard at
//! the box's edge, where a cell used to be a clipping row around a text.

use super::*;
use crate::{Align, Cx, El, Env, TextStyle, col, row, text};

const W: f32 = 64.0;
const H: f32 = 22.0;
const PAD: f32 = 4.0;
const ROWS: usize = 6;
/// Each column's text and alignment: start, centre and end, as a sheet aligns text and numbers.
const COLS: [(&str, Align); 3] = [("Text", Align::Start), ("Mid", Align::Center), ("42.5", Align::End)];

fn style() -> TextStyle { TextStyle::new(13.0, 400.0).lh(16.0) }

/// A cell built as a clipping row that aligns a text inside it.
fn boxed_cell(label: &str, align: Align) -> El {
    let cell = row().size(W, H).px(PAD).items_center().clip_soft(0.0).child(text(label).font(style()));
    match align {
        Align::Start => cell,
        Align::Center => cell.justify_center(),
        Align::End => cell.justify_end(),
    }
}

/// The same cell as one text node.
fn text_cell(label: &str, align: Align) -> El {
    text(label).font(style()).size(W, H).px(PAD).align(align).align_y(Align::Center).truncate_clip()
}

fn sheet(one_node: &bool, _: &mut Cx<bool>) -> El {
    let cell = if *one_node { text_cell } else { boxed_cell };
    col().children((0..ROWS).map(|_| row().children(COLS.iter().map(|&(label, align)| cell(label, align)))))
}

/// Every glyph's drawn rect and clip, in device px, in paint order.
fn glyphs<T>(rt: &Runtime<T>) -> Vec<([f32; 4], [f32; 4])> {
    rt.instances.iter().filter(|i| i.params[1] == crate::render::KIND_GLYPH).map(|i| (i.rect, i.clip)).collect()
}

#[test]
fn truncate_clip_is_one_line_and_other_cuts_replace_it() {
    let spec = |e: &El| e.text.clone().unwrap();
    let clipped = text("A long cell").wrap().truncate_clip();
    let t = spec(&clipped);
    assert!(t.hard_clip() && t.truncate_fade && !t.truncate && !t.wrap);
    assert!(!spec(&text("x").truncate_clip().truncate()).hard_clip(), "truncate replaces the clip");
    assert!(!spec(&text("x").truncate_clip().truncate_fade()).hard_clip(), "truncate_fade replaces the clip");
    assert!(!spec(&text("x").truncate_clip().max_lines(2)).hard_clip(), "a line clamp replaces the clip");
    assert!(!spec(&text("x").truncate_fade()).hard_clip());
}

#[test]
fn a_text_cell_places_its_glyphs_where_a_boxed_cell_did_with_half_the_nodes() {
    for scale in [1.0, 2.0] {
        let size = (W * COLS.len() as f32, H * ROWS as f32);
        let mut boxed = Runtime::new(false, sheet, size, Env::new(true, scale));
        let mut one = Runtime::new(true, sheet, size, Env::new(true, scale));
        boxed.frame(0.0);
        one.frame(0.0);
        let cells = ROWS * COLS.len();
        // The column and each row are the same in both; each cell drops its box.
        assert_eq!(boxed.tree.nodes.len() - one.tree.nodes.len(), cells, "{scale}x: one node fewer per cell");
        assert_eq!((boxed.tree.nodes.len(), one.tree.nodes.len()), (1 + ROWS + 2 * cells, 1 + ROWS + cells), "{scale}x: two nodes a cell, then one");
        let (a, b) = (glyphs(&boxed), glyphs(&one));
        assert_eq!(a.len(), b.len(), "{scale}x: glyph count");
        for (k, ((ra, _), (rb, _))) in a.iter().zip(&b).enumerate() {
            let off = (0..2).map(|j| (ra[j] - rb[j]).abs()).fold(0.0, f32::max);
            assert!(off <= 0.5, "{scale}x glyph {k}: boxed at {ra:?}, one node at {rb:?}");
        }
    }
}

/// A row of three cells: a long text that runs past its cell, aligned `align`, between two others.
fn overflowing(align: &Align, _: &mut Cx<Align>) -> El {
    row()
        .child(text_cell("left", Align::Start))
        .child(text_cell("A long text that runs well past its own cell", *align).key("long"))
        .child(text_cell("right", Align::Start))
}

#[test]
fn a_text_cell_cuts_its_glyphs_hard_at_its_own_edge() {
    for scale in [1.0, 2.0] {
        for align in [Align::Start, Align::Center, Align::End] {
            let mut rt = Runtime::new(align, overflowing, (3.0 * W, H), Env::new(true, scale));
            rt.frame(0.0);
            let (x0, x1) = (W * scale, 2.0 * W * scale);
            let long: Vec<_> = rt.instances.iter()
                .filter(|i| i.params[1] == crate::render::KIND_GLYPH && i.clip[0] >= x0 - 0.5 && i.clip[2] <= x1 + 0.5)
                .collect();
            assert!(!long.is_empty(), "{scale}x {align:?}: the long cell draws glyphs clipped to it");
            for i in &long {
                // The cut is the cell's edge (its padding box), not the content box inside the padding.
                assert!((i.clip[0] - x0).abs() <= 1.0 && (i.clip[2] - x1).abs() <= 1.0,
                    "{scale}x {align:?}: clip {:?} is not the cell's edges {x0}..{x1}", i.clip);
                let (fades, _) = crate::render::unpack_fade(i.fade);
                assert_eq!(fades, [0.0; 4], "{scale}x {align:?}: a hard cut does not fade");
            }
            let left = long.iter().map(|i| i.rect[0]).fold(f32::MAX, f32::min);
            let right = long.iter().map(|i| i.rect[0] + i.rect[2]).fold(f32::MIN, f32::max);
            match align {
                Align::Start => assert!(left >= x0 && right > x1, "{scale}x: starts in the cell and runs out past its end"),
                Align::End => assert!(left < x0 && right <= x1, "{scale}x: ends in the cell and runs out past its start"),
                Align::Center => assert!(left < x0 && right > x1, "{scale}x: runs out past both edges"),
            }
        }
    }
}
