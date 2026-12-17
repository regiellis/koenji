//! Puts every `StandardMaterial` mesh into Solari's traced scene.

use bevy::{
    asset::RenderAssetUsages,
    mesh::Indices,
    prelude::*,
    render::render_resource::Blas,
    solari::{prelude::RaytracingMesh3d, scene::prepare_raytracing_scene_resources},
};

pub struct TracedMeshesPlugin;

impl Plugin for TracedMeshesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (prepare_meshes, trace_meshes));
    }
}

/// Solari takes meshes with exactly position, normal, UV and tangent, and 32-bit indices. It leaves
/// any other out of the traced scene without an error.
///
/// A mesh that replaces another arrives as `Modified`, and needs the same care.
fn prepare_meshes(mut events: MessageReader<AssetEvent<Mesh>>, mut meshes: ResMut<Assets<Mesh>>) {
    for event in events.read() {
        let (AssetEvent::Added { id } | AssetEvent::Modified { id }) = event else {
            continue;
        };
        let Some(mesh) = meshes.get(*id) else {
            continue;
        };
        // Meshes uploaded without a CPU copy are not scans, and cannot be read here.
        if !mesh.asset_usage.contains(RenderAssetUsages::MAIN_WORLD) {
            continue;
        }
        let coloured = mesh.contains_attribute(Mesh::ATTRIBUTE_COLOR);
        let short = matches!(mesh.indices(), Some(Indices::U16(_)));
        if !coloured && !short {
            continue;
        }
        let Some(mut mesh) = meshes.get_mut(*id) else {
            continue;
        };
        if coloured {
            mesh.remove_attribute(Mesh::ATTRIBUTE_COLOR);
        }
        if short && let Some(indices) = mesh.indices_mut() {
            *indices = Indices::U32(indices.iter().map(|index| index as u32).collect());
        }
    }
}

fn trace_meshes(
    mut commands: Commands,
    added: Query<(Entity, &Mesh3d), (Added<Mesh3d>, With<MeshMaterial3d<StandardMaterial>>)>,
) {
    for (entity, mesh) in &added {
        let mesh = mesh.0.clone();
        // Another system may have swapped the material for its own since this ran, as glass does,
        // or despawned the mesh. `RaytracingMesh3d` requires a `StandardMaterial`, and would
        // bring back Bevy's pink placeholder in its place.
        commands
            .entity(entity)
            .queue_silenced(move |mut entity: EntityWorldMut| {
                if entity.contains::<MeshMaterial3d<StandardMaterial>>() {
                    entity.insert(RaytracingMesh3d(mesh));
                }
            });
    }
}

/// Draws a mesh with a material Solari cannot trace, such as an `ExtendedMaterial`, and leaves a
/// twin that is traced and never drawn, with the `StandardMaterial` the mesh had.
pub fn draw_with<M: Material>(
    commands: &mut Commands,
    entity: Entity,
    mesh: &Mesh3d,
    look: &MeshMaterial3d<StandardMaterial>,
    material: Handle<M>,
) {
    commands
        .entity(entity)
        .remove::<(MeshMaterial3d<StandardMaterial>, RaytracingMesh3d)>()
        .insert(MeshMaterial3d(material))
        .with_child((RaytracingMesh3d(mesh.0.clone()), look.clone()));
}

/// The ray structure Solari built for a mesh, from the render world.
///
/// Solari builds each one once. A mesh that a compute shader moves has to have its own rebuilt every
/// frame, before `RenderGraphSystems::Begin`, and a structure rebuilt every frame is never compacted.
pub fn blas(world: &World, mesh: AssetId<Mesh>) -> Option<Blas> {
    nameless(world, prepare_raytracing_scene_resources)?
        .get(&mesh)
        .cloned()
}

/// Solari keeps its structures in a resource whose type it does not export. A public system takes
/// that resource as its seventh parameter, so the compiler can still work out the type from there.
#[expect(
    clippy::type_complexity,
    reason = "it spells out a system's parameters"
)]
fn nameless<T: Resource, A, B, C, D, E, F, G, H, I, J, K, L, M, N>(
    world: &World,
    _: fn(A, B, C, D, E, F, Res<T>, G, H, I, J, K, L, M, N),
) -> Option<&T> {
    world.get_resource()
}

#[cfg(test)]
mod tests {
    use bevy::mesh::PrimitiveTopology;

    use super::*;

    #[test]
    fn a_replaced_mesh_is_still_traced() {
        let scan = || {
            Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0; 3]; 3])
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0; 4]; 3])
                .with_inserted_indices(Indices::U16(vec![0, 1, 2]))
        };
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .add_systems(Update, prepare_meshes);
        let handle = app.world_mut().resource_mut::<Assets<Mesh>>().add(scan());
        for _ in 0..2 {
            app.update();
            app.update();
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            let mesh = meshes.get(&handle).unwrap();
            assert!(matches!(mesh.indices(), Some(Indices::U32(_))));
            assert!(!mesh.contains_attribute(Mesh::ATTRIBUTE_COLOR));
            meshes.insert(&handle, scan()).unwrap();
        }
    }
}
