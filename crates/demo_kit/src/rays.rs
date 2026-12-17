//! Lets see-through materials trace rays through Solari's copy of the scene. Their shaders import it
//! from `demo_kit::scene`, which is scene.wesl beside this file.
//!
//! Solari offers that copy to compute shaders only. This opens it to drawing shaders and binds it
//! for see-through materials, at the group after their own.

use std::sync::OnceLock;

use bevy::{
    core_pipeline::core_3d::Transparent3d,
    ecs::system::{SystemParamItem, lifetimeless::SRes},
    pbr::{DrawMaterial, Transmissive3d},
    prelude::*,
    render::{
        RenderApp,
        render_phase::{
            CachedRenderPipelinePhaseItem, DrawFunctions, PhaseItem, RenderCommand,
            RenderCommandResult, RenderCommandState, TrackedRenderPass,
        },
        render_resource::{BindGroupLayoutDescriptor, RenderPipelineDescriptor, ShaderStages},
    },
    shader::load_shader_library,
    solari::scene::RaytracingSceneBindings,
};

/// Mirrored by the bindings in scene.wesl.
const GROUP: usize = 4;

static LAYOUT: OnceLock<BindGroupLayoutDescriptor> = OnceLock::new();

pub struct RaysPlugin;

impl Plugin for RaysPlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "scene.wesl");
    }

    fn finish(&self, app: &mut App) {
        let render_app = app.sub_app_mut(RenderApp);
        // Solari builds its pipelines from this layout straight after inserting it, so it has to
        // change the moment it appears.
        render_app.add_observer(open_to_drawing);

        bind_before_materials::<Transmissive3d>(render_app.world_mut());
        bind_before_materials::<Transparent3d>(render_app.world_mut());
    }
}

fn bind_before_materials<P: CachedRenderPipelinePhaseItem>(world: &mut World) {
    let draw = RenderCommandState::<P, (SetTracedScene, DrawMaterial)>::new(world);
    // Materials look their draw function up by this type, so this replaces the stock one.
    world
        .resource::<DrawFunctions<P>>()
        .write()
        .add_with::<DrawMaterial, _>(draw);
}

fn open_to_drawing(
    _: On<Insert<RaytracingSceneBindings>>,
    mut bindings: ResMut<RaytracingSceneBindings>,
) {
    for entry in &mut bindings.bind_group_layout.entries {
        entry.visibility |= ShaderStages::VERTEX_FRAGMENT;
    }
    LAYOUT.get_or_init(|| bindings.bind_group_layout.clone());
}

/// Adds the traced scene to a material's pipeline. Call it from `Material::specialize`.
pub fn read_traced_scene(descriptor: &mut RenderPipelineDescriptor) {
    match LAYOUT.get() {
        Some(layout) => descriptor.layout.insert(GROUP, layout.clone()),
        None => error!("Solari is not running, so see-through materials have no scene to trace"),
    }
}

struct SetTracedScene;

impl<P: PhaseItem> RenderCommand<P> for SetTracedScene {
    type Param = SRes<RaytracingSceneBindings>;
    type ViewQuery = ();
    type ItemQuery = ();

    fn render<'w>(
        _: &P,
        _: (),
        _: Option<()>,
        bindings: SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        // There is no scene until the first meshes load.
        let Some(scene) = &bindings.into_inner().bind_group else {
            return RenderCommandResult::Skip;
        };
        pass.set_bind_group(GROUP, scene, &[]);
        RenderCommandResult::Success
    }
}
