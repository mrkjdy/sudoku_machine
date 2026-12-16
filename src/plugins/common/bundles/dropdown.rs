use bevy::{
    ecs::{spawn::SpawnIter, system::SystemParam},
    input::{keyboard::KeyboardInput, touch::Touches},
    input_focus::{FocusCause, InputFocus},
    picking::Pickable,
    prelude::*,
    ui_widgets::Activate,
};

use crate::plugins::keyboard_navigation::MenuTarget;

use crate::plugins::common::{
    svg::SvgIcon,
    theme::{
        button::ActionButton,
        focus::FocusOutline,
        node::{ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect},
        text::{ThemedFontWeight, ThemedTextColor},
    },
};

pub fn dropdown_plugin(app: &mut App) {
    app.init_resource::<InputFocus>()
        .add_observer(toggle_dropdown)
        .add_observer(select_dropdown_item)
        .add_systems(
            Update,
            (
                reconcile_dropdown_focus,
                dropdown_button_text_system,
                dropdown_button_icon_system,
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
    ActionButton,
    MenuTarget::PuzzleType,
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
pub(in crate::plugins) struct DropdownList;

#[derive(Component)]
#[require(
    ActionButton,
    ThemedBackgroundColor,
    ThemedBorderRadius,
    ThemedBorderColor,
    ThemedBorderRect
)]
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

fn dropdown_button_bundle(options: DropdownButtonBundleOptions) -> impl Bundle {
    let DropdownButtonBundleOptions {
        text,
        text_font,
        button_node,
        button_text_node,
    } = options;

    let dropdown_button_text_bundle = (
        DropdownButtonText,
        Pickable::IGNORE,
        Text::new(text),
        text_font,
        button_text_node,
    );

    let dropdown_button_icon_bundle = (
        DropdownButtonIcon,
        Pickable::IGNORE,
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
        #[cfg(any(
            all(target_family = "wasm", feature = "browser-test-ui"),
            all(not(target_family = "wasm"), feature = "native-test-ui"),
        ))]
        crate::plugins::test_ui::UiControl::PuzzleType,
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

    let dropdown_list_item_text = (
        DropdownListItemText,
        Pickable::IGNORE,
        Text::new(text),
        text_font,
    );

    let dropdown_list_item_icon = (
        DropdownListItemIcon,
        Pickable::IGNORE,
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
        #[cfg(any(
            all(target_family = "wasm", feature = "browser-test-ui"),
            all(not(target_family = "wasm"), feature = "native-test-ui"),
        ))]
        crate::plugins::test_ui::UiControl::PuzzleTypeOption(index),
        FocusOutline::default(),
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
        if let Some(text) = dropdown.options.get(dropdown.selected) {
            button_text.0.clone_from(text);
        } else {
            button_text.0.clear();
        }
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

fn toggle_dropdown(
    activation: On<Activate>,
    buttons: Query<&ChildOf, With<DropdownButton>>,
    containers: Query<(&DropdownContainer, &Children)>,
    mut lists: Query<(&Children, &mut Visibility), With<DropdownList>>,
    mut focus: ResMut<InputFocus>,
) {
    let Ok(parent) = buttons.get(activation.entity) else {
        return;
    };
    let Ok((container, children)) = containers.get(parent.parent()) else {
        return;
    };
    let Ok((items, mut visibility)) = lists.get_mut(children[1]) else {
        return;
    };
    if *visibility == Visibility::Visible {
        *visibility = Visibility::Hidden;
        focus.set(activation.entity, FocusCause::Navigated);
    } else if let Some(item) = items.get(container.selected).or_else(|| items.first()) {
        *visibility = Visibility::Visible;
        focus.set(*item, FocusCause::Navigated);
    }
}

fn select_dropdown_item(
    activation: On<Activate>,
    items: Query<(&ChildOf, &DropdownListItem, &Children)>,
    mut lists: Query<(&ChildOf, &Children, &mut Visibility), With<DropdownList>>,
    mut containers: Query<(&mut DropdownContainer, &Children)>,
    mut icons: Query<&mut Visibility, (With<DropdownListItemIcon>, Without<DropdownList>)>,
    mut focus: ResMut<InputFocus>,
) {
    let Ok((parent, item, item_children)) = items.get(activation.entity) else {
        return;
    };
    let Ok((list_parent, list_items, mut visibility)) = lists.get_mut(parent.parent()) else {
        return;
    };
    if *visibility != Visibility::Visible {
        return;
    }
    let Ok((mut dropdown, children)) = containers.get_mut(list_parent.parent()) else {
        return;
    };
    if let Some(previous) = list_items.get(dropdown.selected) {
        let (_, _, previous_children) = items.get(*previous).unwrap();
        *icons.get_mut(previous_children[1]).unwrap() = Visibility::Hidden;
    }
    dropdown.selected = item.0;
    *icons.get_mut(item_children[1]).unwrap() = Visibility::Inherited;
    *visibility = Visibility::Hidden;
    focus.set(children[0], FocusCause::Navigated);
}

#[derive(SystemParam)]
pub(in crate::plugins) struct DropdownNavigation<'w, 's> {
    lists: Query<
        'w,
        's,
        (&'static ChildOf, &'static Children, &'static mut Visibility),
        With<DropdownList>,
    >,
    containers: Query<'w, 's, &'static Children, With<DropdownContainer>>,
}

impl DropdownNavigation<'_, '_> {
    pub(in crate::plugins) fn handle(
        &mut self,
        event: &KeyboardInput,
        focus: &mut InputFocus,
    ) -> bool {
        let Some((parent, items, mut visibility)) = self
            .lists
            .iter_mut()
            .find(|(_, _, visibility)| **visibility == Visibility::Visible)
        else {
            return false;
        };
        let button = self.containers.get(parent.parent()).unwrap()[0];
        let current = focus.get();
        let focused_item = current.and_then(|entity| items.iter().position(|item| item == entity));
        if current != Some(button) && focused_item.is_none() {
            *visibility = Visibility::Hidden;
            return false;
        }

        match event.key_code {
            KeyCode::Tab if cfg!(not(target_family = "wasm")) && !event.repeat => {
                *visibility = Visibility::Hidden;
                focus.set(button, FocusCause::Navigated);
                return false;
            }
            KeyCode::Escape if !event.repeat => {
                *visibility = Visibility::Hidden;
                focus.set(button, FocusCause::Navigated);
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                let index = match (focused_item, event.key_code) {
                    (Some(index), KeyCode::ArrowUp) => index.saturating_sub(1),
                    (Some(index), _) => (index + 1).min(items.len() - 1),
                    (None, _) => 0,
                };
                if let Some(item) = items.get(index) {
                    focus.set(*item, FocusCause::Navigated);
                }
            }
            _ => {}
        }
        true
    }
}

fn reconcile_dropdown_focus(
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    touches: Option<Res<Touches>>,
    mut lists: Query<(&ChildOf, &Children, &mut Visibility), With<DropdownList>>,
    containers: Query<&Children, With<DropdownContainer>>,
    mut focus: ResMut<InputFocus>,
) {
    let primary_press = mouse.is_some_and(|mouse| mouse.just_pressed(MouseButton::Left))
        || touches.is_some_and(|touches| touches.any_just_pressed());
    for (parent, items, mut visibility) in &mut lists {
        let button = containers.get(parent.parent()).unwrap()[0];
        let item_focused = focus.get().is_some_and(|entity| items.contains(&entity));
        if *visibility == Visibility::Hidden && item_focused {
            focus.set(button, FocusCause::Navigated);
        } else if *visibility == Visibility::Visible
            && primary_press
            && !item_focused
            && focus.get() != Some(button)
        {
            *visibility = Visibility::Hidden;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{
        common::{
            bundles::text_input::TextInput,
            theme::{
                button::themed_button_plugin,
                focus::{focus_plugin, test_support::queue_mouse_press},
                Theme,
            },
        },
        keyboard_navigation::keyboard_navigation_plugin,
        nav::nav_plugin,
        screens::ScreenState,
    };
    use bevy::{
        asset::AssetPlugin,
        input::{
            keyboard::Key,
            touch::{TouchInput, TouchPhase},
            ButtonState, InputPlugin,
        },
        input_focus::InputFocusPlugin,
        picking::DefaultPickingPlugins,
        state::app::StatesPlugin,
        text::{EditableText, TextPlugin},
        window::{PrimaryWindow, WindowEvent},
    };

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn dropdown_pointer_press_sets_item_focus_before_keyboard_routing() {
        for escape in [false, true] {
            let mut app = App::new();
            app.add_plugins((
                MinimalPlugins,
                InputPlugin,
                InputFocusPlugin,
                DefaultPickingPlugins,
                themed_button_plugin,
                focus_plugin,
                dropdown_plugin,
                keyboard_navigation_plugin,
            ))
            .init_resource::<Theme>()
            .insert_resource(State::new(ScreenState::NewPuzzle));
            let world = app.world_mut();
            let window = world.spawn((Window::default(), PrimaryWindow)).id();
            let dropdown = world
                .spawn(dropdown_bundle(DropdownBundleOptions {
                    options: vec!["Classic".into()],
                    ..default()
                }))
                .id();
            let children = world.get::<Children>(dropdown).unwrap();
            let (button, list) = (children[0], children[1]);
            let item = world.get::<Children>(list).unwrap()[0];
            app.update();

            let world = app.world_mut();
            queue_mouse_press(world, window, Some(button), MouseButton::Left);
            if escape {
                world.write_message(KeyboardInput {
                    key_code: KeyCode::Escape,
                    logical_key: Key::Escape,
                    state: ButtonState::Pressed,
                    text: None,
                    repeat: false,
                    window,
                });
            }
            app.update();

            let world = app.world();
            let (expected_focus, expected_visibility) = if escape {
                (button, Visibility::Hidden)
            } else {
                (item, Visibility::Visible)
            };
            assert_eq!(world.resource::<InputFocus>().get(), Some(expected_focus));
            assert_eq!(world.get::<Visibility>(list), Some(&expected_visibility));
        }
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn pressing_seed_and_typing_in_one_update_dismisses_dropdown() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TextPlugin,
            InputPlugin,
            InputFocusPlugin,
            DefaultPickingPlugins,
            focus_plugin,
            dropdown_plugin,
            keyboard_navigation_plugin,
        ))
        .insert_resource(State::new(ScreenState::NewPuzzle));
        let world = app.world_mut();
        let window = world.spawn((Window::default(), PrimaryWindow)).id();
        let dropdown = world
            .spawn(dropdown_bundle(DropdownBundleOptions {
                options: vec!["Classic".into()],
                ..default()
            }))
            .id();
        let children = world.get::<Children>(dropdown).unwrap();
        let (button, list) = (children[0], children[1]);
        let seed = world.spawn(TextInput).id();
        world.trigger(Activate { entity: button });
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(list),
            Some(&Visibility::Visible)
        );

        let world = app.world_mut();
        queue_mouse_press(world, window, Some(seed), MouseButton::Left);
        world.write_message(KeyboardInput {
            key_code: KeyCode::KeyA,
            logical_key: Key::Character("a".into()),
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window,
        });
        app.update();

        let world = app.world();
        assert_eq!(world.resource::<InputFocus>().get(), Some(seed));
        assert_eq!(world.get::<EditableText>(seed).unwrap().value(), "a");
        assert_eq!(world.get::<Visibility>(list), Some(&Visibility::Hidden));
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn touching_background_dismisses_dropdown_and_clears_focus() {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            InputPlugin,
            InputFocusPlugin,
            DefaultPickingPlugins,
            focus_plugin,
            dropdown_plugin,
            keyboard_navigation_plugin,
        ))
        .insert_resource(State::new(ScreenState::NewPuzzle));
        let world = app.world_mut();
        let window = world.spawn((Window::default(), PrimaryWindow)).id();
        let dropdown = world
            .spawn(dropdown_bundle(DropdownBundleOptions {
                options: vec!["Classic".into()],
                ..default()
            }))
            .id();
        let children = world.get::<Children>(dropdown).unwrap();
        let (button, list) = (children[0], children[1]);
        let item = world.get::<Children>(list).unwrap()[0];
        world.trigger(Activate { entity: button });
        app.update();

        let world = app.world_mut();
        assert_eq!(world.get::<Visibility>(list), Some(&Visibility::Visible));
        assert_eq!(world.resource::<InputFocus>().get(), Some(item));

        let touch = TouchInput {
            phase: TouchPhase::Started,
            position: Vec2::ZERO,
            window,
            force: None,
            id: 1,
        };
        // Mirror Winit's two touch messages with no UI hit at the tap location.
        world.write_message(touch);
        world.write_message(WindowEvent::TouchInput(touch));
        app.update();

        let world = app.world();
        assert_eq!(world.resource::<InputFocus>().get(), None);
        assert_eq!(world.get::<Visibility>(list), Some(&Visibility::Hidden));
    }

    #[cfg_attr(not(target_family = "wasm"), test)]
    #[cfg_attr(target_family = "wasm", wasm_bindgen_test::wasm_bindgen_test)]
    fn checkmark_moves_to_the_selected_option() {
        let mut app = App::new();
        app.add_plugins((
            InputPlugin,
            InputFocusPlugin,
            StatesPlugin,
            dropdown_plugin,
            nav_plugin,
        ))
        .insert_state(ScreenState::NewPuzzle);
        let world = app.world_mut();
        let window = world.spawn((Window::default(), PrimaryWindow)).id();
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

        let button = world.get::<Children>(dropdown).unwrap()[0];
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(button, FocusCause::Navigated);
        app.update();

        for (key_code, logical_key) in [
            (KeyCode::Enter, Key::Enter),
            (KeyCode::Escape, Key::Escape),
            (KeyCode::Enter, Key::Enter),
            (KeyCode::ArrowDown, Key::ArrowDown),
            (KeyCode::Space, Key::Space),
        ] {
            app.world_mut().write_message(KeyboardInput {
                key_code,
                logical_key,
                state: ButtonState::Pressed,
                text: None,
                repeat: false,
                window,
            });
            app.update();
            if key_code == KeyCode::Escape {
                assert_eq!(
                    app.world().get::<Visibility>(list),
                    Some(&Visibility::Hidden)
                );
                assert_eq!(app.world().resource::<InputFocus>().get(), Some(button));
            }
        }

        let world = app.world();
        assert_eq!(world.get::<Visibility>(list), Some(&Visibility::Hidden));
        assert_eq!(world.resource::<InputFocus>().get(), Some(button));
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
