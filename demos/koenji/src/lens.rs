//! The original's lens, drawn last over the finished picture in assets/koenji/lens.wesl, after the
//! shock and the crossing, which place themselves on the unbent picture.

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

pub struct LensPlugin;

impl Plugin for LensPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FullscreenMaterialPlugin::<Lens>::default());
    }
}

/// Mirrors `Lens` in assets/koenji/lens.wesl. The original's numbers (`optics.ts`), over the frame
/// from -1 to 1 on each side: it crops in to 0.935 and bows out by 0.032 of the squared distance, so
/// a corner lands at the frame's edge. Its 61° is the angle before that crop, as ours is.
#[derive(Component, ExtractComponent, ShaderType, Clone, Copy)]
#[extract_app(bevy::render::RenderApp)]
pub struct Lens {
    crop: f32,
    barrel: f32,
}

impl Default for Lens {
    fn default() -> Self {
        Self {
            crop: 0.935,
            barrel: 0.032,
        }
    }
}

impl FullscreenMaterial for Lens {
    fn fragment_shader() -> ShaderRef {
        "koenji/lens.wesl".into()
    }

    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system
            .in_set(Core3dSystems::PostProcess)
            .after(tonemapping)
            .after(crate::film::Developing)
    }
}
