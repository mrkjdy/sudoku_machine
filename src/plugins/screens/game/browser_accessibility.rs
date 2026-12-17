use bevy::{a11y::AccessibilityNode, input_focus::InputFocus, prelude::*, window::PrimaryWindow};
use wasm_bindgen::JsValue;
use web_sys::{Document, Element};

use crate::plugins::common::bundles::puzzle_cell::{
    PuzzleCell, PuzzleCellBoard, PuzzleCellPosition, PUZZLE_BOARD_LABEL,
};

use super::browser_info::{BrowserInfo, InfoAccess};

pub(super) struct BrowserGrid {
    info: BrowserInfo,
    canvas: Element,
    rows: Vec<Element>,
    cells: Vec<Vec<Element>>,
}

impl BrowserGrid {
    fn new(
        document: &Document,
        canvas: Element,
        board: &PuzzleCellBoard,
        opener: Entity,
    ) -> Result<Self, JsValue> {
        let mut grid = Self {
            info: BrowserInfo::new(document, &canvas, opener)?,
            canvas,
            rows: Vec::with_capacity(board.rows),
            cells: Vec::with_capacity(board.rows),
        };

        // Canvas fallback children are available to assistive technology. Keep DOM
        // focus on the canvas so winit continues to receive keyboard events.
        for row in 1..=board.rows {
            let row_element = document.create_element("div")?;
            row_element.set_attribute("role", "row")?;
            row_element.set_attribute("aria-rowindex", &row.to_string())?;
            let mut cells = Vec::with_capacity(board.cols);
            for col in 1..=board.cols {
                let cell = document.create_element("div")?;
                cell.set_attribute("role", "gridcell")?;
                cell.set_attribute("aria-colindex", &col.to_string())?;
                cell.set_id(&format!("sudoku-cell-{row}-{col}"));
                row_element.append_child(&cell)?;
                cells.push(cell);
            }
            grid.canvas.append_child(&row_element)?;
            grid.rows.push(row_element);
            grid.cells.push(cells);
        }
        grid.canvas.set_attribute("role", "grid")?;
        grid.canvas
            .set_attribute("aria-label", PUZZLE_BOARD_LABEL)?;
        grid.canvas
            .set_attribute("aria-rowcount", &board.rows.to_string())?;
        grid.canvas
            .set_attribute("aria-colcount", &board.cols.to_string())?;
        Ok(grid)
    }

    fn cell(&self, position: &PuzzleCellPosition) -> &Element {
        &self.cells[position.row][position.col]
    }
}

impl Drop for BrowserGrid {
    fn drop(&mut self) {
        let _ = self.canvas.remove_attribute("aria-activedescendant");
        for row in &self.rows {
            row.remove();
        }
        for attribute in ["role", "aria-label", "aria-rowcount", "aria-colcount"] {
            let _ = self.canvas.remove_attribute(attribute);
        }
    }
}

pub(super) fn sync_board(
    board: Option<Res<PuzzleCellBoard>>,
    mut focus: ResMut<InputFocus>,
    window: Query<&Window, With<PrimaryWindow>>,
    cells: Query<(&PuzzleCellPosition, Ref<AccessibilityNode>), With<PuzzleCell>>,
    browser: NonSendMut<Option<BrowserGrid>>,
    mut info: InfoAccess,
) {
    let browser = browser.into_inner();
    let (Some(board), Some(opener)) = (board, info.opener.as_ref().map(|opener| **opener)) else {
        *browser = None;
        return;
    };

    let result = (|| -> Result<(), JsValue> {
        let Ok(window) = window.single() else {
            return Ok(());
        };
        let created = browser.is_none() || board.is_added();
        if created {
            let Some(document) = web_sys::window().and_then(|window| window.document()) else {
                return Ok(());
            };
            let Some(canvas) =
                document.query_selector(window.canvas.as_deref().unwrap_or("canvas"))?
            else {
                return Ok(());
            };
            *browser = None;
            *browser = Some(BrowserGrid::new(&document, canvas, &board, opener)?);
        }
        let grid = browser.as_mut().unwrap();

        for (position, node) in &cells {
            if created || node.is_changed() {
                let cell = grid.cell(position);
                if let Some(label) = node.label() {
                    cell.set_attribute("aria-label", label)?;
                }
                cell.set_text_content(node.value());
                if node.is_read_only() {
                    cell.set_attribute("aria-readonly", "true")?;
                }
            }
        }
        grid.info
            .sync(&grid.canvas, &grid.rows, window, &mut info, &mut focus)?;
        if info.dialog.is_none() && (created || focus.is_changed()) {
            if let Some((position, _)) = focus.get().and_then(|entity| cells.get(entity).ok()) {
                grid.canvas
                    .set_attribute("aria-activedescendant", &grid.cell(position).id())?;
            } else {
                grid.canvas.remove_attribute("aria-activedescendant")?;
            }
        }
        Ok(())
    })();
    if let Err(error) = result {
        warn!("Could not update the browser accessibility grid: {error:?}");
    }
}
