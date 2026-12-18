use std::{cell::RefCell, rc::Rc};

use bevy::{
    a11y::AccessibilityNode, ecs::system::SystemParam, input_focus::InputFocus, prelude::*,
    ui::InteractionDisabled, ui_widgets::Activate, window::PrimaryWindow,
};
use wasm_bindgen::JsValue;
use web_sys::{Document, Element};

use crate::plugins::common::bundles::puzzle_cell::{
    PuzzleCell, PuzzleCellBoard, PuzzleCellPosition, PUZZLE_BOARD_LABEL,
};

use super::{
    browser_info::{BrowserButton, BrowserInfo, InfoAccess, VISUALLY_HIDDEN_STYLE},
    number_pad::{NumberPadKey, PadMode, MODE_DESCRIPTION, MODE_LABEL, PAD_LABEL},
};

type PadKeys<'w, 's> = Query<'w, 's, (Entity, &'static NumberPadKey, Has<InteractionDisabled>)>;

#[derive(SystemParam)]
pub(super) struct PadAccess<'w, 's> {
    keys: PadKeys<'w, 's>,
    mode: Res<'w, PadMode>,
}

pub(super) struct BrowserGrid {
    info: BrowserInfo,
    number_pad: BrowserNumberPad,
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
        keys: &PadKeys,
    ) -> Result<Self, JsValue> {
        let mut grid = Self {
            info: BrowserInfo::new(document, &canvas, opener)?,
            number_pad: BrowserNumberPad::new(document, &canvas, keys)?,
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

struct BrowserNumberPad {
    group: Element,
    buttons: Vec<(Entity, NumberPadKey, BrowserButton)>,
    presses: Rc<RefCell<Vec<Entity>>>,
}

impl BrowserNumberPad {
    fn new(document: &Document, canvas: &Element, keys: &PadKeys) -> Result<Self, JsValue> {
        let parent = canvas
            .parent_element()
            .ok_or_else(|| JsValue::from_str("Game canvas is detached"))?;
        // The number pad is a sibling so the Sudoku grid contains only rows and cells.
        let group = document.create_element("div")?;
        group.set_attribute("role", "group")?;
        group.set_attribute("aria-label", PAD_LABEL)?;
        group.set_attribute("style", VISUALLY_HIDDEN_STYLE)?;
        let presses = Rc::new(RefCell::new(Vec::new()));
        let mut keys: Vec<_> = keys.iter().collect();
        keys.sort_by_key(|(_, key, _)| **key);
        let mut buttons = Vec::with_capacity(keys.len());
        for (entity, &key, _) in keys {
            let activate = {
                let presses = presses.clone();
                move || presses.borrow_mut().push(entity)
            };
            let button = match key {
                NumberPadKey::Digit(digit) => BrowserButton::non_focusable(
                    document,
                    &format!("game-pad-{digit}"),
                    &digit.to_string(),
                    activate,
                )?,
                NumberPadKey::Erase => BrowserButton::non_focusable(
                    document,
                    "game-pad-erase",
                    PadMode::Digits.erase_label(),
                    activate,
                )?,
                NumberPadKey::ToggleMode => {
                    let button = BrowserButton::non_focusable(
                        document,
                        "game-pad-mode",
                        MODE_LABEL,
                        activate,
                    )?;
                    button.element.set_attribute("aria-keyshortcuts", "Space")?;
                    button
                        .element
                        .set_attribute("aria-description", MODE_DESCRIPTION)?;
                    button.element.set_attribute("aria-pressed", "false")?;
                    button
                }
            };
            if key == NumberPadKey::ToggleMode {
                group.insert_before(&button.element, group.first_child().as_ref())?;
            } else {
                group.append_child(&button.element)?;
            }
            buttons.push((entity, key, button));
        }
        parent.append_child(&group)?;
        Ok(Self {
            group,
            buttons,
            presses,
        })
    }

    fn sync(
        &self,
        keys: &PadKeys,
        mut mode: PadMode,
        modal: bool,
        commands: &mut Commands,
    ) -> Result<(), JsValue> {
        if self.group.has_attribute("hidden") != modal {
            self.group.toggle_attribute_with_force("hidden", modal)?;
        }
        for entity in self.presses.take() {
            if !modal {
                if let Ok((_, key, false)) = keys.get(entity) {
                    commands.trigger(Activate { entity });
                    if *key == NumberPadKey::ToggleMode {
                        mode = mode.toggled();
                    }
                }
            }
        }
        for (entity, key, button) in &self.buttons {
            let disabled = modal || !keys.get(*entity).is_ok_and(|(_, _, disabled)| !disabled);
            if button.element.has_attribute("aria-disabled") != disabled {
                if disabled {
                    button.element.set_attribute("aria-disabled", "true")?;
                } else {
                    button.element.remove_attribute("aria-disabled")?;
                }
            }
            match key {
                NumberPadKey::ToggleMode => {
                    let pressed = if mode == PadMode::Candidates {
                        "true"
                    } else {
                        "false"
                    };
                    if button.element.get_attribute("aria-pressed").as_deref() != Some(pressed) {
                        button.element.set_attribute("aria-pressed", pressed)?;
                    }
                }
                NumberPadKey::Erase
                    if button.element.text_content().as_deref() != Some(mode.erase_label()) =>
                {
                    button.element.set_text_content(Some(mode.erase_label()));
                }
                _ => {}
            }
        }
        Ok(())
    }
}

impl Drop for BrowserNumberPad {
    fn drop(&mut self) {
        self.group.remove();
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
    pad: PadAccess,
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
            *browser = Some(BrowserGrid::new(
                &document, canvas, &board, opener, &pad.keys,
            )?);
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
        grid.number_pad.sync(
            &pad.keys,
            *pad.mode,
            info.dialog.is_some(),
            &mut info.commands,
        )?;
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
