//! `Cx::pages`: the page count of a paged text field, read like a layout rect.

use super::*;
use super::key_index::{self, KeyIndex};

/// The prefix of a page-count read's key (`Cx::pages`): its "rect" holds the count as its width.
pub(super) const PAGES: &str = "\u{1}pages:";
/// The prefix of a per-page span read's key (`Cx::page_span`): `"\u{1}page-span:{page}:{key}"`.
pub(super) const PAGE_SPAN: &str = "\u{1}page-span:";

impl<S> Cx<S> {
    /// How many pages the paged text field keyed `key` holds ([`El::page_flow`](crate::El::page_flow)),
    /// or `None` when there is no such field yet. It is the count of the layout this commit
    /// made: a view that reads it re-runs, in the same commit, when an edit adds or removes a
    /// page, so the pages an app draws behind the field and the count it shows are never a
    /// frame behind the text. Nothing re-runs while the count holds.
    #[track_caller]
    pub fn pages(&self, key: &str) -> Option<usize> {
        self.layout_with(&format!("{PAGES}{key}"), |r| r[2] as usize)
    }

    /// `[top_pt, height_pt, section_index, 0.0]` for page `page` of a multi-section paged field
    /// (`El::page_sections`), or `None` if not laid out yet.
    #[track_caller]
    pub fn page_span(&self, key: &str, page: usize) -> Option<[f32; 4]> {
        self.layout_with(&format!("{PAGE_SPAN}{page}:{key}"), |r| r).filter(|r| r[1] > 0.0)
    }
}

impl RuntimeCore {
    /// The "rect" of the page-count read of the field keyed `key`: its count as the width.
    pub(super) fn pages_of(&self, nodes: &[Node], index: Option<&KeyIndex>, key: &str) -> Option<[f32; 4]> {
        let i = match index {
            Some(index) => index.first(nodes, key),
            None => key_index::scan_first(nodes, key),
        }?;
        if let Some(laid) = nodes[i].text_layout.as_ref() {
            let spans = laid.page_spans();
            if !spans.is_empty() {
                return Some([0.0, 0.0, spans.len() as f32, nodes[i].local.h]);
            }
        }
        let flow = nodes[i].text.as_ref()?.cold.page_flow?;
        Some([0.0, 0.0, flow.pages(nodes[i].local.h) as f32, nodes[i].local.h])
    }

    pub(super) fn page_span_of(&self, nodes: &[Node], index: Option<&KeyIndex>, rest: &str) -> Option<[f32; 4]> {
        let (page, key) = rest.split_once(':')?;
        let page: usize = page.parse().ok()?;
        let i = match index {
            Some(index) => index.first(nodes, key),
            None => key_index::scan_first(nodes, key),
        }?;
        let spans = nodes[i].text_layout.as_ref()?.page_spans();
        if let Some(&(top, height, sec)) = spans.get(page) {
            return Some([top, height, sec as f32, 0.0]);
        }
        let flow = nodes[i].text.as_ref()?.cold.page_flow?;
        Some([flow.page_top(page), flow.height, 0.0, 0.0])
    }
}
