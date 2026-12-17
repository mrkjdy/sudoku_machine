use std::collections::HashSet;

use bevy::{
    input::touch::Touches,
    picking::{
        events::PointerDrag,
        pointer::{PointerButton, PointerId},
    },
    prelude::*,
    ui::ScrollPosition,
    ui_widgets::ScrollArea,
};

const DRAG_THRESHOLD: f32 = 6.0;

pub(crate) fn touch_scroll_plugin(app: &mut App) {
    app.add_observer(drag)
        .add_systems(Update, clear_finished_drags);
}

#[derive(Component, Clone, Default)]
#[require(ScrollArea)]
pub struct TouchScrollArea {
    dragged: HashSet<u64>,
}

impl TouchScrollArea {
    pub fn was_dragged(&self, pointer: PointerId) -> bool {
        matches!(pointer, PointerId::Touch(id) if self.dragged.contains(&id))
    }
}

pub fn is_drag(distance: Vec2) -> bool {
    distance.length_squared() >= DRAG_THRESHOLD.powi(2)
}

fn drag(
    mut drag: On<PointerDrag>,
    mut areas: Query<(&mut TouchScrollArea, &ComputedNode, &mut ScrollPosition)>,
) {
    let PointerId::Touch(id) = drag.pointer.id else {
        return;
    };
    if drag.button != PointerButton::Primary {
        return;
    }
    let Ok((mut area, layout, mut scroll)) = areas.get_mut(drag.entity) else {
        return;
    };
    drag.propagate(false);
    let delta = if area.dragged.contains(&id) {
        drag.delta.y
    } else if is_drag(drag.distance) {
        area.dragged.insert(id);
        drag.distance.y
    } else {
        return;
    };
    let max = (layout.content_size().y - layout.size().y) * layout.inverse_scale_factor();
    scroll.y = (scroll.y - delta).clamp(0.0, max.max(0.0));
}

fn clear_finished_drags(mut areas: Query<&mut TouchScrollArea>, touches: Option<Res<Touches>>) {
    let Some(touches) = touches else {
        return;
    };
    for mut area in &mut areas {
        if !area.dragged.is_empty() {
            area.dragged.retain(|&id| touches.get_pressed(id).is_some());
        }
    }
}
