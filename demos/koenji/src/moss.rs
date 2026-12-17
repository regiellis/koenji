//! A century of weather on everything in 2126 that does not grow: moss carpeting the paving, with
//! leaf litter and cracks, and moss creeping over whatever stands low or faces the sky. It follows
//! the original's `patina.ts`, and assets/koenji/moss.wesl grows it, over the grime of `grime.rs`.
//!
//! Solari traces only `StandardMaterial`, so each aged surface is drawn by an entity with the moss
//! and traced by a twin that has the surface as it was and is never drawn.

use bevy::{
    asset::RenderAssetUsages,
    gltf::GltfMaterialName,
    image::ImageSampler,
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat},
    shader::ShaderRef,
};
use demo_kit::{
    grime::{Grain, Soil},
    mipmaps::repeating,
    traced::draw_with,
};

use crate::{
    era::{Era, era_of},
    grime::Surveys,
    station::{self, Dressing},
    water::WaterMaps,
};

const SHADER: &str = "koenji/moss.wesl";
const DECAY_TEXELS: usize = 1024;

type Aged = ExtendedMaterial<StandardMaterial, Moss>;

pub struct MossPlugin;

impl Plugin for MossPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Aged>::default())
            .add_systems(Startup, gather)
            .add_systems(
                Update,
                overgrow
                    .after(Dressing)
                    .run_if(resource_exists::<WaterMaps>),
            );
    }
}

/// Mirrors `Growth` in assets/koenji/moss.wesl.
#[derive(ShaderType, Clone, Copy)]
struct Growth {
    /// 1 for the paving of the platform, which the moss carpets; 0 for everything else.
    paving: f32,
    wreck: f32,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Moss {
    #[uniform(100)]
    growth: Growth,
    /// Weather in red, cracks in green, fine weather in blue, each repeating.
    #[texture(101)]
    #[sampler(102)]
    decay: Handle<Image>,
    #[texture(103)]
    #[sampler(104)]
    moss: Handle<Image>,
    /// Leaves that fell and rotted.
    #[texture(105)]
    #[sampler(106)]
    litter: Handle<Image>,
    /// How far each point of the platform is inside a puddle, from `water.rs`.
    #[texture(107)]
    #[sampler(108)]
    bank: Handle<Image>,
    /// Asphalt, whose dark grain the moss takes hold in, as the original's does.
    #[texture(109)]
    #[sampler(110)]
    grit: Handle<Image>,
    /// The grime under the moss, with the bindings of `demo_kit::grime::Grime`.
    #[texture(120)]
    #[sampler(121)]
    lid: Handle<Image>,
    #[uniform(122)]
    soil: Soil,
    #[texture(123)]
    #[sampler(124)]
    grain: Handle<Image>,
}

impl MaterialExtension for Moss {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

#[derive(Resource)]
struct Weather {
    decay: Handle<Image>,
    moss: Handle<Image>,
    litter: Handle<Image>,
    grit: Handle<Image>,
}

/// The weathering map, which the front of a crossing in `film.rs` frays by as well.
#[derive(Resource)]
pub struct Erosion(pub Handle<Image>);

fn gather(mut commands: Commands, assets: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    let decay = images.add(decay());
    commands.insert_resource(Erosion(decay.clone()));
    commands.insert_resource(Weather {
        decay,
        moss: station::load(&assets, "concrete_moss", "Diffuse", true),
        litter: station::load(&assets, "forest_floor", "Diffuse", true),
        grit: station::load(&assets, "asphalt_02", "Diffuse", true),
    });
}

/// Swaps each lifeless surface's material for the same one with moss, and leaves a twin to be
/// traced in its place.
fn overgrow(
    mut commands: Commands,
    weather: Res<Weather>,
    maps: Res<WaterMaps>,
    surveys: Res<Surveys>,
    grain: Res<Grain>,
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
    mut aged: ResMut<Assets<Aged>>,
    mut made: Local<HashMap<AssetId<StandardMaterial>, Handle<Aged>>>,
) {
    for (entity, name, mesh, look) in &loaded {
        if era_of(entity, &eras, &parents) != Some(Era::Ruins) {
            continue;
        }
        let lifeless = matches!(
            name.0.as_str(),
            "paint" | "clean" | "print" | "floor" | "wreck"
        ) || name.0.starts_with("scan:");
        let Some(base) = looks.get(&look.0).filter(|_| lifeless) else {
            continue;
        };
        let material = made
            .entry(look.0.id())
            .or_insert_with(|| {
                let grime = surveys.0[1].grime(&grain, 1.0);
                aged.add(Aged {
                    base: base.clone(),
                    extension: Moss {
                        growth: Growth {
                            paving: f32::from(name.0 == "floor"),
                            wreck: f32::from(name.0 == "wreck"),
                        },
                        decay: weather.decay.clone(),
                        moss: weather.moss.clone(),
                        litter: weather.litter.clone(),
                        bank: maps.bank.clone(),
                        grit: weather.grit.clone(),
                        lid: grime.lid,
                        soil: grime.soil,
                        grain: grime.grain,
                    },
                })
            })
            .clone();
        draw_with(&mut commands, entity, mesh, look, material);
    }
}

/// The original's weathering map: soft noise for where weather collects, branching cracks, and grit.
fn decay() -> Image {
    let n = DECAY_TEXELS;
    let mut seed = 101_027_u32;
    let mut random = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };

    let mut cracks = vec![0.0_f32; n * n];
    // Each crack wanders, thins as it goes, and now and then forks.
    let mut stack: Vec<(f32, f32, f32, f32, f32)> = (0..22)
        .map(|_| {
            (
                n as f32 * random(),
                n as f32 * random(),
                random() * std::f32::consts::TAU,
                17.0 + 33.0 * random(),
                0.97 + 3.0 * random(),
            )
        })
        .collect();
    while let Some((mut x, mut y, mut angle, length, width)) = stack.pop() {
        for i in 0..length as usize {
            angle += (random() - 0.5) * 1.18;
            let (px, py) = (
                x + angle.cos() * (3.0 + 15.0 * random()),
                y + angle.sin() * (3.0 + 15.0 * random()),
            );
            stroke(
                &mut cracks,
                n,
                (x, y),
                (px, py),
                width * (1.0 - i as f32 / length) + 0.36,
            );
            if width > 1.12 && random() < 0.17 {
                let turn = if random() < 0.5 { -1.0 } else { 1.0 };
                stack.push((px, py, angle + turn, 12.0 + random() * 8.0, width * 0.52));
            }
            (x, y) = (px, py);
        }
    }

    let mut weather = vec![0.0_f32; n * n];
    for octave in 0..8 {
        let cells = 4_usize << octave;
        let field: Vec<f32> = (0..cells * cells).map(|_| random() - 0.5).collect();
        let at = |i: usize, j: usize| field[(j % cells) * cells + i % cells];
        let weight = 158.0 * 0.694_f32.powi(octave);
        let size = n as f32 / cells as f32;
        for y in 0..n {
            let (y0, v) = (
                (y as f32 / size) as usize,
                smooth((y as f32 / size).fract()),
            );
            for x in 0..n {
                let (x0, u) = (
                    (x as f32 / size) as usize,
                    smooth((x as f32 / size).fract()),
                );
                let top = at(x0, y0) + (at(x0 + 1, y0) - at(x0, y0)) * u;
                let bottom = at(x0, y0 + 1) + (at(x0 + 1, y0 + 1) - at(x0, y0 + 1)) * u;
                weather[y * n + x] += weight * (top + (bottom - top) * v);
            }
        }
    }

    let mut data = Vec::with_capacity(n * n * 4);
    for (weather, crack) in weather.iter().zip(&cracks) {
        data.extend([
            (128.0 + weather).clamp(0.0, 255.0) as u8,
            (crack * 255.0) as u8,
            (random() * 255.0) as u8,
            255,
        ]);
    }
    let mut image = Image::new(
        Extent3d {
            width: n as u32,
            height: n as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        // `MipmapPlugin` adds the smaller levels from the pixels kept here.
        RenderAssetUsages::all(),
    );
    image.sampler = ImageSampler::Descriptor(repeating());
    image
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// Draws a line `width` pixels wide into `cover`, antialiased, as a canvas would.
fn stroke(cover: &mut [f32], n: usize, from: (f32, f32), to: (f32, f32), width: f32) {
    let (a, b) = (Vec2::from(from), Vec2::from(to));
    let reach = width / 2.0 + 1.0;
    let (low, high) = (a.min(b) - reach, a.max(b) + reach);
    let along = b - a;
    for y in (low.y.floor().max(0.0) as usize)..(high.y.ceil().min(n as f32) as usize) {
        for x in (low.x.floor().max(0.0) as usize)..(high.x.ceil().min(n as f32) as usize) {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let t = ((p - a).dot(along) / along.length_squared().max(1e-6)).clamp(0.0, 1.0);
            let covered = (width / 2.0 - p.distance(a + along * t) + 0.5).clamp(0.0, 1.0);
            let texel = &mut cover[y * n + x];
            *texel = texel.max(covered);
        }
    }
}
