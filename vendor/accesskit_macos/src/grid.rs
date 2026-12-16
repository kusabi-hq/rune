// Rune: NSAccessibility's table, row and cell attributes over AccessKit's row and column properties, so
// VoiceOver reads a cell with its position and its headers. Rows and cells are looked for under
// the grid and its row groups, the way a mounted window of a large grid holds them: a cell's
// index is its own `row_index` and `column_index`, else its row's, else its place among the
// siblings.

use accesskit::Role;
use accesskit_consumer::{FullNodeId, NodeRef};

use crate::filters::filter;

pub(crate) fn is_grid_role(role: Role) -> bool {
    matches!(role, Role::Grid | Role::Table | Role::TreeGrid | Role::ListGrid)
}

pub(crate) fn is_cell_role(role: Role) -> bool {
    matches!(role, Role::Cell | Role::GridCell | Role::ColumnHeader | Role::RowHeader)
}

/// A cell of a grid with the 0-based place it takes.
#[derive(Clone, Copy)]
pub(crate) struct Cell<'a> {
    pub(crate) node: NodeRef<'a>,
    pub(crate) row: usize,
    pub(crate) column: usize,
}

/// Every cell the grid holds now, in tree order.
pub(crate) fn cells<'a>(grid: &NodeRef<'a>) -> Vec<Cell<'a>> {
    let mut out = Vec::new();
    let mut next_row = 0;
    collect(grid, &mut next_row, &mut out, 0);
    out
}

fn collect<'a>(parent: &NodeRef<'a>, next_row: &mut usize, out: &mut Vec<Cell<'a>>, depth: usize) {
    for child in parent.filtered_children(filter) {
        match child.role() {
            Role::Row => {
                let row = child.data().row_index().unwrap_or(*next_row);
                *next_row = row + 1;
                for (ordinal, cell) in child.filtered_children(filter).filter(|c| is_cell_role(c.role())).enumerate() {
                    out.push(Cell {
                        node: cell,
                        row: cell.data().row_index().unwrap_or(row),
                        column: cell.data().column_index().unwrap_or(ordinal),
                    });
                }
            }
            Role::RowGroup if depth == 0 => collect(&child, next_row, out, depth + 1),
            role if is_cell_role(role) => {
                let row = child.data().row_index().unwrap_or(*next_row);
                out.push(Cell { node: child, row, column: child.data().column_index().unwrap_or(0) });
            }
            _ => {}
        }
    }
}

impl Cell<'_> {
    pub(crate) fn row_span(&self) -> usize {
        self.node.data().row_span().map_or(1, |n| n.max(1))
    }

    pub(crate) fn column_span(&self) -> usize {
        self.node.data().column_span().map_or(1, |n| n.max(1))
    }
}

/// The rows the grid holds now, in tree order.
#[allow(dead_code)]
pub(crate) fn rows<'a>(grid: &NodeRef<'a>) -> Vec<NodeRef<'a>> {
    let mut out = Vec::new();
    for child in grid.filtered_children(filter) {
        match child.role() {
            Role::Row => out.push(child),
            Role::RowGroup => out.extend(child.filtered_children(filter).filter(|c| c.role() == Role::Row)),
            _ => {}
        }
    }
    out
}

/// The grid a cell belongs to.
pub(crate) fn containing_grid<'a>(cell: &NodeRef<'a>) -> Option<NodeRef<'a>> {
    cell.filtered_parent(&filter).and_then(|p| {
        if is_grid_role(p.role()) {
            Some(p)
        } else {
            p.filtered_parent(&filter).filter(|g| is_grid_role(g.role())).or_else(|| {
                p.filtered_parent(&filter)
                    .and_then(|g| g.filtered_parent(&filter))
                    .filter(|g| is_grid_role(g.role()))
            })
        }
    })
}

/// A cell's place in its grid: the cell, its 0-based row and column.
pub(crate) fn place_of<'a>(cell: &NodeRef<'a>) -> Option<Cell<'a>> {
    let grid = containing_grid(cell)?;
    let id: FullNodeId = cell.id();
    cells(&grid).into_iter().find(|c| c.node.id() == id)
}

/// The grid's cells of one role.
pub(crate) fn headers<'a>(grid: &NodeRef<'a>, role: Role) -> Vec<NodeRef<'a>> {
    cells(grid).into_iter().filter(|c| c.node.role() == role).map(|c| c.node).collect()
}

/// Headers over a cell's column, or beside its row.
pub(crate) fn headers_of<'a>(cell: &NodeRef<'a>, role: Role) -> Vec<NodeRef<'a>> {
    let (Some(place), Some(grid)) = (place_of(cell), containing_grid(cell)) else {
        return Vec::new();
    };
    cells(&grid)
        .into_iter()
        .filter(|c| c.node.role() == role && if role == Role::ColumnHeader { c.column == place.column } else { c.row == place.row })
        .map(|c| c.node)
        .collect()
}
