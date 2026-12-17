//! The water of 2126: the flooded track bed, and the puddles in the hollows of the platform. Where
//! they lie and how they move follows the original's `waterline.ts` and `ripples.ts`;
//! assets/koenji/water.wesl shades them.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
        TextureDimension, TextureFormat,
    },
    shader::ShaderRef,
};
use demo_kit::mipmaps::repeating;

use crate::{
    era::Era,
    hole::Daylight,
    sky::{self, Sky},
};

const SHADER: &str = "koenji/water.wesl";
/// Heights of the two waters, from the top of the paving.
const TRACK_LEVEL: f32 = -0.5;
const PUDDLE_LEVEL: f32 = 0.008;
/// What the bank map covers of the platform, in metres, and its size in texels.
const BANK: Vec2 = Vec2::new(8.5, 108.0);
const BANK_TEXELS: UVec2 = UVec2::new(384, 4096);
const WAVE_TEXELS: u32 = 384;

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default())
            .add_systems(Startup, survey)
            .add_systems(
                Update,
                (
                    flood.run_if(resource_exists::<Sky>),
                    relight.run_if(resource_changed::<Daylight>),
                )
                    .chain(),
            );
    }
}

/// Where the water lies on the platform and how it moves, made once. The moss reads the bank too.
#[derive(Resource)]
pub struct WaterMaps {
    /// Slopes of the waves in red and green, and the light they gather on the bed in blue.
    pub waves: Handle<Image>,
    /// How far each point of the platform is inside a puddle, in metres.
    pub bank: Handle<Image>,
}

fn survey(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(WaterMaps {
        waves: images.add(waves()),
        bank: images.add(bank()),
    });
}

/// Mirrors `Water` in assets/koenji/water.wesl.
#[derive(ShaderType, Clone, Copy)]
struct Water {
    to_sun: Vec3,
    /// Luminance in cd/m² of one unit of light here.
    luminance: f32,
    sunlight: Vec3,
    /// 1 for the track bed, deep enough to colour what is under it; 0 for a puddle.
    flooded: f32,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct WaterMaterial {
    #[uniform(0)]
    water: Water,
    #[texture(1, dimension = "cube")]
    #[sampler(2)]
    sky: Handle<Image>,
    /// Slopes of the waves in red and green, and the light they gather on the bed in blue.
    #[texture(3)]
    #[sampler(4)]
    waves: Handle<Image>,
    /// How far each point of the platform is inside a puddle, in metres.
    #[texture(5)]
    #[sampler(6)]
    bank: Handle<Image>,
}

impl Material for WaterMaterial {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn reads_view_transmission_texture(&self) -> bool {
        true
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

fn flood(
    mut commands: Commands,
    sky: Res<Sky>,
    daylight: Res<Daylight>,
    maps: Res<WaterMaps>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut is_done: Local<bool>,
) {
    if std::mem::replace(&mut *is_done, true) {
        return;
    }
    let mut water = |flooded: bool| {
        materials.add(WaterMaterial {
            water: Water {
                to_sun: daylight.toward,
                luminance: sky::luminance(),
                sunlight: daylight.strength,
                flooded: if flooded { 1.0 } else { 0.0 },
            },
            sky: sky.live.clone(),
            waves: maps.waves.clone(),
            bank: maps.bank.clone(),
        })
    };
    let (track, puddles) = (water(true), water(false));
    // The track bed either side of the platform, all of it past the platform's ends, and the pit at
    // the foot of the stairs. The platform hides what lies under it.
    let beds = [
        (Vec2::new(-6.3, 0.0), Vec2::new(4.1, 108.0)),
        (Vec2::new(6.3, 0.0), Vec2::new(4.1, 108.0)),
        (Vec2::new(0.0, 115.5), Vec2::new(16.7, 123.0)),
        (Vec2::new(0.0, -115.5), Vec2::new(16.7, 123.0)),
        (Vec2::new(0.0, -15.75), Vec2::new(1.92, 7.5)),
    ];
    for (at, size) in beds {
        commands.spawn((
            Name::new("Water"),
            Era::Ruins,
            Mesh3d(meshes.add(Plane3d::new(Vec3::Y, size / 2.0))),
            MeshMaterial3d(track.clone()),
            Transform::from_xyz(at.x, TRACK_LEVEL, at.y),
        ));
    }
    commands.spawn((
        Name::new("Puddles"),
        Era::Ruins,
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, BANK / 2.0))),
        MeshMaterial3d(puddles),
        Transform::from_xyz(0.0, PUDDLE_LEVEL, 0.0),
    ));
}

fn relight(daylight: Res<Daylight>, mut waters: ResMut<Assets<WaterMaterial>>) {
    for (_, material) in waters.iter_mut() {
        material.water.to_sun = daylight.toward;
        material.water.sunlight = daylight.strength;
        material.water.luminance = sky::luminance();
    }
}

/// The original's hollows in the paving, each `(x, z, radius, radius / length, lean)`, filed by the
/// metre of Z they reach.
fn pockets() -> Vec<Vec<[f32; 5]>> {
    let mut rows = vec![Vec::new(); 160];
    let mut pocket = |x: f32, z: f32, r: f32, long: f32, lean: f32| {
        let k = r / long;
        let mut j = (z - long - 0.7 / k).floor();
        while j <= z + long + 0.7 / k {
            rows[(j + 80.0) as usize].push([x, z, r, k, lean]);
            j += 1.0;
        }
    };
    for side in [-1.0_f32, 1.0] {
        for i in (-8..=8).filter(|i| !matches!(i, 0 | 1)) {
            let phase = i as f32 * 4.41 + side * 2.5;
            let z = i as f32 * 6.32 + phase.sin() * 0.87 + if side < 0.0 { 1.14 } else { 0.0 };
            let x = side * (2.13 + 0.54 * (phase * 1.62).sin());
            let r = 0.75 + 0.26 * (phase * 1.41).cos();
            pocket(x, z, r, 1.63 + 0.48 * phase.sin(), 0.2 * phase.cos());
            pocket(x - 0.67 * side, z + 0.82, 0.34, 0.83, -0.31);
            pocket(x + 0.44 * side, z - 2.41, 0.34, 0.44, 0.17);
        }
    }
    for [x, z, r, long, lean] in [
        [2.08, 5.24, 1.06, 2.14, -0.14],
        [1.29, 6.31, 0.47, 0.55, 0.11],
        [2.53, 9.17, 0.61, 0.68, 0.0],
        [1.78, 0.1, 0.72, 1.17, 0.23],
        [2.64, -0.43, 0.33, 0.58, 0.09],
        [-2.17, 6.44, 1.02, 1.72, 0.32],
        [-2.76, 8.34, 0.57, 0.47, 0.02],
        [-1.45, 3.55, 0.38, 0.51, 0.0],
        [-2.53, 0.15, 0.91, 1.92, -0.25],
    ] {
        pocket(x, z, r, long, lean);
    }
    rows
}

/// How far a point of the platform is inside a puddle, in metres: below zero it is dry.
fn margin(rows: &[Vec<[f32; 5]>], x: f32, z: f32) -> f32 {
    let mut shore = -0.66_f32;
    let row = (z.floor() + 80.0).clamp(0.0, 159.0) as usize;
    for &[cx, cz, r, k, lean] in &rows[row] {
        let (dx, dz) = (x - cx - (z - cz) * lean, (z - cz) * k);
        shore = shore.max(r - (dx * dx + dz * dz).sqrt());
    }
    // A ragged shore.
    if shore.abs() < 0.56 {
        shore += 0.123 * (z * 4.34 + x * 3.2).sin()
            + 0.081 * (x * 11.53 - z * 6.48).cos()
            + 0.046 * (z * 13.7 + (x * 17.9).sin() * 2.6).sin()
            + 0.033 * (x * 29.4 + z * 24.6).cos();
    }
    // None reach the edges, the ends or the stairs.
    shore
        .min(3.98 - x.abs())
        .min(53.57 - z.abs())
        .min((x.abs() - 1.19).max(z + 11.81).max(-19.93 - z))
}

/// The margin over the platform, stored as the original stores it.
fn bank() -> Image {
    let rows = pockets();
    let UVec2 {
        x: width,
        y: length,
    } = BANK_TEXELS;
    let mut data = Vec::with_capacity((width * length) as usize);
    for j in 0..length {
        let z = ((j as f32 + 0.5) / length as f32 - 0.5) * BANK.y;
        for i in 0..width {
            let x = ((i as f32 + 0.5) / width as f32 - 0.5) * BANK.x;
            data.push((127.5 + margin(&rows, x, z) * 205.0).clamp(0.0, 255.0) as u8);
        }
    }
    let mut image = Image::new(
        Extent3d {
            width,
            height: length,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    image
}

/// A tile of small waves, a sum of sines that repeat across it. Light through them is traced to a
/// floor below, and gathers where the rays cross: the caustics.
fn waves() -> Image {
    let n = WAVE_TEXELS as usize;
    let (mut dx, mut dz) = (vec![0.0_f32; n * n], vec![0.0_f32; n * n]);
    let mut seed = 51_512_u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    for _ in 0..26 {
        let (angle, frequency) = (
            random() * std::f32::consts::TAU,
            2.0 + random().powf(1.55) * 21.0,
        );
        let (kx, ky) = (
            (angle.cos() * frequency).round(),
            (angle.sin() * frequency).round(),
        );
        let (phase, weight) = (
            random() * std::f32::consts::TAU,
            0.33 / (1.0 + frequency * 0.025),
        );
        for z in 0..n {
            for x in 0..n {
                let w = weight
                    * ((kx * x as f32 + ky * z as f32) * std::f32::consts::TAU / n as f32 + phase)
                        .sin();
                dx[z * n + x] += w * kx / frequency;
                dz[z * n + x] += w * ky / frequency;
            }
        }
    }
    let wrap = |x: isize, y: isize| {
        x.rem_euclid(n as isize) as usize + y.rem_euclid(n as isize) as usize * n
    };
    let mut light = vec![0.0_f32; n * n];
    for z in 0..n {
        for x in 0..n {
            let i = z * n + x;
            let (u, v) = (x as f32 - dx[i] * 6.4, z as f32 - dz[i] * 6.4);
            let (a, b) = (u.floor(), v.floor());
            let (s, t) = (u - a, v - b);
            let (a, b) = (a as isize, b as isize);
            light[wrap(a, b)] += (1.0 - s) * (1.0 - t);
            light[wrap(a + 1, b)] += s * (1.0 - t);
            light[wrap(a, b + 1)] += (1.0 - s) * t;
            light[wrap(a + 1, b + 1)] += s * t;
        }
    }
    let mut data = Vec::with_capacity(n * n * 4);
    for z in 0..n {
        for x in 0..n {
            let (i, (xi, zi)) = (z * n + x, (x as isize, z as isize));
            let gathered = light[i] * 4.0
                + light[wrap(xi - 1, zi)]
                + light[wrap(xi + 1, zi)]
                + light[wrap(xi, zi + 1)]
                + light[wrap(xi, zi - 1)];
            data.extend([
                (128.0 + dx[i] * 66.0).clamp(0.0, 255.0) as u8,
                (128.0 + dz[i] * 66.0).clamp(0.0, 255.0) as u8,
                (gathered * 5.6).min(255.0) as u8,
                255,
            ]);
        }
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
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(repeating());
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puddles_lie_in_the_hollows_and_not_at_the_edges() {
        let rows = pockets();
        assert!(margin(&rows, 2.08, 5.24) > 0.5);
        assert!(margin(&rows, 4.1, 5.24) < 0.0);
        assert!(margin(&rows, 0.0, 30.0) < 0.0);
    }
}
