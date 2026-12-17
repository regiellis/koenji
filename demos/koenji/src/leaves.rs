//! The plants of 2126, drawn so that no leaf seen from behind goes black, and so that a crown reads
//! as a body of leaves. Solid plants are traced by a twin with a `StandardMaterial`. The cutouts
//! for crowns and grass are traced in small groups that follow the wind in `wind.wesl`.
//!
//! The cards themselves cast no shade on one another (only a coarse stand-in of each crown is
//! traced), so a crown would be lit evenly through. `measure` counts the cards in each cubic metre
//! of the town once they have loaded, and the shader reads that count: a leaf deep in a crown is
//! darker, and a leaf is lit as the outside of its crown faces.
//!
//! Follow a gust through three places. The bake in `art/cutout.ts` groups nearby cards.
//! `wind.wesl` bends each visible vertex. `Shade::at` samples the same wind once per group
//! for shadow rays. This saves rebuilding the ray geometry, at the cost of small differences
//! between the edge of a moving leaf and its shadow.

use bevy::{
    asset::RenderAssetUsages,
    gltf::GltfMaterialName,
    image::{ImageSampler, ImageSamplerDescriptor},
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat},
    shader::ShaderRef,
    solari::prelude::RaytracingMesh3d,
};

use crate::{
    era::{Era, Live, era_of},
    station::Dressing,
};

const SHADER: &str = "koenji/leaves.wesl";

/// Metres on a side of one cell of the count.
const CELL: f32 = 1.0;
/// Cells of air kept round the leaves, so that the count falls to nothing at a crown's edge.
const MARGIN: f32 = 3.0;
/// Rounds of blur over the count. Each spreads a card over its neighbouring cells.
const BLUR: usize = 2;
/// Metres a leaf must stand above the lowest leaf near it to count as part of a crown. Grass, ferns
/// and the plants on the deck are not crowns, and darken to tufts of black if read as one.
const LIFT: f32 = 1.5;
/// Metres on a side of the columns in which the lowest leaf is found.
const COLUMN: f32 = 2.0;

type Plant = ExtendedMaterial<StandardMaterial, Leaf>;

pub struct LeavesPlugin;

impl Plugin for LeavesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Plant>::default())
            .add_systems(Startup, prepare)
            .add_systems(
                Update,
                (turn_to_the_viewer, measure).chain().after(Dressing),
            );
        if !demo_kit::panel::asked("still-shade") {
            app.add_systems(Update, find_shade)
                .add_systems(PostUpdate, sway.after(TransformSystems::Propagate));
        }
    }
}

/// The bake centres each ray-only mesh at a sample of the wind field. Moving its
/// instance lets Solari reuse the acceleration structure for all of its triangles.
#[derive(Component)]
struct Shade {
    anchor: Vec3,
    grass: bool,
}

fn find_shade(
    mut commands: Commands,
    loaded: Query<(Entity, &GltfMaterialName, &ChildOf), Added<GltfMaterialName>>,
    nodes: Query<(&Name, &Transform)>,
) {
    for (entity, material, parent) in &loaded {
        if material.0 != "shade" {
            continue;
        }
        let Ok((name, node)) = nodes.get(parent.parent()) else {
            continue;
        };
        // The glTF importer puts the node name and pivot on the parent, and the
        // material on its primitive child. The child is the instance Solari traces.
        let grass = match name.as_str() {
            "GrassShade" => true,
            "CrownShade" => false,
            _ => continue,
        };
        commands.entity(entity).insert(Shade {
            anchor: node.translation,
            grass,
        });
    }
}

impl Shade {
    fn at(&self, t: f32) -> Mat4 {
        // Sample the two waves in wind.wesl at the group's original position.
        let p = self.anchor;
        let wave = p.x * 0.47 + p.z * 0.8;
        let breeze = (1.7 * t - wave).sin() + 0.34 * (3.86 * t - 2.41 * wave + p.y).sin();
        let mut pose = Mat4::from_translation(p);
        if self.grass {
            // Shear around the root plane. A rotation would lift one edge of
            // the patch off the ground. A typical 30 cm blade bends by 31 mm.
            let lean = breeze * (0.031 / 0.30);
            pose.y_axis.x = lean;
            pose.y_axis.z = lean * 0.47;
        } else {
            let h = ((p.y - 1.4) / (6.0 - 1.4)).clamp(0.0, 1.0);
            let lean = 0.026 * h * h * (3.0 - 2.0 * h) * breeze;
            pose.w_axis += Vec4::new(lean, -lean * lean, lean * 0.47, 0.0);
        }
        pose
    }
}

// These are leaf entities in the hierarchy. Write their final affine transform
// after propagation because Transform cannot represent the grass shear.
fn sway(time: Res<Time>, live: Res<Live>, mut shadows: Query<(&Shade, &mut GlobalTransform)>) {
    if live.0 != Era::Ruins {
        return;
    }
    // Use the clock Bevy uploads as globals.time. Accumulating a separate
    // clock here would put the shadows out of phase after visiting 2026.
    let t = time.elapsed_secs_wrapped();
    for (shade, mut pose) in &mut shadows {
        *pose = GlobalTransform::from(shade.at(t));
    }
}

/// Mirrors `Crowns` in assets/koenji/leaves.wesl.
#[derive(ShaderType, Clone, Copy, Default)]
pub struct Crowns {
    /// The corner of the counted box, and its size, in metres.
    corner: Vec3,
    /// How much a leaf takes from its crown, from 0 for nothing, which is all it takes until the
    /// cards are counted.
    strength: f32,
    size: Vec3,
    cell: f32,
    groundcover: u32,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Leaf {
    #[texture(100, dimension = "3d")]
    #[sampler(101)]
    density: Handle<Image>,
    #[uniform(102)]
    crowns: Crowns,
}

impl MaterialExtension for Leaf {
    fn deferred_vertex_shader() -> ShaderRef {
        "koenji/wind.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// The count of cards, and the cards to count.
#[derive(Resource)]
struct Density {
    image: Handle<Image>,
    cards: Vec<(Handle<Mesh>, Entity)>,
    /// The plants drawn on cards, which alone are read as crowns.
    materials: Vec<AssetId<Plant>>,
    is_stale: bool,
}

fn prepare(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(Density {
        image: images.add(volume(UVec3::ONE, vec![0])),
        cards: Vec::new(),
        materials: Vec::new(),
        is_stale: false,
    });
}

fn volume(size: UVec3, data: Vec<u8>) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: size.z,
        },
        TextureDimension::D3,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    image
}

fn turn_to_the_viewer(
    mut commands: Commands,
    loaded: Query<
        (
            Entity,
            &GltfMaterialName,
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
        ),
        Added<GltfMaterialName>,
    >,
    eras: Query<&Era>,
    parents: Query<&ChildOf>,
    looks: Res<Assets<StandardMaterial>>,
    mut plants: ResMut<Assets<Plant>>,
    mut density: ResMut<Density>,
    mut made: Local<HashMap<AssetId<StandardMaterial>, Handle<Plant>>>,
) {
    for (entity, name, mesh, look) in &loaded {
        if era_of(entity, &eras, &parents) != Some(Era::Ruins) {
            continue;
        }
        let is_traced = match name.0.as_str() {
            "foliage" => true,
            "cards" | "groundcover" => false,
            _ => continue,
        };
        let Some(base) = looks.get(&look.0) else {
            continue;
        };
        let material = made
            .entry(look.0.id())
            .or_insert_with(|| {
                plants.add(Plant {
                    base: base.clone(),
                    extension: Leaf {
                        density: density.image.clone(),
                        crowns: Crowns {
                            groundcover: u32::from(name.0 == "groundcover"),
                            ..default()
                        },
                    },
                })
            })
            .clone();
        let id = material.id();
        let mut plant = commands.entity(entity);
        plant
            .remove::<(MeshMaterial3d<StandardMaterial>, RaytracingMesh3d)>()
            .insert(MeshMaterial3d(material));
        if is_traced {
            plant.with_child((RaytracingMesh3d(mesh.0.clone()), look.clone()));
        } else {
            density.cards.push((mesh.0.clone(), entity));
            density.materials.push(id);
            density.is_stale = true;
        }
    }
}

/// Counts the cards in each cell, once they have all arrived, and hands the count to every plant.
fn measure(
    mut density: ResMut<Density>,
    meshes: Res<Assets<Mesh>>,
    places: Query<&GlobalTransform>,
    mut images: ResMut<Assets<Image>>,
    mut plants: ResMut<Assets<Plant>>,
) {
    if !density.is_stale {
        return;
    }
    density.is_stale = false;
    let mut corners = Vec::new();
    for (mesh, entity) in &density.cards {
        let (Some(mesh), Ok(place)) = (meshes.get(mesh), places.get(*entity)) else {
            continue;
        };
        let Some(points) = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .and_then(|points| points.as_float3())
        else {
            continue;
        };
        corners.extend(
            points
                .iter()
                .map(|&point| place.transform_point(Vec3::from(point))),
        );
    }
    let Some(first) = corners.first() else {
        return;
    };
    let (low, high) = corners.iter().fold((*first, *first), |(low, high), &p| {
        (low.min(p), high.max(p))
    });
    let corner = low - Vec3::splat(MARGIN);
    let cells = ((high + Vec3::splat(MARGIN) - corner) / CELL)
        .ceil()
        .as_uvec3();
    let at = |c: UVec3| (c.x + cells.x * (c.y + cells.y * c.z)) as usize;
    let column = |p: Vec3| ((p.xz() - corner.xz()) / COLUMN).as_ivec2();
    let mut floors = HashMap::<IVec2, f32>::new();
    for point in &corners {
        let floor = floors.entry(column(*point)).or_insert(f32::MAX);
        *floor = floor.min(point.y);
    }
    let mut count = vec![0.0_f32; (cells.x * cells.y * cells.z) as usize];
    for point in corners.iter().filter(|p| p.y - floors[&column(**p)] > LIFT) {
        let c = ((*point - corner) / CELL).as_uvec3().min(cells - 1);
        count[at(c)] += 1.0;
    }
    for _ in 0..BLUR {
        for axis in 0..3 {
            count = blur(&count, cells, axis);
        }
    }
    // A cell as full as the average leafy cell reads 0.63.
    let leafy: Vec<f32> = count.iter().copied().filter(|&n| n > 0.5).collect();
    let average = leafy.iter().sum::<f32>() / leafy.len().max(1) as f32;
    let data = count
        .iter()
        .map(|&n| ((1.0 - (-n / average.max(1e-3)).exp()) * 255.0).round() as u8)
        .collect();
    let _ = images.insert(&density.image, volume(cells, data));
    let crowns = Crowns {
        corner,
        strength: 1.0,
        size: cells.as_vec3() * CELL,
        cell: CELL,
        groundcover: 0,
    };
    for id in &density.materials {
        if let Some(mut plant) = plants.get_mut(*id) {
            plant.extension.crowns = Crowns {
                groundcover: plant.extension.crowns.groundcover,
                ..crowns
            };
        }
    }
}

/// Averages each cell with its two neighbours along one axis.
fn blur(count: &[f32], cells: UVec3, axis: usize) -> Vec<f32> {
    let step = [1, cells.x as usize, (cells.x * cells.y) as usize][axis];
    let length = cells[axis] as usize;
    let mut out = vec![0.0; count.len()];
    for (i, cell) in out.iter_mut().enumerate() {
        let along = i / step % length;
        let before = if along > 0 { count[i - step] } else { 0.0 };
        let after = if along + 1 < length {
            count[i + step]
        } else {
            0.0
        };
        *cell = (before + count[i] * 2.0 + after) / 4.0;
    }
    out
}
