use bevy::{
    picking::Pickable, prelude::*, text::LineBreak, ui::InteractionDisabled, ui_widgets::Activate,
};

use crate::plugins::common::{
    clipboard::ClipboardResource,
    scene::BundleScene,
    svg::SvgIcon,
    theme::{
        button::ActionButton,
        node::{ThemedBackgroundColor, ThemedBorderColor, ThemedBorderRadius, ThemedBorderRect},
        text::{ThemedFontWeight, ThemedTextColor},
    },
};

const COPY_ICON: &str = "icons/copy.svg";
const CHECK_ICON: &str = "icons/check.svg";
const COPIED: &str = "Copied";
const COPY_FAILED: &str = "Could not copy";

#[derive(Component, Clone)]
#[require(
    ActionButton,
    ThemedBackgroundColor,
    ThemedBorderColor,
    ThemedBorderRadius,
    ThemedBorderRect,
    CopyFeedback
)]
pub(in crate::plugins) struct CopyButton {
    value: String,
    name: String,
}

impl CopyButton {
    pub(in crate::plugins) fn new(value: String, name: impl Into<String>) -> Self {
        Self {
            value,
            name: name.into(),
        }
    }

    #[cfg(target_family = "wasm")]
    pub(in crate::plugins) fn value(&self) -> &str {
        &self.value
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::plugins) enum CopyButtonLayout {
    Compact,
    Wrap,
}

#[derive(Component, Clone, Copy)]
pub(in crate::plugins) enum CopyButtonText {
    Value,
    Name,
}

#[derive(Component, Clone, Default)]
struct CopyIcon;

#[derive(Component, Clone)]
struct CopyCaption(Entity);

#[derive(Component, Clone, Default)]
struct FailureMark;

#[derive(Component, Default)]
pub(in crate::plugins) struct CopyFeedback {
    pending: Option<async_channel::Receiver<bool>>,
    timer: Option<Timer>,
    displayed: Option<bool>,
}

impl CopyFeedback {
    pub(in crate::plugins) fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub(in crate::plugins) fn begin(&mut self, result: async_channel::Receiver<bool>) {
        if let Some(timer) = self.timer.as_mut() {
            timer.finish();
        }
        self.pending = Some(result);
    }

    pub(in crate::plugins) fn take_result(&mut self) -> Option<bool> {
        let copied = match self.pending.as_ref()?.try_recv() {
            Ok(copied) => copied,
            Err(async_channel::TryRecvError::Closed) => false,
            Err(async_channel::TryRecvError::Empty) => return None,
        };
        self.pending = None;
        Some(copied)
    }
}

#[derive(Message)]
struct CopyAnnouncement(&'static str);

pub(in crate::plugins) fn copy_button_plugin(app: &mut App) {
    app.add_message::<CopyAnnouncement>().add_systems(
        Update,
        (sync_labels, update_feedback, sync_captions, announce_copy).chain(),
    );
    #[cfg(not(target_family = "wasm"))]
    app.add_systems(Startup, spawn_announcement_region);
}

pub(in crate::plugins) fn copy_button(button: CopyButton, layout: CopyButtonLayout) -> impl Scene {
    let compact = layout == CopyButtonLayout::Compact;
    let value = button.value.clone();
    let value_marker = CopyButtonText::Value;
    let name_marker = CopyButtonText::Name;
    let name = button.name.clone();
    let value_layout = if compact {
        TextLayout::no_wrap()
    } else {
        TextLayout::new(Justify::Left, LineBreak::WordOrCharacter)
    };
    let value_slot = Node {
        min_width: px(0.0),
        max_width: if compact { rem(12.0) } else { Val::Auto },
        overflow: if compact {
            Overflow::clip_x()
        } else {
            Overflow::visible()
        },
        ..default()
    };
    let padding = if compact {
        UiRect::horizontal(px(16.0))
    } else {
        UiRect::axes(rem(0.5), rem(0.25))
    };
    let align_value_row = if compact {
        AlignItems::Center
    } else {
        AlignItems::FlexStart
    };

    bsn! {
        button
        Node {
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            padding: padding,
            min_width: px(0.0),
            max_width: percent(100.0),
            min_height: px(44.0),
        }
        on(request_copy)
        Children [
            Node {
                min_width: px(0.0),
                align_items: align_value_row,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(12.0),
            }
            ~{Pickable::IGNORE}
            Children [
                value_slot
                ~{Pickable::IGNORE}
                Children [
                    Text(value)
                    value_marker
                    TextFont { font_size: FontSize::Rem(1.0) }
                    value_layout
                    ThemedFontWeight::Regular
                    ThemedTextColor
                    ~{Pickable::IGNORE}
                ]
                --
                Node { width: px(24.0), height: px(24.0), flex_shrink: 0.0 }
                ~{Pickable::IGNORE}
                Children [
                    CopyIcon
                    @{BundleScene(|| SvgIcon::new(COPY_ICON).with_preload(CHECK_ICON))}
                    Node { width: percent(100.0), height: percent(100.0) }
                    --
                    @failure_mark()
                ]
            ]
            --
            name_marker
            Text(name)
            Node { display: Display::None }
            ~{Pickable::IGNORE}
        ]
    }
}

pub(in crate::plugins) fn copy_button_status(button: Entity) -> impl Scene {
    let layout = TextLayout::new(Justify::Left, LineBreak::WordOrCharacter);
    let caption = CopyCaption(button);
    let reserve_layout = layout;
    bsn! {
        Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, flex_basis: px(0.0), min_width: px(0.0) }
        ~{Pickable::IGNORE}
        Children [
            // Keep room for the longest message at the current width and text size.
            Text(COPY_FAILED)
            TextFont { font_size: FontSize::Rem(0.85) }
            ThemedFontWeight::Regular
            reserve_layout
            Visibility::Hidden
            ~{Pickable::IGNORE}
            --
            caption
            Text::default()
            TextFont { font_size: FontSize::Rem(0.85) }
            ThemedFontWeight::Regular
            ThemedTextColor
            layout
            Node { position_type: PositionType::Absolute, width: percent(100.0) }
            ~{Pickable::IGNORE}
        ]
    }
}

fn failure_mark() -> impl Scene {
    bsn! {
        FailureMark
        Node { position_type: PositionType::Absolute, width: percent(100.0) }
        Text("!")
        TextLayout::justify(Justify::Center)
        ThemedTextColor
        ThemedFontWeight::Bold
        Visibility::Hidden
        ~{Pickable::IGNORE}
    }
}

fn sync_labels(
    buttons: Query<(Entity, &CopyButton), Changed<CopyButton>>,
    children: Query<&Children>,
    mut labels: Query<(&CopyButtonText, &mut Text)>,
) {
    for (entity, button) in &buttons {
        for child in children.iter_descendants(entity) {
            if let Ok((label, mut text)) = labels.get_mut(child) {
                let value = match label {
                    CopyButtonText::Value => &button.value,
                    CopyButtonText::Name => &button.name,
                };
                if text.0 != *value {
                    text.0.clone_from(value);
                }
            }
        }
    }
}

fn request_copy(
    activation: On<Activate>,
    mut buttons: Query<(&CopyButton, &mut CopyFeedback), Without<InteractionDisabled>>,
    clipboard: Option<ResMut<ClipboardResource>>,
) {
    let Ok((button, mut feedback)) = buttons.get_mut(activation.entity) else {
        return;
    };
    if feedback.is_pending() {
        return;
    }
    let result = if let Some(mut clipboard) = clipboard {
        clipboard.copy_with_result(button.value.clone())
    } else {
        let (sender, result) = async_channel::bounded(1);
        let _ = sender.try_send(false);
        result
    };
    feedback.begin(result);
}

type CopyIcons<'w, 's> = Query<
    'w,
    's,
    (&'static mut SvgIcon, &'static mut Visibility),
    (With<CopyIcon>, Without<FailureMark>),
>;

fn update_feedback(
    time: Res<Time>,
    mut buttons: Query<(Entity, &mut CopyFeedback)>,
    children: Query<&Children>,
    mut icons: CopyIcons,
    mut failure_marks: Query<&mut Visibility, With<FailureMark>>,
    mut announcements: MessageWriter<CopyAnnouncement>,
) {
    for (entity, mut feedback) in &mut buttons {
        let displayed = if let Some(copied) = feedback.take_result() {
            feedback.timer = Some(Timer::from_seconds(2.0, TimerMode::Once));
            announcements.write(CopyAnnouncement(if copied { COPIED } else { COPY_FAILED }));
            Some(copied)
        } else if feedback
            .timer
            .as_mut()
            .is_some_and(|timer| timer.tick(time.delta()).is_finished())
        {
            feedback.timer = None;
            None
        } else {
            continue;
        };
        feedback.displayed = displayed;
        for child in children.iter_descendants(entity) {
            if let Ok((mut icon, mut visibility)) = icons.get_mut(child) {
                icon.source = if displayed == Some(true) {
                    CHECK_ICON
                } else {
                    COPY_ICON
                };
                *visibility = if displayed == Some(false) {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                };
            }
            if let Ok(mut mark) = failure_marks.get_mut(child) {
                *mark = if displayed == Some(false) {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}

fn sync_captions(buttons: Query<&CopyFeedback>, mut captions: Query<(&CopyCaption, &mut Text)>) {
    for (caption, mut text) in &mut captions {
        let status = match buttons
            .get(caption.0)
            .ok()
            .and_then(|feedback| feedback.displayed)
        {
            Some(true) => COPIED,
            Some(false) => COPY_FAILED,
            None => "",
        };
        if text.0 != status {
            text.0 = status.into();
        }
    }
}

#[cfg(not(target_family = "wasm"))]
#[derive(Component)]
struct CopyAnnouncementRegion;

#[cfg(not(target_family = "wasm"))]
fn spawn_announcement_region(mut commands: Commands) {
    use accesskit::{Live, Node, Role};
    let mut node = Node::new(Role::Status);
    node.set_live(Live::Polite);
    node.set_live_atomic();
    commands.spawn((CopyAnnouncementRegion, bevy::a11y::AccessibilityNode(node)));
}

#[cfg(not(target_family = "wasm"))]
fn announce_copy(
    region: Option<Single<Entity, With<CopyAnnouncementRegion>>>,
    mut announcements: MessageReader<CopyAnnouncement>,
    mut commands: Commands,
) {
    use accesskit::{Node, Role};
    let announcement = announcements.read().last();
    if let (Some(region), Some(announcement)) = (region, announcement) {
        let mut node = Node::new(Role::Label);
        node.set_label(announcement.0);
        commands
            .entity(*region)
            .despawn_children()
            .with_child(bevy::a11y::AccessibilityNode(node));
    }
}

#[cfg(target_family = "wasm")]
struct CopyAnnouncementRegion(web_sys::Element);

#[cfg(target_family = "wasm")]
impl Drop for CopyAnnouncementRegion {
    fn drop(&mut self) {
        self.0.remove();
    }
}

#[cfg(target_family = "wasm")]
fn announce_copy(
    mut region: Local<Option<CopyAnnouncementRegion>>,
    mut announcements: MessageReader<CopyAnnouncement>,
    _main_thread: bevy::ecs::system::NonSendMarker,
) {
    let announcement = announcements.read().last();
    if region.is_some() && announcement.is_none() {
        return;
    }
    let result = (|| -> Result<(), wasm_bindgen::JsValue> {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return Ok(());
        };
        if region.is_none() {
            let Some(body) = document.query_selector("body")? else {
                return Ok(());
            };
            let element = document.create_element("div")?;
            element.set_attribute("role", "status")?;
            element.set_attribute("aria-live", "polite")?;
            element.set_attribute("aria-atomic", "true")?;
            element.set_attribute(
                "style",
                "position:absolute;width:1px;height:1px;overflow:hidden;clip-path:inset(50%)",
            )?;
            body.append_child(&element)?;
            *region = Some(CopyAnnouncementRegion(element));
        }
        if let (Some(region), Some(announcement)) = (region.as_ref(), announcement) {
            let text = document.create_element("span")?;
            text.set_text_content(Some(announcement.0));
            region.0.set_text_content(None);
            region.0.append_child(&text)?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        warn!("Could not announce the clipboard result: {error:?}");
    }
}
