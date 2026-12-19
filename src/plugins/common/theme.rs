use bevy::{
    prelude::*,
    window::{WindowTheme, WindowThemeChanged},
};
use button::themed_button_plugin;
use node::themed_node_plugin;
use text::themed_text_plugin;

use focus::focus_plugin;

pub mod button;
pub mod focus;
pub mod node;
pub mod text;

#[derive(Resource, Clone)]
pub struct Theme {
    clear_color: Color,
    text_font_regular: Handle<Font>,
    text_font_bold: Handle<Font>,
    text_color: Color,
    disabled_text_color: Color,
    border_rect: UiRect,
    border_color: Color,
    disabled_border_color: Color,
    border_radius: BorderRadius,
    button_normal_background: BackgroundColor, // (not hovered or pressed)
    pub(in crate::plugins) button_hovered_background: BackgroundColor,
    pub(in crate::plugins) button_pressed_background: BackgroundColor,
    number_pad_inactive_background: BackgroundColor,
    puzzle_given_background: BackgroundColor,
    pub(in crate::plugins) puzzle_selection_background: Color,
    pub(in crate::plugins) puzzle_selection_outline: Color,
}

impl Theme {
    fn dark(text_font_regular: Handle<Font>, text_font_bold: Handle<Font>) -> Self {
        Self {
            clear_color: Color::srgb_u8(13, 17, 23), // #0D1117
            text_font_regular,
            text_font_bold,
            text_color: Color::srgb(1.0, 1.0, 1.0),
            disabled_text_color: Color::srgb_u8(139, 148, 158),
            border_rect: UiRect::all(Val::Px(2.0)),
            border_color: Color::srgb_u8(48, 54, 61), // #30363D
            disabled_border_color: Color::srgb_u8(40, 46, 54),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            button_normal_background: BackgroundColor(Color::srgb_u8(21, 26, 35)), // #151A23
            button_hovered_background: BackgroundColor(Color::srgb(0.25, 0.25, 0.25)),
            button_pressed_background: BackgroundColor(Color::srgb(0.35, 0.35, 0.85)),
            number_pad_inactive_background: BackgroundColor(Color::srgb_u8(16, 20, 27)),
            puzzle_given_background: BackgroundColor(Color::srgb_u8(31, 39, 52)), // #1F2734
            puzzle_selection_background: Color::srgb_u8(102, 100, 177),           // #6664B1
            puzzle_selection_outline: Color::srgb_u8(181, 206, 255),              // #B5CEFF
        }
    }

    fn light(text_font_regular: Handle<Font>, text_font_bold: Handle<Font>) -> Self {
        Self {
            clear_color: Color::srgb(1.0, 1.0, 1.0),
            text_font_regular,
            text_font_bold,
            text_color: Color::srgb(0.0, 0.0, 0.0),
            disabled_text_color: Color::srgb_u8(104, 111, 120),
            border_rect: UiRect::all(Val::Px(2.0)),
            border_color: Color::srgb(0.1, 0.1, 0.1),
            disabled_border_color: Color::srgb_u8(203, 208, 214),
            border_radius: BorderRadius::all(Val::Px(6.0)),
            button_normal_background: BackgroundColor(Color::srgb(1.0, 1.0, 1.0)),
            button_hovered_background: BackgroundColor(Color::srgb(0.75, 0.75, 0.75)),
            button_pressed_background: BackgroundColor(Color::srgb(0.44, 0.44, 0.89)),
            number_pad_inactive_background: BackgroundColor(Color::srgb_u8(244, 245, 248)),
            puzzle_given_background: BackgroundColor(Color::srgb(0.95, 0.96, 0.99)),
            puzzle_selection_background: Color::srgb_u8(185, 181, 239), // #B9B5EF
            puzzle_selection_outline: Color::srgb_u8(47, 85, 188),      // #2F55BC
        }
    }

    pub fn puzzle_given_background_color(&self) -> Color {
        self.puzzle_given_background.0
    }

    pub fn button_normal_background_color(&self) -> Color {
        self.button_normal_background.0
    }

    #[cfg(any(
        all(target_family = "wasm", feature = "browser-test-ui"),
        all(not(target_family = "wasm"), feature = "native-test-ui"),
    ))]
    pub(in crate::plugins) fn fonts_loaded(&self, fonts: &Assets<Font>) -> bool {
        fonts.contains(self.text_font_regular.id()) && fonts.contains(self.text_font_bold.id())
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::light(default(), default())
    }
}

pub fn theme_plugin(app: &mut App) {
    app.init_resource::<Theme>()
        .add_systems(Startup, theme_init_system)
        .add_systems(Update, (theme_change_system, clear_color_system))
        .add_plugins((
            themed_text_plugin,
            themed_node_plugin,
            themed_button_plugin,
            focus_plugin,
        ));
}

fn theme_init_system(mut commands: Commands, asset_server: Res<AssetServer>) {
    // Create a camera
    commands.spawn(Camera2d);

    let text_font_regular = asset_server.load("fonts/OpenSans-Regular.ttf");
    let text_font_bold = asset_server.load("fonts/OpenSans-Bold.ttf");

    // Use system theme to set initial app theme
    let app_theme: Theme = match dark_light::detect().unwrap_or(dark_light::Mode::Unspecified) {
        dark_light::Mode::Dark => Theme::dark(text_font_regular, text_font_bold),
        dark_light::Mode::Unspecified | dark_light::Mode::Light => {
            Theme::light(text_font_regular, text_font_bold)
        }
    };

    // Set the theme as a resource for use across the app
    commands.insert_resource(app_theme);
}

fn theme_change_system(
    mut ev_window_theme_changed: MessageReader<WindowThemeChanged>,
    current_theme: Res<Theme>,
    mut commands: Commands,
) {
    for ev in ev_window_theme_changed.read() {
        let text_font_regular = current_theme.text_font_regular.clone();
        let text_font_bold = current_theme.text_font_bold.clone();

        let app_theme: Theme = match ev.theme {
            WindowTheme::Dark => Theme::dark(text_font_regular, text_font_bold),
            WindowTheme::Light => Theme::light(text_font_regular, text_font_bold),
        };

        // Update the app theme
        commands.insert_resource(app_theme);
    }
}

fn clear_color_system(mut clear_color: ResMut<ClearColor>, theme: Res<Theme>) {
    clear_color.0 = theme.clear_color;
}
