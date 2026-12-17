//! Mipmaps for textures loaded from JPEG and PNG, which Bevy uploads without any. Scanned surfaces
//! carry detail down to the pixel and would crawl with noise at a distance.

use bevy::{
    asset::RenderAssetUsages,
    image::{
        ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor,
    },
    prelude::*,
    render::render_resource::{TextureDimension, TextureFormat},
};

pub struct MipmapPlugin;

impl Plugin for MipmapPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, build_mipmaps);
    }
}

/// Sampling for a texture that repeats across a surface.
pub fn repeating() -> ImageSamplerDescriptor {
    ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..ImageSamplerDescriptor::linear()
    }
}

/// Load settings for a texture that repeats across a surface.
pub fn tiled(is_srgb: bool) -> impl Fn(&mut ImageLoaderSettings) + Clone + Send + Sync {
    move |settings| {
        settings.is_srgb = is_srgb;
        // `build_mipmaps` needs the pixels on the CPU.
        settings.asset_usage = RenderAssetUsages::all();
        settings.sampler = ImageSampler::Descriptor(repeating());
    }
}

fn build_mipmaps(mut events: MessageReader<AssetEvent<Image>>, mut images: ResMut<Assets<Image>>) {
    for event in events.read() {
        // An image that replaces another arrives as `Modified`.
        let (AssetEvent::Added { id } | AssetEvent::Modified { id }) = event else {
            continue;
        };
        if images.get(*id).is_some_and(lacks_mipmaps)
            && let Some(mut image) = images.get_mut(*id)
        {
            append_mipmaps(&mut image);
        }
    }
}

fn lacks_mipmaps(image: &Image) -> bool {
    let texture = &image.texture_descriptor;
    matches!(
        texture.format,
        TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb
    ) && texture.dimension == TextureDimension::D2
        && texture.size.depth_or_array_layers == 1
        && texture.mip_level_count == 1
        && texture.size.width >= 512
        && image.data.is_some()
}

/// Box-filters an 8-bit RGBA image down to 1x1 and stores every level after the first.
pub(crate) fn append_mipmaps(image: &mut Image) {
    let (mut width, mut height) = (image.width() as usize, image.height() as usize);
    let data = image.data.as_mut().expect("checked by the caller");
    assert_eq!(data.len(), width * height * 4, "expected 8-bit RGBA");

    let mut level = data.clone();
    let mut levels = 1;
    while width > 1 || height > 1 {
        let (half_width, half_height) = ((width / 2).max(1), (height / 2).max(1));
        let mut smaller = Vec::with_capacity(half_width * half_height * 4);
        for y in 0..half_height {
            let (y0, y1) = (y * 2, (y * 2 + 1).min(height - 1));
            for x in 0..half_width {
                let (x0, x1) = (x * 2, (x * 2 + 1).min(width - 1));
                let corners = [(x0, y0), (x1, y0), (x0, y1), (x1, y1)].map(|(x, y)| {
                    let at = (y * width + x) * 4;
                    &level[at..at + 4]
                });
                for channel in 0..4 {
                    let sum: u32 = corners.iter().map(|texel| u32::from(texel[channel])).sum();
                    smaller.push(((sum + 2) / 4) as u8);
                }
            }
        }
        data.extend_from_slice(&smaller);
        level = smaller;
        (width, height) = (half_width, half_height);
        levels += 1;
    }
    image.texture_descriptor.mip_level_count = levels;
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{asset::RenderAssetUsages, render::render_resource::Extent3d};

    #[test]
    fn mipmaps_cover_odd_sizes_down_to_one_pixel() {
        let mut image = Image::new_fill(
            Extent3d {
                width: 5,
                height: 3,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[10, 20, 30, 255],
            TextureFormat::Rgba8Unorm,
            RenderAssetUsages::all(),
        );

        append_mipmaps(&mut image);

        let data = image.data.unwrap();
        assert_eq!(image.texture_descriptor.mip_level_count, 3);
        assert_eq!(data.len(), (5 * 3 + 2 + 1) * 4);
        assert_eq!(&data[data.len() - 4..], &[10, 20, 30, 255]);
    }
}
