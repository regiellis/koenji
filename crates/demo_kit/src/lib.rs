//! The app shell every demo starts from, so they all run on the same rendering tier.

pub mod compute;
pub mod cover;
pub mod grime;
pub mod mipmaps;
pub mod panel;
pub mod rays;
pub mod sky;
pub mod station_ui;
pub mod studio;
pub mod traced;

use bevy::{
    anti_alias::dlss::{
        Dlss, DlssPerfQualityMode, DlssProjectId, DlssRayReconstructionFeature,
        DlssRayReconstructionSupported,
    },
    asset::uuid::uuid,
    camera::CameraMainTextureUsages,
    camera_controller::pan_orbit_camera::prelude::DefaultPanOrbitCameraPlugins,
    prelude::*,
    render::{
        RenderPlugin,
        render_resource::TextureUsages,
        settings::{Backends, WgpuSettings},
    },
    solari::prelude::{SolariLighting, SolariPlugins},
    window::PresentMode,
};

/// Builds an app on the native Vulkan backend with Solari ray tracing and orbit controls loaded.
///
/// Loading Solari costs a demo nothing until its camera carries `SolariLighting`.
pub fn demo_app(title: &str) -> App {
    demo_app_with_assets(title, AssetPlugin::default())
}

/// The same app with a demo-specific asset root.
pub fn demo_app_with_assets(title: &str, assets: AssetPlugin) -> App {
    let settings = WgpuSettings {
        // Ray query and DLSS are only usable through Vulkan. WGPU_BACKEND still wins, for debugging.
        backends: Some(Backends::from_env().unwrap_or(Backends::VULKAN)),
        ..default()
    };

    let mut app = App::new();
    // DLSS reads its project id while the renderer is being created, so this precedes the plugins.
    app.insert_resource(DlssProjectId(uuid!("8daf878b-7d5c-4a23-a63c-47fdfee9feae")));
    app.add_plugins((
        DefaultPlugins
            .set(assets)
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: title.into(),
                    resolution: (1920, 1080).into(),
                    // `uncapped` on the command line lets the frame rate past the display's.
                    present_mode: if panel::asked("uncapped") {
                        PresentMode::AutoNoVsync
                    } else {
                        PresentMode::default()
                    },
                    ..default()
                }),
                ..default()
            })
            .set(RenderPlugin {
                render_creation: settings.into(),
                ..default()
            }),
        SolariPlugins,
        DefaultPanOrbitCameraPlugins,
    ));
    app.add_observer(denoise_ray_traced_camera);
    app
}

/// The components a camera needs for Solari to light what it sees.
pub fn ray_traced_camera() -> impl Bundle {
    (
        Camera3d::default(),
        SolariLighting::default(),
        CameraMainTextureUsages::default().with(TextureUsages::STORAGE_BINDING),
        Msaa::Off,
    )
}

/// Solari's raw output is grain; Ray Reconstruction turns it into an image. `Dlaa` keeps the full
/// render resolution, trading speed for detail.
fn denoise_ray_traced_camera(
    camera: On<Add<SolariLighting>>,
    supported: Option<Res<DlssRayReconstructionSupported>>,
    mut commands: Commands,
) {
    if supported.is_none() {
        error!("DLSS Ray Reconstruction is unavailable, so ray-traced lighting will be noisy");
        return;
    }
    commands
        .entity(camera.entity)
        .insert(Dlss::<DlssRayReconstructionFeature> {
            perf_quality_mode: DlssPerfQualityMode::Dlaa,
            ..default()
        });
}
