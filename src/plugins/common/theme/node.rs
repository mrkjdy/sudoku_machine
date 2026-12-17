use bevy::{input_focus::InputFocus, prelude::*, ui::InteractionDisabled};

use super::{button::ThemedButton, focus::FocusOutline, Theme};

#[derive(Component, Default)]
pub struct ThemedBackgroundColor;

#[derive(Component, Default)]
pub struct ThemedIconColor;

#[derive(Component, Default)]
pub struct ThemedBorderColor;

#[derive(Component, Default)]
pub struct ThemedBorderRadius;

#[derive(Component, Default)]
pub struct ThemedBorderRect;

type ThemedBorderQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Node,
        Has<ThemedBorderRadius>,
        Has<ThemedBorderRect>,
    ),
    Or<(With<ThemedBorderRadius>, With<ThemedBorderRect>)>,
>;

type ThemedBorderColorQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static mut BorderColor,
        Option<&'static FocusOutline>,
        Has<InteractionDisabled>,
    ),
    With<ThemedBorderColor>,
>;

pub fn themed_node_plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            theme_changed_system.run_if(resource_changed::<Theme>),
            themed_background_color_added_system,
            themed_icon_color_system,
            themed_border_radius_added_system,
            themed_border_rect_added_system,
        ),
    )
    .add_systems(PostUpdate, themed_border_color_system);
}

fn themed_icon_color_system(
    theme: Res<Theme>,
    disabled_buttons: Query<(), (With<ThemedButton>, With<InteractionDisabled>)>,
    mut icons: Query<(&mut ImageNode, Option<&ChildOf>), With<ThemedIconColor>>,
) {
    for (mut image, parent) in &mut icons {
        let color = if parent.is_some_and(|parent| disabled_buttons.contains(parent.parent())) {
            theme.disabled_text_color
        } else {
            theme.text_color
        };
        if image.color != color {
            image.color = color;
        }
    }
}

fn theme_changed_system(
    theme: Res<Theme>,
    mut background_color_query: Query<
        &mut BackgroundColor,
        (With<ThemedBackgroundColor>, Without<ThemedButton>),
    >,
    mut node_query: ThemedBorderQuery,
) {
    for mut background_color in &mut background_color_query {
        *background_color = theme.button_normal_background;
    }

    for (mut node, themed_radius, themed_rect) in &mut node_query {
        if themed_radius {
            node.border_radius = theme.border_radius;
        }
        if themed_rect {
            node.border = theme.border_rect;
        }
    }
}

fn themed_background_color_added_system(
    theme: Res<Theme>,
    mut background_color_query: Query<
        &mut BackgroundColor,
        (Added<ThemedBackgroundColor>, Without<ThemedButton>),
    >,
) {
    for mut background_color in &mut background_color_query {
        *background_color = theme.button_normal_background;
    }
}

fn themed_border_color_system(
    theme: Res<Theme>,
    input_focus: Res<InputFocus>,
    mut border_color_query: ThemedBorderColorQuery,
) {
    for (entity, mut border_color, focus_outline, disabled) in &mut border_color_query {
        let color = if disabled {
            theme.disabled_border_color
        } else if input_focus.get() == Some(entity) {
            focus_outline
                .and_then(|outline| outline.focused)
                .unwrap_or(theme.button_pressed_background.0)
        } else {
            focus_outline.map_or(theme.border_color, |outline| outline.normal)
        };
        border_color.set_if_neq(BorderColor::all(color));
    }
}

fn themed_border_radius_added_system(
    theme: Res<Theme>,
    mut node_query: Query<&mut Node, Added<ThemedBorderRadius>>,
) {
    for mut node in &mut node_query {
        node.border_radius = theme.border_radius;
    }
}

fn themed_border_rect_added_system(
    theme: Res<Theme>,
    mut node_query: Query<&mut Node, Added<ThemedBorderRect>>,
) {
    for mut node in &mut node_query {
        node.border = theme.border_rect;
    }
}
