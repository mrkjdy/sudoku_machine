pub mod bundles;
pub mod clipboard;
pub mod svg;
pub mod theme;

#[expect(
    deprecated,
    reason = "Keep legacy UI interaction for the Bevy 0.20 upgrade"
)]
pub(super) type Interaction = bevy::ui::Interaction;
