//! Turns a photographed sky into the cubemap that Solari, `Skybox` and water shaders read.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{
        Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
    },
};

/// The directional light carries the sun, so its disc is capped here to avoid counting it twice.
const SUN_DISC_LIMIT: f32 = 40.0;

const FACE_SIZE: u32 = 1024;

/// The direction through a texel, for faces in the order +X, -X, +Y, -Y, +Z, -Z. `u` and `v` run
/// from -1 to 1. Cubemaps are left-handed, so Z is flipped into Bevy's world.
fn texel_direction(face: usize, u: f32, v: f32) -> Vec3 {
    let direction = match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    };
    (direction * Vec3::new(1.0, 1.0, -1.0)).normalize()
}

/// Reads an HDR panorama. The position runs from 0 to 1, from the top left.
pub fn panorama(image: &Image) -> impl Fn(Vec2) -> Vec3 {
    assert_eq!(image.texture_descriptor.format, TextureFormat::Rgba32Float);
    let (width, height) = (image.width() as usize, image.height() as usize);
    let data = image
        .data
        .as_ref()
        .expect("the loader keeps the pixels on the CPU");
    let pixel = move |x: usize, y: usize| {
        let at = (y * width + x) * 16;
        let channel =
            |i: usize| f32::from_le_bytes(data[at + i * 4..at + i * 4 + 4].try_into().unwrap());
        Vec3::new(channel(0), channel(1), channel(2)).min(Vec3::splat(SUN_DISC_LIMIT))
    };
    move |uv| {
        let at = uv * Vec2::new(width as f32, height as f32) - 0.5;
        let low = at.floor();
        let blend = at - low;
        let column = |x: f32| (x as i64).rem_euclid(width as i64) as usize;
        let row = |y: f32| (y.max(0.0) as usize).min(height - 1);
        let (x0, x1) = (column(low.x), column(low.x + 1.0));
        let (y0, y1) = (row(low.y), row(low.y + 1.0));
        pixel(x0, y0)
            .lerp(pixel(x1, y0), blend.x)
            .lerp(pixel(x0, y1).lerp(pixel(x1, y1), blend.x), blend.y)
    }
}

/// A cubemap of the light that arrives from each direction, down to one texel a face.
pub fn cubemap(radiance: impl Fn(Vec3) -> Vec3) -> Image {
    let mut bytes = Vec::new();
    for face in 0..6 {
        let mut size = FACE_SIZE as usize;
        let texel = |index: usize| (index as f32 + 0.5) / FACE_SIZE as f32 * 2.0 - 1.0;
        let mut level: Vec<Vec3> = (0..size * size)
            .map(|i| {
                let direction = texel_direction(face, texel(i % size), texel(i / size));
                radiance(direction)
            })
            .collect();
        // The smaller levels stand in for what rough water mirrors.
        loop {
            for color in &level {
                for channel in [color.x, color.y, color.z, 1.0] {
                    bytes.extend_from_slice(&half::f16::from_f32(channel).to_le_bytes());
                }
            }
            if size == 1 {
                break;
            }
            let next = size / 2;
            level = (0..next * next)
                .map(|i| {
                    let at = i / next * 2 * size + i % next * 2;
                    (level[at] + level[at + 1] + level[at + size] + level[at + size + 1]) / 4.0
                })
                .collect();
            size = next;
        }
    }

    let mut image = Image::new_uninit(
        Extent3d {
            width: FACE_SIZE,
            height: FACE_SIZE,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(bytes);
    image.texture_descriptor.mip_level_count = FACE_SIZE.ilog2() + 1;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        mipmap_filter: ImageFilterMode::Linear,
        ..ImageSamplerDescriptor::linear()
    });
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image
}
