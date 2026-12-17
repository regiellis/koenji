//! The wave of bent light that runs out across the picture as the hole tears open and as it
//! collapses, drawn over the finished picture in assets/shock.wesl.

use bevy::{
    core_pipeline::{
        Core3dSystems,
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
        tonemapping::tonemapping,
    },
    ecs::{schedule::ScheduleConfigs, system::BoxedSystem},
    prelude::*,
    render::{extract_component::ExtractComponent, render_resource::ShaderType},
    shader::ShaderRef,
};

use crate::hole::Hole;

pub struct ShockPlugin;

impl Plugin for ShockPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FullscreenMaterialPlugin::<Shock>::default())
            .add_systems(PostUpdate, aim.after(TransformSystems::Propagate));
    }
}

/// Mirrors `Shock` in assets/shock.wesl.
#[derive(Component, ExtractComponent, ShaderType, Clone, Copy)]
#[extract_app(bevy::render::RenderApp)]
pub struct Shock {
    source: Vec2,
    aspect: f32,
    since: f32,
    tide: f32,
    strength: f32,
}

impl Default for Shock {
    fn default() -> Self {
        Self {
            source: Vec2::splat(0.5),
            aspect: 16.0 / 9.0,
            since: -1.0,
            tide: 0.0,
            strength: 0.0,
        }
    }
}

impl FullscreenMaterial for Shock {
    fn fragment_shader() -> ShaderRef {
        "shock.wesl".into()
    }

    // After the denoiser, which only tonemapping is sure to follow.
    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system.in_set(Core3dSystems::PostProcess).after(tonemapping)
    }
}

/// Finds the hole in the picture once the camera has moved.
fn aim(hole: Res<Hole>, camera: Single<(&Camera, &GlobalTransform, &mut Shock)>) {
    let (camera, place, mut shock) = camera.into_inner();
    // Behind the eye, the wave comes from the middle of the picture.
    let source = camera
        .world_to_ndc(place, place.translation() + hole.toward * 1_000.0)
        .filter(|ndc| ndc.z > 0.0)
        .map_or(Vec2::splat(0.5), |ndc| {
            Vec2::new(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5)
                .clamp(Vec2::splat(-0.3), Vec2::splat(1.3))
        });
    let aspect = camera
        .logical_viewport_size()
        .map_or(16.0 / 9.0, |size| size.x / size.y.max(1.0));
    let (since, strength) = hole.wave();
    *shock = Shock {
        source,
        aspect,
        since,
        strength,
        tide: hole.size.min(1.2),
    };
}
