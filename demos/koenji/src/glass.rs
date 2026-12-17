//! The panes of the platform gates, the drink machines and the train. Light passes through them, and
//! assets/koenji/glass.wesl traces what they mirror.

use bevy::{
    gltf::GltfMaterialName,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
    solari::prelude::RaytracingMesh3d,
};

use crate::{
    hole::Daylight,
    sky::{self, Sky},
};

const SHADER: &str = "koenji/glass.wesl";

pub struct GlassPlugin;

impl Plugin for GlassPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<GlassMaterial>::default())
            .add_systems(
                Update,
                (
                    glaze.run_if(resource_exists::<Sky>),
                    relight.run_if(resource_changed::<Daylight>),
                )
                    .chain(),
            );
    }
}

/// Mirrors `Glass` in assets/koenji/glass.wesl.
#[derive(ShaderType, Clone, Copy)]
struct Glass {
    /// The colour of the glass, or of the dirt on it, and how much of it there is.
    tint: LinearRgba,
    to_sun: Vec3,
    /// Luminance in cd/m² of one unit of light here.
    luminance: f32,
    sunlight: Vec3,
    /// What one face mirrors seen square on.
    mirror: f32,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
#[bind_group_data(Faces)]
struct GlassMaterial {
    #[uniform(0)]
    glass: Glass,
    #[texture(1, dimension = "cube")]
    #[sampler(2)]
    sky: Handle<Image>,
    /// Dirt and lettering.
    #[texture(3)]
    #[sampler(4)]
    marks: Option<Handle<Image>>,
    /// Whether the pane is a single sheet, to be drawn from behind too. The train's are.
    is_sheet: bool,
}

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Faces {
    is_sheet: bool,
}

impl From<&GlassMaterial> for Faces {
    fn from(material: &GlassMaterial) -> Self {
        Self {
            is_sheet: material.is_sheet,
        }
    }
}

impl Material for GlassMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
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
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.is_sheet {
            descriptor.primitive.cull_mode = None;
        }
        demo_kit::rays::read_traced_scene(descriptor);
        Ok(())
    }
}

fn glaze(
    mut commands: Commands,
    sky: Res<Sky>,
    daylight: Res<Daylight>,
    panes: Query<(Entity, &GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>,
    looks: Res<Assets<StandardMaterial>>,
    mut glasses: ResMut<Assets<GlassMaterial>>,
) {
    for (entity, name, look) in &panes {
        if name.0 != "glass" {
            continue;
        }
        let Some(look) = looks.get(&look.0) else {
            continue;
        };
        let glass = glasses.add(GlassMaterial {
            glass: Glass {
                tint: look.base_color.to_linear(),
                to_sun: daylight.toward,
                luminance: sky::luminance(),
                sunlight: daylight.strength,
                // Bare glass, or the train's, which has a coat.
                mirror: if look.double_sided { 0.09 } else { 0.04 },
            },
            sky: sky.live.clone(),
            marks: look.base_color_texture.clone(),
            is_sheet: look.double_sided,
        });
        commands
            .entity(entity)
            .remove::<(MeshMaterial3d<StandardMaterial>, RaytracingMesh3d)>()
            .insert(MeshMaterial3d(glass));
    }
}

fn relight(daylight: Res<Daylight>, mut glasses: ResMut<Assets<GlassMaterial>>) {
    for (_, material) in glasses.iter_mut() {
        material.glass.to_sun = daylight.toward;
        material.glass.sunlight = daylight.strength;
        material.glass.luminance = sky::luminance();
    }
}
