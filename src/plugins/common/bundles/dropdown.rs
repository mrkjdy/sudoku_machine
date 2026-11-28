use bevy::{ecs::spawn::SpawnIter, prelude::*};

use crate::plugins::common::{
    svg::SvgIcon,
    theme::{
        node::{ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect},
        text::{ThemedFontWeight, ThemedTextColor},
    },
};

pub fn dropdown_plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            dropdown_button_text_system.after(dropdown_list_selection_system),
            dropdown_list_selection_system,
            dropdown_list_visibility_system.after(dropdown_list_selection_system),
            dropdown_button_icon_system.after(dropdown_list_visibility_system),
        ),
    );
}

#[derive(Default, Component, Clone)]
#[require(Node)]
pub struct DropdownContainer {
    pub selected: usize,
    pub options: Vec<String>,
}

#[derive(Component)]
#[require(
    Button,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
struct DropdownButton;

#[derive(Component)]
#[require(Text, ThemedFontWeight::Regular, ThemedTextColor)]
struct DropdownButtonText;

#[derive(Component)]
struct DropdownButtonIcon;

#[derive(Component)]
#[require(
    Node,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect
)]
struct DropdownList;

#[derive(Component)]
#[require(Button, ThemedBackgroundColor, ThemedBorderRadius)]
struct DropdownListItem(usize);

#[derive(Component)]
#[require(Text, ThemedFontWeight::Regular, ThemedTextColor)]
struct DropdownListItemText;

#[derive(Component)]
struct DropdownListItemIcon;

struct DropdownButtonBundleOptions {
    text: String,
    text_font: TextFont,
    button_node: Node,
    button_text_node: Node,
}

type DropdownButtonInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static ChildOf),
    (Changed<Interaction>, With<DropdownButton>),
>;

fn dropdown_button_bundle(options: DropdownButtonBundleOptions) -> impl Bundle {
    let DropdownButtonBundleOptions {
        text,
        text_font,
        button_node,
        button_text_node,
    } = options;

    let dropdown_button_text_bundle = (
        DropdownButtonText,
        Text::new(text),
        text_font,
        button_text_node,
    );

    let dropdown_button_icon_bundle = (
        DropdownButtonIcon,
        SvgIcon::new("icons/chevron-down.svg"),
        Node {
            width: Val::Px(18.0),
            height: Val::Px(18.0),
            flex_shrink: 0.0,
            ..default()
        },
    );

    (
        DropdownButton,
        Node {
            justify_content: JustifyContent::SpaceBetween,
            width: Val::Percent(100.0),
            align_items: AlignItems::Center,
            ..button_node
        },
        children![dropdown_button_text_bundle, dropdown_button_icon_bundle],
    )
}

struct DropdownListItemBundleOptions {
    index: usize,
    button_node: Node,
    text: String,
    text_font: TextFont,
    selected: bool,
}

fn dropdown_list_item_bundle(options: DropdownListItemBundleOptions) -> impl Bundle {
    let DropdownListItemBundleOptions {
        index,
        button_node,
        text,
        text_font,
        selected,
    } = options;

    let dropdown_list_item_text = (DropdownListItemText, Text::new(text), text_font);

    let dropdown_list_item_icon = (
        DropdownListItemIcon,
        SvgIcon::new("icons/check.svg"),
        Node {
            width: Val::Px(18.0),
            height: Val::Px(18.0),
            flex_shrink: 0.0,
            ..default()
        },
        if selected {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
    );

    (
        DropdownListItem(index),
        Node {
            justify_content: JustifyContent::SpaceBetween,
            width: Val::Percent(100.0),
            align_items: AlignItems::Center,
            ..button_node
        },
        children![dropdown_list_item_text, dropdown_list_item_icon],
    )
}

struct DropdownListBundleOptions {
    options: Vec<String>,
    selected: usize,
    list_node: Node,
    button_node: Node,
    text_font: TextFont,
}

fn dropdown_list_bundle(options: DropdownListBundleOptions) -> impl Bundle {
    let DropdownListBundleOptions {
        options,
        selected,
        list_node,
        button_node,
        text_font,
    } = options;

    let option_bundles = options.into_iter().enumerate().map(move |(index, text)| {
        dropdown_list_item_bundle(DropdownListItemBundleOptions {
            index,
            button_node: button_node.clone(),
            text,
            text_font: text_font.clone(),
            selected: index == selected,
        })
    });

    (
        DropdownList,
        Node {
            position_type: PositionType::Absolute,
            top: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            width: Val::Percent(100.0),
            ..list_node
        },
        BackgroundColor(Color::default()),
        Visibility::Hidden,
        GlobalZIndex(100),
        Children::spawn(SpawnIter(option_bundles)),
    )
}

#[derive(Default)]
pub struct DropdownBundleOptions {
    pub options: Vec<String>,
    pub selected: usize,
    pub container_node: Node,
    pub button_node: Node,
    pub text_font: TextFont,
    pub button_text_node: Node,
    pub list_node: Node,
}

#[must_use]
pub fn dropdown_bundle(options: DropdownBundleOptions) -> impl Bundle {
    let DropdownBundleOptions {
        options,
        selected,
        container_node,
        button_node,
        text_font,
        button_text_node,
        list_node,
    } = options;

    let initial_text = options.get(selected).map_or("", String::as_str).to_string();

    let dropdown_button_bundle = dropdown_button_bundle(DropdownButtonBundleOptions {
        text: initial_text,
        text_font: text_font.clone(),
        button_node: button_node.clone(),
        button_text_node,
    });

    let dropdown_list_bundle = dropdown_list_bundle(DropdownListBundleOptions {
        options: options.clone(),
        selected,
        list_node,
        button_node,
        text_font,
    });

    (
        DropdownContainer { selected, options },
        container_node,
        children![dropdown_button_bundle, dropdown_list_bundle],
    )
}

fn dropdown_button_text_system(
    container_query: Query<(&DropdownContainer, &Children), Changed<DropdownContainer>>,
    button_query: Query<&Children, With<DropdownButton>>,
    mut button_text_query: Query<&mut Text, With<DropdownButtonText>>,
) {
    for (dropdown, container_children) in container_query.iter() {
        // Get the button and its children
        let button_id = container_children[0];
        let button_children = button_query.get(button_id).unwrap();
        // Set the button text
        let button_text_id = button_children[0];
        let mut button_text = button_text_query.get_mut(button_text_id).unwrap();
        button_text
            .0
            .clone_from(&dropdown.options[dropdown.selected]);
    }
}

#[allow(clippy::type_complexity)]
fn dropdown_button_icon_system(
    list_query: Query<(&ChildOf, &Visibility), (Changed<Visibility>, With<DropdownList>)>,
    container_query: Query<&Children, With<DropdownContainer>>,
    button_query: Query<&Children, With<DropdownButton>>,
    mut button_icon_query: Query<&mut ImageNode, With<DropdownButtonIcon>>,
) {
    for (list_childof, list_visibility) in list_query.iter() {
        // Get the container and its children
        let container_id = list_childof.parent();
        let container_children = container_query.get(container_id).unwrap();
        // Get the button and its children
        let button_id = container_children[0];
        let button_children = button_query.get(button_id).unwrap();
        // Set the corresponding icon
        let button_icon_id = button_children[1];
        let mut button_icon = button_icon_query.get_mut(button_icon_id).unwrap();
        button_icon.flip_y = *list_visibility == Visibility::Visible;
    }
}

fn dropdown_list_visibility_system(
    button_query: DropdownButtonInteractionQuery,
    container_query: Query<&Children, With<DropdownContainer>>,
    mut list_query: Query<&mut Visibility, With<DropdownList>>,
    changed_containers: Query<Entity, (With<DropdownContainer>, Changed<DropdownContainer>)>,
) {
    for container_entity in changed_containers.iter() {
        if let Ok(children) = container_query.get(container_entity) {
            if let Ok(mut visibility) = list_query.get_mut(children[1]) {
                *visibility = Visibility::Hidden;
            }
        }
    }

    for (&button_interaction, button_childof) in button_query.iter() {
        if button_interaction != Interaction::Pressed {
            continue;
        }
        // Get the list
        let container_id = button_childof.parent();
        let container_children = container_query.get(container_id).unwrap();
        let list_id = container_children[1];
        let mut list_visibility = list_query.get_mut(list_id).unwrap();
        // Set the list visibility
        *list_visibility = if *list_visibility == Visibility::Hidden {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

fn dropdown_list_selection_system(
    interacted_list_item_query: Query<
        (&Interaction, &ChildOf, &DropdownListItem, &Children),
        Changed<Interaction>,
    >,
    list_query: Query<(&ChildOf, &Children), With<DropdownList>>,
    mut container_query: Query<&mut DropdownContainer>,
    previous_list_item_query: Query<&Children, With<DropdownListItem>>,
    mut list_item_icon_query: Query<&mut Visibility, With<DropdownListItemIcon>>,
) {
    for (interaction, childof, list_item, interacted_list_item_children) in
        interacted_list_item_query.iter()
    {
        if *interaction != Interaction::Pressed {
            continue;
        }
        // Find the dropdown container for this pressed option
        let list_id = childof.parent();
        let (dropdown_list_childof, list_items) = list_query.get(list_id).unwrap();
        let dropdown_list_parent_id = dropdown_list_childof.parent();
        let mut dropdown_container = container_query.get_mut(dropdown_list_parent_id).unwrap();
        // Remove the selected icon from the previous option (if one exists)
        if let Some(previous_list_item_id) = list_items.get(dropdown_container.selected) {
            let previous_list_item_children = previous_list_item_query
                .get(*previous_list_item_id)
                .unwrap();
            let previous_list_item_icon_id = previous_list_item_children[1];
            let mut previous_list_item_icon = list_item_icon_query
                .get_mut(previous_list_item_icon_id)
                .unwrap();
            *previous_list_item_icon = Visibility::Hidden;
        }
        // Change the selected option in the container
        dropdown_container.selected = list_item.0;
        // Add the selected icon to the newly selected option
        let pressed_list_item_icon_id = interacted_list_item_children[1];
        let mut pressed_list_item_icon = list_item_icon_query
            .get_mut(pressed_list_item_icon_id)
            .unwrap();
        *pressed_list_item_icon = Visibility::Inherited;
    }
}

// TODO - System to change focus back to dropdown button after clicking a list option?

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn checkmark_moves_to_the_selected_option() {
        let mut app = App::new();
        app.add_plugins(dropdown_plugin);
        let world = app.world_mut();
        let dropdown = world
            .spawn(dropdown_bundle(DropdownBundleOptions {
                options: vec!["First".into(), "Second".into()],
                ..default()
            }))
            .id();
        let list = world.get::<Children>(dropdown).unwrap()[1];
        let items = world.get::<Children>(list).unwrap();
        let first_checkmark = world.get::<Children>(items[0]).unwrap()[1];
        let second_item = items[1];
        let second_checkmark = world.get::<Children>(second_item).unwrap()[1];
        assert_eq!(
            world.get::<Visibility>(first_checkmark),
            Some(&Visibility::Inherited)
        );
        assert_eq!(
            world.get::<Visibility>(second_checkmark),
            Some(&Visibility::Hidden)
        );

        app.update();
        *app.world_mut().get_mut::<Interaction>(second_item).unwrap() = Interaction::Pressed;
        app.update();

        let world = app.world();
        assert_eq!(
            world.get::<DropdownContainer>(dropdown).unwrap().selected,
            1
        );
        assert_eq!(
            world.get::<Visibility>(first_checkmark),
            Some(&Visibility::Hidden)
        );
        assert_eq!(
            world.get::<Visibility>(second_checkmark),
            Some(&Visibility::Inherited)
        );
    }
}
