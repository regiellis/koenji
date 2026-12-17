//! Each year's grade: how much colour is left after the tone curve, which `ColorGrading` does, and a
//! film's grade over the finished picture, which assets/koenji/grade.wesl does: blacks lifted toward
//! a cool tint, highlights warmed, a soft S of contrast, and colour kept out of the deepest shadows
//! and the brightest lights. Bevy's `ColorGrading` sections take no colour, so the tints are ours.

use bevy::{
    core_pipeline::{
        Core3dSystems,
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
        tonemapping::tonemapping,
    },
    ecs::{schedule::ScheduleConfigs, system::BoxedSystem},
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        extract_component::ExtractComponent,
        render_resource::ShaderType,
        view::{ColorGrading, ColorGradingGlobal},
    },
    shader::ShaderRef,
};

use crate::{era, hole};

pub struct GradePlugin;

impl Plugin for GradePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FullscreenMaterialPlugin::<Grade>::default())
            .add_systems(PostUpdate, grade);
    }
}

/// Mirrors `Grade` in assets/koenji/grade.wesl.
#[derive(Component, ExtractComponent, ShaderType, Clone, Copy, Default)]
#[extract_app(bevy::render::RenderApp)]
pub struct Grade {
    /// Added to the blacks, fading out toward white, in the picture's gamma.
    lift: Vec3,
    /// How far the S of contrast is taken, from 0 for none.
    contrast: Vec3,
    /// Multiplies the whole picture, which tells most in the highlights.
    gain: Vec3,
    /// How much of the grade is laid over the picture.
    amount: f32,
    /// Colour kept in the deepest shadows and in the brightest lights.
    shadow_colour: f32,
    highlight_colour: f32,
    /// Colour multiplied in what is blue, the sky above all, and nowhere else.
    blue: f32,
    /// Colour of the open shade under the canopy.
    shade: Vec3,
}

/// A year's look.
struct Look {
    lift: Vec3,
    contrast: Vec3,
    gain: Vec3,
    shadow_colour: f32,
    highlight_colour: f32,
    /// More colour in the blues: a pale photographed sky goes white under the tone curve.
    blue: f32,
    /// Colour of the open shade under the canopy.
    shade: Vec3,
    /// Saturation after the tone curve.
    saturation: f32,
    /// The glow over the brights, like a diffusion filter on the lens.
    mist: f32,
}

/// 2026 keeps the original's muted evening (saturation 0.868), with teal in the shadows and amber in
/// the lights. 2126 grades as the original does, cool shadows and warm highlights, and keeps its
/// colour (saturation near the original's 1.086, none held back in the lights) so the sky stays
/// blue: the owner found only its greens unreal, and `leaves.wesl` tones those down alone. 2126 has
/// less glow, as in the original.
const LOOKS: [Look; 2] = [
    Look {
        lift: Vec3::new(-0.006, 0.010, 0.026),
        contrast: Vec3::splat(0.22),
        gain: Vec3::new(1.03, 1.0, 0.955),
        shadow_colour: 0.8,
        highlight_colour: 0.88,
        blue: 1.0,
        shade: Vec3::new(-0.023, 0.005, 0.037),
        saturation: 0.868,
        mist: 0.22,
    },
    Look {
        lift: Vec3::new(-0.002, 0.004, 0.012),
        contrast: Vec3::splat(0.18),
        gain: Vec3::new(1.025, 1.005, 0.965),
        shadow_colour: 0.95,
        highlight_colour: 1.0,
        blue: 2.6,
        shade: Vec3::ZERO,
        saturation: 1.05,
        mist: 0.15,
    },
];

/// The glow of the year a walk starts in, for the camera as it is spawned.
pub fn mist(age: usize) -> Bloom {
    Bloom {
        intensity: LOOKS[age].mist,
        ..Bloom::NATURAL
    }
}

impl FullscreenMaterial for Grade {
    fn fragment_shader() -> ShaderRef {
        "koenji/grade.wesl".into()
    }

    // After the denoiser, which only tonemapping is sure to follow, and before the still a crossing
    // keeps, so that the still keeps the grade of the year it shows.
    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system
            .in_set(Core3dSystems::PostProcess)
            .after(tonemapping)
            .before(
                bevy::core_pipeline::fullscreen_material::fullscreen_material_system::<
                    crate::shock::Shock,
                >,
            )
    }
}

/// How far the dark turns the picture blue and grey, as the eye sees by night, and as the original
/// cools its station once the sun has gone: as a shift of the white point, and a share of colour lost.
const NIGHT_BLUE: f32 = 0.05;
const NIGHT_GREY: f32 = 0.4;

/// Grades the picture for the live year and the dark. The film's grade gives way in the dark, so that
/// its lifted blacks do not light the blackout.
fn grade(
    live: Res<era::Live>,
    hole: Res<hole::Hole>,
    camera: Single<(&mut ColorGrading, &mut Bloom, &mut Grade)>,
) {
    if live.is_changed() || hole.is_changed() {
        let (mut grading, mut bloom, mut film) = camera.into_inner();
        let look = &LOOKS[live.0.age() as usize];
        bloom.intensity = look.mist;
        let dark = hole.darkness();
        grading.global = ColorGradingGlobal {
            temperature: -NIGHT_BLUE * dark,
            post_saturation: look.saturation * (1.0 - NIGHT_GREY * dark),
            ..default()
        };
        *film = Grade {
            lift: look.lift,
            contrast: look.contrast,
            gain: look.gain,
            amount: 1.0 - dark.clamp(0.0, 1.0),
            shadow_colour: look.shadow_colour,
            highlight_colour: look.highlight_colour,
            blue: look.blue,
            shade: look.shade,
        };
    }
}
