use bevy::{prelude::*, text::TextCursorStyle};

use super::Theme;

#[derive(Component, Default, Clone, Copy)]
#[require(TextFont)]
pub enum ThemedFontWeight {
    #[default]
    Regular,
    Bold,
}

impl ThemedFontWeight {
    fn apply(self, theme: &Theme, text_font: &mut TextFont) {
        let (font, weight) = match self {
            Self::Regular => (&theme.text_font_regular, FontWeight::NORMAL),
            Self::Bold => (&theme.text_font_bold, FontWeight::BOLD),
        };
        text_font.font = font.clone().into();
        text_font.weight = weight;
    }
}

#[derive(Component, Default, Clone, Copy)]
pub struct ThemedTextColor;

/// Sets and changes the text color and font using the theme
pub fn themed_text_plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            themed_font_change_system.run_if(resource_changed::<Theme>),
            themed_text_color_system,
            themed_font_weight_system,
        ),
    );
}

fn themed_font_change_system(
    theme: Res<Theme>,
    mut themed_font_weight_query: Query<(&mut TextFont, &ThemedFontWeight)>,
) {
    for (mut text_font, font_weight) in &mut themed_font_weight_query {
        font_weight.apply(&theme, &mut text_font);
    }
}

fn themed_text_color_system(
    theme: Res<Theme>,
    mut query: Query<(
        Ref<ThemedTextColor>,
        &mut TextColor,
        Option<&mut TextCursorStyle>,
    )>,
) {
    for (themed, mut text_color, cursor) in &mut query {
        if theme.is_changed() || themed.is_added() {
            text_color.0 = theme.text_color;
            if let Some(mut cursor) = cursor {
                cursor.color = theme.text_color;
                cursor.selection_color = theme.button_pressed_background.0.with_alpha(0.35);
            }
        }
    }
}

fn themed_font_weight_system(
    theme: Res<Theme>,
    mut themed_font_weight_query: Query<
        (&mut TextFont, &ThemedFontWeight),
        Added<ThemedFontWeight>,
    >,
) {
    for (mut text_font, font_weight) in &mut themed_font_weight_query {
        font_weight.apply(&theme, &mut text_font);
    }
}
