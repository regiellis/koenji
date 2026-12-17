//! The station, the town around it, and the train. `scripts/bake-koenji.ps1` makes the model; the
//! name of each of its materials says what belongs on it.

use bevy::{
    asset::RenderAssetUsages,
    gltf::GltfMaterialName,
    image::{ImageLoaderSettings, ImageSampler},
    math::Affine2,
    platform::collections::HashSet,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    solari::prelude::RaytracingMesh3d,
};
use demo_kit::{
    mipmaps::{repeating, tiled},
    panel::asked,
};

use crate::{
    era::{Era, Travel},
    hole::{Beats, Hole},
};

const MODELS: &[&str] = &["scans/station.glb", "scans/train.glb", "scans/trees.glb"];
/// The station in 2126: its bare structure, what is fitted to it with the wreck of a train, and what
/// has grown over it with the original's own trees.
const RUINS: &[&str] = &["scans/ruins.glb", "scans/fittings.glb", "scans/wild.glb"];
/// Luminance in cd/m² of one unit of glow in the original. Its brightest tubes are 6.7.
const GLOW: f32 = 1_500.0;
/// Metres per second, as the original's timetable.
const TRAIN_SPEED: f32 = 14.85;
/// Seconds between trains.
const HEADWAY: f32 = 58.0;
/// Metres from the front of the train to its back: twelve cars of 20 m.
pub const TRAIN_LENGTH: f32 = 240.0;

/// Where the model's materials are made to look like what they are named.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Dressing;

/// Where what light passes through is taken out of the traced scene.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct LetLightThrough;

/// The train's clock, as the original's: it stands until the walk begins, and the hole holds it.
#[derive(Resource)]
pub struct Timetable {
    /// Seconds the train has run.
    rail: f32,
    pub is_running: bool,
}

impl Timetable {
    /// How far along the track the front of the train is.
    pub fn nose(&self) -> f32 {
        (self.rail + 7.0) % HEADWAY * TRAIN_SPEED - 180.0
    }

    pub fn has_run(&self) -> bool {
        self.rail > 0.0
    }

    /// Which train is coming next: each runs the length of the track once.
    pub fn pass(&self) -> u32 {
        ((self.rail + 7.0) / HEADWAY) as u32
    }

    /// Seconds until the front of the train reaches `z` at its timetabled speed, or less than 0
    /// once it has.
    pub fn arrives_in(&self, z: f32) -> f32 {
        (z - self.nose()) / TRAIN_SPEED
    }
}

pub struct StationPlugin;

impl Plugin for StationPlugin {
    fn build(&self, app: &mut App) {
        // A station that opens with the hole has a train stopped in it.
        let is_open = asked("hole");
        app.insert_resource(Timetable {
            rail: if is_open {
                5.0
            } else if asked("opening") {
                3.4
            } else {
                0.0
            },
            is_running: is_open || asked("opening"),
        })
        .add_systems(Startup, load_station)
        .add_systems(
            Update,
            (
                dress.in_set(Dressing),
                wear_down,
                animate_station.after(Beats),
            ),
        )
        // After `TracedMeshesPlugin` has had its turn.
        .add_systems(PostUpdate, let_light_through.in_set(LetLightThrough));
    }
}

/// The scratches laid over painted steel, until `wear_down` has made them.
#[derive(Resource)]
struct Wear {
    scan: Handle<Image>,
    worn: Handle<Image>,
    /// The scan's own normals, for concrete.
    relief: Handle<Image>,
    /// What paint keeps of them: see `PAINT_RELIEF`.
    normal: Handle<Image>,
    is_made: bool,
}

/// How much of the concrete scan's slope painted steel keeps, and how many times smaller its marks
/// are laid. At full strength and size its pits read as dents a hand wide in the platform doors.
const PAINT_RELIEF: f32 = 0.3;
const PAINT_REPEATS: usize = 4;

fn load_station(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    // Both years load at the start, so that a crossing need not wait.
    for (era, models) in [(Era::Now, MODELS), (Era::Ruins, RUINS)] {
        for model in models {
            commands.spawn((
                era,
                WorldAssetRoot(assets.load(GltfAssetLabel::Scene(0).from_asset(*model))),
            ));
        }
    }
    commands.insert_resource(Wear {
        scan: load(&assets, "concrete_floor_worn_001", "arm", false),
        worn: images.add(Image::default()),
        relief: load(&assets, "concrete_floor_worn_001", "nor_gl", false),
        normal: images.add(Image::default()),
        is_made: false,
    });
}

pub fn load(assets: &AssetServer, scan: &str, map: &str, is_srgb: bool) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(tiled(is_srgb))
        .load(format!("scans/{scan}/{map}.jpg"))
}

/// What art/bake_surfaces.py makes, compressed and with its mipmaps.
fn load_baked(assets: &AssetServer, name: &str, is_srgb: bool) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(move |settings: &mut ImageLoaderSettings| {
            settings.is_srgb = is_srgb;
            settings.sampler = ImageSampler::Descriptor(repeating());
        })
        .load(format!("scans/{name}.dds"))
}

/// Scans say a surface is bare concrete or metal. Paint comes in both, so keep only how rough each
/// spot is, against the average.
fn wear_down(mut wear: ResMut<Wear>, mut images: ResMut<Assets<Image>>) {
    if wear.is_made {
        return;
    }
    let (Some(scan), Some(relief)) = (images.get(&wear.scan), images.get(&wear.relief)) else {
        return;
    };
    let normal = paint_relief(relief);
    let mut worn = scan.clone();
    worn.asset_usage = RenderAssetUsages::all();
    // The scan may have its mipmaps already; `MipmapPlugin` makes them again.
    let size = (worn.width() * worn.height() * 4) as usize;
    worn.texture_descriptor.mip_level_count = 1;
    let data = worn.data.as_mut().expect("loaded with a CPU copy");
    data.truncate(size);
    for texel in data.as_chunks_mut::<4>().0 {
        // The scan averages 0.55. Half the swing is plenty on steel.
        let rough = 0.8 + (f32::from(texel[1]) / 255.0 - 0.55) * 0.5;
        *texel = [255, (rough.clamp(0.0, 1.0) * 255.0) as u8, 255, 255];
    }
    let _ = images.insert(&wear.worn, worn);
    let _ = images.insert(&wear.normal, normal);
    wear.is_made = true;
}

/// The scan's normals made fit for paint: averaged down, laid `PAINT_REPEATS` times each way in a
/// picture half the size, and flattened to `PAINT_RELIEF` of their slope.
fn paint_relief(scan: &Image) -> Image {
    let side = scan.width() as usize;
    let data = scan.data.as_ref().expect("loaded with a CPU copy");
    let out = side / 2;
    let tile = out / PAINT_REPEATS;
    let step = side / tile;
    let mut small = Vec::with_capacity(tile * tile);
    for y in 0..tile {
        for x in 0..tile {
            let mut slope = Vec2::ZERO;
            for dy in 0..step {
                for dx in 0..step {
                    let at = ((y * step + dy) * side + x * step + dx) * 4;
                    slope += Vec2::new(f32::from(data[at]), f32::from(data[at + 1])) / 127.5 - 1.0;
                }
            }
            let slope = slope / (step * step) as f32 * PAINT_RELIEF;
            let up = (1.0 - slope.length_squared()).max(0.0).sqrt();
            let encode = |v: f32| ((v * 0.5 + 0.5) * 255.0).round() as u8;
            small.push([encode(slope.x), encode(slope.y), encode(up), 255]);
        }
    }
    let mut pixels = Vec::with_capacity(out * out * 4);
    for y in 0..out {
        for x in 0..out {
            pixels.extend(small[(y % tile) * tile + x % tile]);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: out as u32,
            height: out as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8Unorm,
        // `MipmapPlugin` adds the smaller levels from the pixels kept here.
        RenderAssetUsages::all(),
    );
    image.sampler = ImageSampler::Descriptor(repeating());
    image
}

fn dress(
    assets: Res<AssetServer>,
    wear: Res<Wear>,
    loaded: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut dressed: Local<HashSet<AssetId<StandardMaterial>>>,
) {
    for (name, handle) in &loaded {
        // The cars of the train share theirs.
        if dressed.contains(&handle.id()) {
            continue;
        }
        let Some(mut material) = materials.get_mut(&handle.0) else {
            continue;
        };
        dressed.insert(handle.id());
        material.emissive *= GLOW;
        match name.split_once(':') {
            Some((_, scan)) => {
                // The original calls this one by what it is used for.
                let scan = if scan == "ballast" {
                    "gravel_stones"
                } else {
                    scan
                };
                material.base_color_texture = Some(load(&assets, scan, "Diffuse", true));
                material.normal_map_texture = Some(load(&assets, scan, "nor_gl", false));
                material.metallic_roughness_texture = Some(load(&assets, scan, "arm", false));
                material.perceptual_roughness = 1.0;
                material.metallic = if scan == "corrugated_iron" { 1.0 } else { 0.0 };
            }
            None if name.0 == "floor" => {
                material.base_color = Color::WHITE;
                material.base_color_texture = Some(load_baked(&assets, "platform/colour", true));
                material.normal_map_texture = Some(load_baked(&assets, "platform/normal", false));
                material.metallic_roughness_texture =
                    Some(load_baked(&assets, "platform/arm", false));
                material.perceptual_roughness = 1.0;
                material.metallic = 0.0;
            }
            None if matches!(name.0.as_str(), "paint" | "clean") => {
                if name.0 == "paint" {
                    material.base_color_texture = Some(load_baked(&assets, "grime/tint", true));
                }
                material.normal_map_texture = Some(wear.normal.clone());
                material.metallic_roughness_texture = Some(wear.worn.clone());
                // `wear_down` leaves the average at 0.8.
                material.perceptual_roughness = (material.perceptual_roughness / 0.8).min(1.0);
                material.uv_transform = Affine2::from_scale(Vec2::splat(0.35));
            }
            None if matches!(
                name.0.as_str(),
                "leaf" | "cards" | "groundcover" | "foliage"
            ) =>
            {
                // The model says which way each leaf is lit, whichever side is seen.
                material.double_sided = false;
                material.cull_mode = None;
                material.perceptual_roughness = 1.0;
                material.reflectance = 0.2;
            }
            None => {}
        }
    }
}

/// Takes out of the traced scene what light passes through. Solari would trace a leaf as the square
/// it is drawn on, and a window as a wall. The shade a crown of such leaves throws is traced in their
/// place, and never drawn.
fn let_light_through(
    mut commands: Commands,
    loaded: Query<(Entity, &GltfMaterialName), Added<RaytracingMesh3d>>,
) {
    for (entity, name) in &loaded {
        match name.0.as_str() {
            "leaf" | "cards" | "groundcover" | "decal" | "glass" => {
                commands.entity(entity).remove::<RaytracingMesh3d>();
            }
            "shade" => {
                commands.entity(entity).remove::<Mesh3d>();
            }
            _ => {}
        }
    }
}

/// Traffic slows with the train when the hole opens. Wind continues in both years.
fn animate_station(
    time: Res<Time>,
    hole: Res<Hole>,
    mut travel: MessageReader<Travel>,
    mut timetable: ResMut<Timetable>,
    mut parts: Query<(&Name, &mut Transform)>,
) {
    if travel.read().any(|travel| *travel == Travel::Restart) {
        *timetable = Timetable {
            rail: 0.0,
            is_running: true,
        };
    }
    if timetable.is_running {
        timetable.rail += time.delta_secs() * hole.brakes();
    }
    for (name, mut place) in &mut parts {
        match name.as_str() {
            "Train" => place.translation = Vec3::new(-5.99, 0.0, timetable.nose()),
            "StreetCar" => {
                // Cars are modelled facing local +Z. Rotate that axis into the
                // station to recover the lane direction even on the return lane.
                let sign = (place.rotation * Vec3::Z).z;
                let speed = if place.translation.x > 0.0 { 7.8 } else { 9.3 };
                let next = place.translation.z + sign * speed * time.delta_secs() * hole.brakes();
                // rem_euclid wraps both directions into [-135, 135). A signed
                // remainder would let cars driving towards -Z escape the loop.
                place.translation.z = (next + 135.0).rem_euclid(270.0) - 135.0;
            }
            "Tree" => {
                // The street trees pivot at ground level. Their crowns travel
                // a few centimetres, keeping the moving geometry in the TLAS.
                let t = time.elapsed_secs();
                let phase = place.translation.z * 0.31 + place.translation.x;
                let tilt = 0.003 * (1.36 * t - phase).sin() + 0.0013 * (2.39 * t + phase).sin();
                place.rotation = Quat::from_rotation_z(tilt);
            }
            "LooseCable" => {
                // Local origin is the last clamp. Both strands swing together.
                let t = time.elapsed_secs();
                let phase = place.translation.z * 0.38 + place.translation.x;
                let gust = (1.71 * t + phase).sin() + 0.43 * (2.35 * t + phase).sin();
                place.rotation = Quat::from_rotation_z(0.034 * gust + 0.064 * hole.surge());
            }
            _ => {}
        }
    }
}
