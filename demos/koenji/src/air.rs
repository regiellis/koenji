//! Evening haze, with shafts of sun between the beams, and in 2126 the summer air under the trees,
//! lit in shafts where the sun comes through the ruined roof and the crowns. Marched in
//! assets/koenji/air.wesl.
//!
//! Two scales make the same air visible. This pass integrates light through a continuous
//! volume up to the nearest surface. `debris.rs` draws the specks that are large enough to
//! resolve individually. Both query the same scene for a clear path to the sun.

use bevy::{
    camera::visibility::NoFrustumCulling,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

use crate::{
    era::Live,
    hole::{Daylight, Hole},
    panel::Settings,
    sky::{self, Sky},
};

const SHADER: &str = "koenji/air.wesl";

pub struct AirPlugin;

impl Plugin for AirPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<AirMaterial>::default())
            .add_systems(
                Update,
                (
                    spawn_air.run_if(resource_added::<Sky>),
                    thicken.run_if(
                        resource_changed::<Settings>
                            .or_else(resource_changed::<Hole>)
                            .or_else(resource_changed::<Daylight>)
                            .or_else(resource_changed::<Live>),
                    ),
                ),
            );
    }
}

/// Mirrors `Air` in assets/koenji/air.wesl.
#[derive(ShaderType, Clone, Copy)]
struct Air {
    to_sun: Vec3,
    haze: f32,
    sunlight: Vec3,
    /// Luminance in cd/m² of one unit of light here.
    luminance: f32,
    /// Light removed per metre by the dust and pollen about the platform, in 2126 only.
    dust: f32,
}

/// The summer air in 2126, per metre: thick enough that the sun draws shafts in it.
const DUST: f32 = 0.02;

fn haze(live: &Live, settings: &Settings, hole: &Hole) -> f32 {
    let density = if live.0 == crate::era::Era::Now {
        0.78
    } else {
        1.0
    };
    density * settings.haze * hole.haze()
}

fn dust(live: &Live) -> f32 {
    DUST * live.0.age()
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct AirMaterial {
    #[uniform(0)]
    air: Air,
    #[texture(1, dimension = "cube")]
    #[sampler(2)]
    sky: Handle<Image>,
}

impl Material for AirMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    // The shader stores scattered light in RGB and 1 - transmittance in alpha.
    // Premultiplied blending gives scattered light + scene colour × transmittance.
    // Multiplying RGB by alpha again would make a thin shaft almost disappear.
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    // Every mesh here is drawn as if it stood at the origin. The glass has to come first.
    fn depth_bias(&self) -> f32 {
        1e5
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        demo_kit::rays::read_traced_scene(descriptor);
        Ok(())
    }
}

fn spawn_air(
    mut commands: Commands,
    sky: Res<Sky>,
    settings: Res<Settings>,
    daylight: Res<Daylight>,
    hole: Res<Hole>,
    live: Res<Live>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<AirMaterial>>,
) {
    commands.spawn((
        Name::new("Air"),
        // The shader stretches this rectangle over the whole screen.
        Mesh3d(meshes.add(Rectangle::new(2.0, 2.0))),
        NoFrustumCulling,
        MeshMaterial3d(materials.add(AirMaterial {
            air: Air {
                to_sun: daylight.toward,
                haze: haze(&live, &settings, &hole),
                sunlight: daylight.strength,
                luminance: sky::luminance(),
                dust: dust(&live) * hole.haze(),
            },
            sky: sky.live.clone(),
        })),
    ));
}

fn thicken(
    settings: Res<Settings>,
    daylight: Res<Daylight>,
    hole: Res<Hole>,
    live: Res<Live>,
    mut materials: ResMut<Assets<AirMaterial>>,
) {
    for (_, material) in materials.iter_mut() {
        material.air.haze = haze(&live, &settings, &hole);
        material.air.to_sun = daylight.toward;
        material.air.sunlight = daylight.strength;
        material.air.luminance = sky::luminance();
        material.air.dust = dust(&live) * hole.haze();
    }
}
