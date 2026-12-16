//! `Cx::field_range_rect`: where some bytes of a text field are laid out, whether or not it has
//! the keyboard, read like a layout rect. A search that leaves the keyboard in its own field can
//! bring a hit in another field into view with it.

use super::*;
use super::key_index::{self, KeyIndex};

/// The prefix of a range read's key: `"\u{1}range:{start}:{end}:{key}"`.
pub(super) const RANGE: &str = "\u{1}range:";

impl<S> Cx<S> {
    /// The first line box of bytes `range` of the text field keyed `key`, `[x, y, w, h]` in
    /// window points after scrolling, as [`Cx::caret`] gives the caret: whether or not the field
    /// has the keyboard. `None` when there is no such field or the range is empty or past its
    /// text. Like [`Cx::layout`], a view that reads it re-runs when the box moves, and the box is
    /// unclipped layout points: an ancestor's [`El::scale`](crate::El::scale) isn't applied.
    #[track_caller]
    pub fn field_range_rect(&self, key: &str, range: std::ops::Range<usize>) -> Option<[f32; 4]> {
        if range.is_empty() {
            return None;
        }
        self.layout_with(&format!("{RANGE}{}:{}:{key}", range.start, range.end), |r| r).filter(|r| r[3] > 0.0)
    }
}

impl RuntimeCore {
    /// The "rect" of the range read `rest` (`"{start}:{end}:{key}"`): the first line box of those
    /// bytes, or a zero rect while they are not laid out.
    pub(super) fn range_of(&self, nodes: &[Node], index: Option<&KeyIndex>, rest: &str) -> Option<[f32; 4]> {
        let mut parts = rest.splitn(3, ':');
        let (a, b, key) = (parts.next()?.parse::<usize>().ok()?, parts.next()?.parse::<usize>().ok()?, parts.next()?);
        let i = match index {
            Some(index) => index.first(nodes, key),
            None => key_index::scan_first(nodes, key),
        }?;
        let n = &nodes[i];
        let none = Some([0.0; 4]);
        let (Some(inp), Some(spec), Some(laid)) = (n.input.as_ref(), n.text.as_ref(), n.text_layout.as_ref()) else { return none };
        if n.is_secure() || b > inp.edit.text.len() {
            return none;
        }
        let len = spec.content.len();
        let (da, db) = (inp.edit.display_index(a).min(len), inp.edit.display_index(b).min(len));
        if da >= db {
            return none;
        }
        let [ox, oy] = self.field_text_origin(nodes, i, inp, spec, laid);
        let s = self.env.scale;
        let first = laid.view().range_boxes(da, db, true).into_iter().next();
        first.map_or(none, |(bb, _)| Some([ox + bb.x0 as f32 / s, oy + bb.y0 as f32 / s, (bb.x1 - bb.x0) as f32 / s, (bb.y1 - bb.y0) as f32 / s]))
    }
}

#[cfg(test)]
#[path = "range_read_tests.rs"]
mod tests;
