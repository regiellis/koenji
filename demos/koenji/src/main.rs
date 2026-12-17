//! A walk along Kōenji Station, Tokyo, at sunset, and through its ruins a century on: T crosses
//! between the years, and `2126` starts in the later one.
//!
//! The station and the idea come from norio's `tokyo-platform`, which bakes its light. Here every
//! ray is traced as you walk. Sources and licences: assets/SOURCE.md.

mod air;
mod cover;
mod debris;
mod era;
mod film;
mod glass;
mod grade;
mod grime;
mod hole;
mod leaves;
mod lens;
mod moss;
mod panel;
mod power;
mod shock;
mod sky;
mod sound;
mod station;
mod ui;
mod walk;
mod water;

use bevy::{
    asset::io::file::FileAssetReader,
    camera::Exposure,
    core_pipeline::tonemapping::Tonemapping,
    pbr::ScreenSpaceTransmission,
    post_process::effect_stack::{ChromaticAberration, Vignette},
    prelude::*,
    render::view::ColorGrading,
};

/// Whether the walk is in the summer of 2126 now, when the station has long been left to the plants.
pub fn is_ruined() -> bool {
    era::is_ruined()
}

fn main() -> AppExit {
    // Cargo uses the workspace root. Packaged builds load assets beside the executable.
    let mut assets = AssetPlugin::default();
    let local = "demos/koenji/assets";
    if FileAssetReader::get_base_path().join(local).is_dir() {
        assets.file_path = local.into();
    }
    demo_kit::demo_app_with_assets("koenji", assets)
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(GlobalAmbientLight::NONE)
        .add_plugins((
            era::EraPlugin,
            demo_kit::mipmaps::MipmapPlugin,
            demo_kit::traced::TracedMeshesPlugin,
            demo_kit::rays::RaysPlugin,
            demo_kit::grime::GrimePlugin,
            panel::StationPanel,
            sky::SkyPlugin,
            station::StationPlugin,
            glass::GlassPlugin,
            water::WaterPlugin,
            moss::MossPlugin,
            grime::GrimePlugin,
            leaves::LeavesPlugin,
            grade::GradePlugin,
            lens::LensPlugin,
        ))
        .add_plugins((
            air::AirPlugin,
            hole::HolePlugin,
            power::PowerPlugin,
            debris::DebrisPlugin,
            shock::ShockPlugin,
            sound::SoundPlugin,
            walk::WalkPlugin,
            cover::CoverPlugin,
            film::FilmPlugin,
            ui::UiPlugin,
        ))
        .add_systems(Startup, spawn_camera)
        .add_systems(PostUpdate, expose)
        .run()
}

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        demo_kit::ray_traced_camera(),
        ScreenSpaceTransmission::default(),
        Projection::from(PerspectiveProjection {
            // What the original shows in a 16:9 window.
            fov: 61_f32.to_radians(),
            near: 0.045,
            ..default()
        }),
        walk::Walker::default(),
        shock::Shock::default(),
        Tonemapping::AcesFitted,
        ColorGrading::default(),
        grade::Grade::default(),
        grade::mist(0),
        lens::Lens::default(),
        ChromaticAberration {
            intensity: FRINGE,
            ..default()
        },
        Vignette {
            intensity: 0.3,
            ..default()
        },
    ));
}

/// The faint colour split at the frame's edges, as a share of its width.
const FRINGE: f32 = 0.0015;

fn expose(
    mut commands: Commands,
    settings: Res<panel::Settings>,
    hole: Res<hole::Hole>,
    camera: Single<Entity, With<Camera3d>>,
) {
    if settings.is_changed() || hole.is_changed() {
        commands.entity(*camera).insert(Exposure {
            ev100: settings.ev - hole.adaptation(),
        });
    }
}
