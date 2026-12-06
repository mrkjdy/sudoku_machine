use std::{
    env, fs, mem,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use bevy::{
    camera::{CameraUpdateSystems, ImageRenderTarget, RenderTarget},
    prelude::*,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    ui::IsDefaultUiCamera,
    window::PrimaryWindow,
};
use bevy_remote::{BrpError, BrpResult, RemoteMethodSystemId, RemoteMethods};
use serde::Deserialize;
use serde_json::Value;

use super::params;

const CAPTURE_TIMEOUT: Duration = Duration::from_secs(8);

pub(super) fn install(app: &mut App) {
    let Some(directory) = env::var_os("SUDOKU_MACHINE_TEST_ARTIFACT_DIR") else {
        return;
    };
    app.insert_resource(ScreenshotDirectory(directory.into()))
        .add_systems(PostUpdate, prepare_capture.before(CameraUpdateSystems));
    let world = app.world_mut();
    let method = world.register_system(request_screenshot);
    world
        .resource_mut::<RemoteMethods>()
        .insert("test.screenshot", RemoteMethodSystemId::Instant(method));
}

#[derive(Resource)]
struct ScreenshotDirectory(PathBuf);

#[derive(Component)]
struct ScreenshotRequest {
    path: PathBuf,
    deadline: Instant,
    restore_camera: Option<CameraRestore>,
}

struct CameraRestore {
    entity: Entity,
    target: RenderTarget,
    remove_ui_marker: bool,
}

#[derive(Deserialize)]
struct ScreenshotParams {
    name: ScreenshotName,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ScreenshotName {
    Checkpoint,
    Failure,
}

fn request_screenshot(
    In(value): In<Option<Value>>,
    directory: Res<ScreenshotDirectory>,
    requests: Query<(), With<ScreenshotRequest>>,
    mut commands: Commands,
) -> BrpResult {
    let ScreenshotParams { name } = params(value)?;
    if !requests.is_empty() {
        return Err(BrpError::internal("A screenshot is already in progress"));
    }
    let filename = match name {
        ScreenshotName::Checkpoint => "checkpoint.png",
        ScreenshotName::Failure => "failure.png",
    };
    commands
        .spawn(ScreenshotRequest {
            path: directory.0.join(filename),
            deadline: Instant::now() + CAPTURE_TIMEOUT,
            restore_camera: None,
        })
        .observe(finish_capture);
    Ok(Value::Null)
}

fn prepare_capture(
    mut commands: Commands,
    mut requests: Query<(Entity, &mut ScreenshotRequest, Has<Screenshot>)>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<(Entity, &mut RenderTarget, Has<IsDefaultUiCamera>), With<Camera2d>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Ok((entity, mut request, started)) = requests.single_mut() else {
        return;
    };
    let screenshot = if Instant::now() >= request.deadline {
        Err("Timed out waiting for the renderer")
    } else if started {
        return;
    } else {
        windows
            .single()
            .map_err(|_| "No primary window to capture")
            .and_then(|window| {
                if window.visible {
                    return Ok(Screenshot::primary_window());
                }
                let (camera, mut target, is_default_ui_camera) = cameras
                    .single_mut()
                    .map_err(|_| "Expected one game camera for a hidden-window screenshot")?;
                // Use the same physical dimensions and scale so UI layout stays consistent.
                let image = images.add(Image::new_target_texture(
                    window.physical_width(),
                    window.physical_height(),
                    TextureFormat::Rgba8UnormSrgb,
                    None,
                ));
                let image_target = RenderTarget::Image(ImageRenderTarget {
                    handle: image,
                    scale_factor: window.scale_factor(),
                });
                if !is_default_ui_camera {
                    commands.entity(camera).insert(IsDefaultUiCamera);
                }
                request.restore_camera = Some(CameraRestore {
                    entity: camera,
                    target: mem::replace(&mut *target, image_target.clone()),
                    remove_ui_marker: !is_default_ui_camera,
                });
                Ok(Screenshot(image_target))
            })
    };

    match screenshot {
        Ok(screenshot) => {
            commands.entity(entity).insert(screenshot);
        }
        Err(error) => {
            request.restore_camera(&mut commands);
            request.report_error(error);
            commands.entity(entity).despawn();
        }
    }
}

fn finish_capture(
    captured: On<ScreenshotCaptured>,
    mut requests: Query<&mut ScreenshotRequest>,
    mut commands: Commands,
) {
    let Ok(mut request) = requests.get_mut(captured.entity) else {
        return;
    };
    request.restore_camera(&mut commands);
    if let Err(error) = save_png(&captured.image, &request.path) {
        request.report_error(error);
    }
    commands
        .entity(captured.entity)
        .remove::<ScreenshotRequest>();
}

impl ScreenshotRequest {
    fn restore_camera(&mut self, commands: &mut Commands) {
        if let Some(restore) = self.restore_camera.take() {
            let mut camera = commands.entity(restore.entity);
            camera.try_insert(restore.target);
            if restore.remove_ui_marker {
                camera.try_remove::<IsDefaultUiCamera>();
            }
        }
    }

    fn report_error(&self, error: impl std::fmt::Display) {
        let _ = fs::remove_file(self.path.with_extension("pending.png"));
        if let Err(report) = fs::write(self.path.with_extension("png.error"), error.to_string()) {
            error!(
                "Could not save screenshot to {}: {error}. Could not report the error: {report}",
                self.path.display()
            );
        }
    }
}

fn save_png(image: &Image, path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let temporary = path.with_extension("pending.png");
    image
        .clone()
        .try_into_dynamic()?
        .to_rgb8()
        .save(&temporary)?;
    // Publish the file only after encoding, so the runner can stop the game.
    fs::rename(temporary, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::window::{WindowRef, WindowResolution};

    #[test]
    fn hidden_screenshot_uses_the_camera_image_target_and_restores_the_window() {
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .add_systems(PostUpdate, prepare_capture);
        let world = app.world_mut();
        world.spawn((
            Window {
                visible: false,
                resolution: WindowResolution::new(1024, 900).with_scale_factor_override(2.0),
                ..default()
            },
            PrimaryWindow,
        ));
        let camera = world.spawn((Camera2d, RenderTarget::default())).id();
        let request = world
            .spawn(ScreenshotRequest {
                path: PathBuf::new(),
                deadline: Instant::now() + CAPTURE_TIMEOUT,
                restore_camera: None,
            })
            .id();

        app.update();

        let world = app.world_mut();
        let RenderTarget::Image(camera_target) = world.get::<RenderTarget>(camera).unwrap() else {
            panic!("The hidden camera should render to an image");
        };
        let RenderTarget::Image(screenshot_target) = &world.get::<Screenshot>(request).unwrap().0
        else {
            panic!("The hidden screenshot should capture an image");
        };
        assert_eq!(camera_target, screenshot_target);
        assert_eq!(camera_target.scale_factor, 2.0);
        let images = world.resource::<Assets<Image>>();
        let texture = &images
            .get(&camera_target.handle)
            .unwrap()
            .texture_descriptor;
        assert_eq!((texture.size.width, texture.size.height), (1024, 900));
        assert!(world.get::<IsDefaultUiCamera>(camera).is_some());

        let mut request = world
            .entity_mut(request)
            .take::<ScreenshotRequest>()
            .unwrap();
        request.restore_camera(&mut world.commands());
        world.flush();
        assert!(matches!(
            world.get::<RenderTarget>(camera),
            Some(RenderTarget::Window(WindowRef::Primary)),
        ));
        assert!(world.get::<IsDefaultUiCamera>(camera).is_none());
    }
}
