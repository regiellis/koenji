//! Grime and wear laid by where a point is rather than by its UVs: soil and shoe scuffs at the foot
//! of whatever stands on the ground, rain streaks under the top of walls open to the sky, paint
//! chalked wherever the sky reaches, dust on what faces up under cover, trodden soil at floor level,
//! and iron dust from the brakes beside any track. soil.wesl beside this file makes it, as
//! `demo_kit::soil`; `Grimy` draws it over a `StandardMaterial`, and any other material can call
//! `soil` itself, as koenji's moss does, by carrying `Grime`'s bindings (120 to 124).
//!
//! What the layer knows of the scene comes from a `Survey`: the demo hands it each static mesh as it
//! loads, and it records from above, over each cell of a grid, the top of everything there (the lid)
//! and the top of the ground. It is what a top-down depth capture gives in other engines, made once
//! on the CPU.
//!
//! To use it: add `GrimePlugin`, make a `Survey` of a `Site`, `add` meshes to it as they load
//! (`publish` after each batch), and give surfaces `survey.grime(&grain, strength)` as the extension
//! of a `Grimy`, swapped in with `traced::draw_with` so that Solari still traces the plain surface.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    image::ImageSampler,
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat},
    shader::{ShaderRef, load_shader_library},
};

use crate::mipmaps::{append_mipmaps, repeating};

/// How far rain blows in under a roof's edge, in metres.
const DRIVEN: f32 = 0.75;
/// Tracks the shader takes, at most.
const TRACKS: usize = 4;
const GRAIN_TEXELS: usize = 1024;

/// A `StandardMaterial` with the layer over it.
pub type Grimy = ExtendedMaterial<StandardMaterial, Grime>;

pub struct GrimePlugin;

impl Plugin for GrimePlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "soil.wesl");
        embedded_asset!(app, "grime.wesl");
        app.add_plugins(MaterialPlugin::<Grimy>::default())
            .add_systems(PreStartup, make_grain);
    }
}

/// What a survey covers, and what it needs to know besides the meshes.
#[derive(Clone)]
pub struct Site {
    /// The ground covered, from its lowest corner, in metres along x and z.
    pub corner: Vec2,
    pub size: Vec2,
    /// Metres a cell. A quarter metre holds a station's doors and ledges.
    pub cell: f32,
    /// The height of the ground where the survey found none, and beyond it.
    pub ground: f32,
    pub tracks: Vec<Track>,
}

/// A straight run of track, whose brakes dust what is low beside it.
#[derive(Clone, Copy)]
pub struct Track {
    pub from: Vec2,
    pub to: Vec2,
    /// The height of the top of the rails.
    pub rails: f32,
}

/// Mirrors `Soil` in soil.wesl.
#[derive(ShaderType, Clone, Copy, Debug)]
pub struct Soil {
    corner: Vec2,
    size: Vec2,
    /// Each track's ends, x and z of one then of the other.
    tracks: [Vec4; TRACKS],
    /// The height of each track's rails.
    rails: Vec4,
    /// How much of the layer a surface takes, from 0 to 1.
    strength: f32,
    /// The ground beyond the survey.
    ground: f32,
    track_count: u32,
}

/// The layer's bindings, as `Grimy` carries them. A material of a demo's own that calls `soil`
/// copies these fields into the same bindings.
#[derive(Asset, AsBindGroup, TypePath, Clone)]
pub struct Grime {
    /// The survey: lid in red, the lowest lid within `DRIVEN` in green, ground in blue.
    #[texture(120)]
    #[sampler(121)]
    pub lid: Handle<Image>,
    #[uniform(122)]
    pub soil: Soil,
    /// Soft noise for the grain of every mark, from `Grain`.
    #[texture(123)]
    #[sampler(124)]
    pub grain: Handle<Image>,
}

impl MaterialExtension for Grime {
    fn fragment_shader() -> ShaderRef {
        "embedded://demo_kit/grime.wesl".into()
    }

    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://demo_kit/grime.wesl".into()
    }
}

/// The noise every mark of the layer is broken up by. It repeats every texel-count texels.
#[derive(Resource, Clone)]
pub struct Grain(pub Handle<Image>);

/// What a demo has surveyed of its scene so far, and its picture.
pub struct Survey {
    site: Site,
    wide: usize,
    long: usize,
    lid: Vec<f32>,
    ground: Vec<f32>,
    is_stale: bool,
    pub image: Handle<Image>,
}

/// Height of a cell where nothing stands.
const NOTHING: f32 = -1_000.0;

impl Survey {
    pub fn new(site: Site, images: &mut Assets<Image>) -> Self {
        let wide = (site.size.x / site.cell).round() as usize;
        let long = (site.size.y / site.cell).round() as usize;
        let mut survey = Self {
            site,
            wide,
            long,
            lid: vec![NOTHING; wide * long],
            ground: vec![NOTHING; wide * long],
            is_stale: false,
            image: Handle::default(),
        };
        survey.image = images.add(survey.picture());
        survey
    }

    /// Adds a mesh where it stands. Ground is what is walked on: only its faces turned up count, not
    /// a platform's edge.
    pub fn add(&mut self, mesh: &Mesh, place: &GlobalTransform, is_ground: bool) {
        let (Some(corners), Some(indices)) = (
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|corners| corners.as_float3()),
            mesh.indices(),
        ) else {
            return;
        };
        let corners: Vec<Vec3> = corners
            .iter()
            .map(|&corner| place.transform_point(Vec3::from(corner)))
            .collect();
        let indices: Vec<usize> = indices.iter().collect();
        for triangle in indices.as_chunks::<3>().0 {
            let triangle = triangle.map(|i| corners[i]);
            let [a, b, c] = triangle;
            self.raise(true, triangle);
            if is_ground && (b - a).cross(c - a).normalize_or_zero().y.abs() > 0.5 {
                self.raise(false, triangle);
            }
        }
        self.is_stale = true;
    }

    /// Makes the picture again if anything was added since it was last made.
    pub fn publish(&mut self, images: &mut Assets<Image>) {
        if self.is_stale {
            let _ = images.insert(&self.image, self.picture());
            self.is_stale = false;
        }
    }

    /// The layer for a surface that takes `strength` of it, from 0 to 1.
    pub fn grime(&self, grain: &Grain, strength: f32) -> Grime {
        let mut tracks = [Vec4::ZERO; TRACKS];
        let mut rails = [0.0; TRACKS];
        for (i, track) in self.site.tracks.iter().take(TRACKS).enumerate() {
            tracks[i] = Vec4::new(track.from.x, track.from.y, track.to.x, track.to.y);
            rails[i] = track.rails;
        }
        Grime {
            lid: self.image.clone(),
            soil: Soil {
                corner: self.site.corner,
                size: self.site.size,
                tracks,
                rails: Vec4::from_array(rails),
                strength,
                ground: self.site.ground,
                track_count: self.site.tracks.len().min(TRACKS) as u32,
            },
            grain: grain.0.clone(),
        }
    }

    /// Raises each cell a triangle covers, of the lid or of the ground, to the triangle's height
    /// there. Its edges are drawn as well, so that a wall, which is only a line from above, and a
    /// triangle smaller than a cell still count.
    fn raise(&mut self, is_lid: bool, [a, b, c]: [Vec3; 3]) {
        let (wide, long) = (self.wide, self.long);
        let (corner, cell) = (self.site.corner, self.site.cell);
        let heights = if is_lid {
            &mut self.lid
        } else {
            &mut self.ground
        };
        let last = Vec2::new(wide as f32 - 1.0, long as f32 - 1.0);
        let at = |p: Vec3| (p.xz() - corner) / cell - 0.5;
        let (pa, pb, pc) = (at(a), at(b), at(c));
        let mut put = |at: Vec2, y: f32| {
            if at.cmpge(Vec2::ZERO).all() && at.cmple(last).all() {
                let height = &mut heights[at.y as usize * wide + at.x as usize];
                *height = height.max(y);
            }
        };
        for (p, q, from, to) in [(pa, pb, a.y, b.y), (pb, pc, b.y, c.y), (pc, pa, c.y, a.y)] {
            let steps = (q - p).abs().max_element().ceil().max(1.0) as usize;
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                put((p + (q - p) * t).round(), from + (to - from) * t);
            }
        }
        let area = (pb - pa).perp_dot(pc - pa);
        let low = pa.min(pb).min(pc).ceil().max(Vec2::ZERO);
        let high = pa.max(pb).max(pc).floor().min(last);
        if area.abs() < 1e-6 || low.cmpgt(high).any() {
            return;
        }
        for z in low.y as usize..=high.y as usize {
            for x in low.x as usize..=high.x as usize {
                let p = Vec2::new(x as f32, z as f32);
                let u = (pc - pb).perp_dot(p - pb) / area;
                let v = (pa - pc).perp_dot(p - pc) / area;
                let w = 1.0 - u - v;
                if u >= 0.0 && v >= 0.0 && w >= 0.0 {
                    put(p, u * a.y + v * b.y + w * c.y);
                }
            }
        }
    }

    /// The survey as a picture: the lid, the lowest lid within `DRIVEN`, and the ground.
    fn picture(&self) -> Image {
        let (wide, long) = (self.wide, self.long);
        let reach = (DRIVEN / self.site.cell).round() as isize;
        // The lowest within reach, across then along.
        let lowest = |values: &[f32], step: (isize, isize)| -> Vec<f32> {
            let mut out = vec![0.0; values.len()];
            for z in 0..long as isize {
                for x in 0..wide as isize {
                    let mut lowest = f32::MAX;
                    for d in -reach..=reach {
                        let (nx, nz) = (x + d * step.0, z + d * step.1);
                        if nx >= 0 && nz >= 0 && (nx as usize) < wide && (nz as usize) < long {
                            lowest = lowest.min(values[nz as usize * wide + nx as usize]);
                        }
                    }
                    out[z as usize * wide + x as usize] = lowest;
                }
            }
            out
        };
        let open = lowest(&lowest(&self.lid, (1, 0)), (0, 1));
        let mut data = Vec::with_capacity(wide * long * 8);
        for ((&lid, &open), &ground) in self.lid.iter().zip(&open).zip(&self.ground) {
            let ground = if ground > NOTHING {
                ground
            } else {
                self.site.ground
            };
            for value in [lid, open, ground, 0.0] {
                data.extend(half::f16::from_f32(value).to_le_bytes());
            }
        }
        let mut image = Image::new(
            Extent3d {
                width: wide as u32,
                height: long as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            data,
            TextureFormat::Rgba16Float,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.sampler = ImageSampler::linear();
        image
    }

    /// The lid and the ground over a point, for tests.
    #[cfg(test)]
    fn at(&self, x: f32, z: f32) -> (f32, f32) {
        let cell = ((Vec2::new(x, z) - self.site.corner) / self.site.cell).floor();
        let i = cell.y as usize * self.wide + cell.x as usize;
        (self.lid[i], self.ground[i])
    }
}

/// Makes `Grain`: soft noise of eight octaves that repeats both ways.
fn make_grain(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let n = GRAIN_TEXELS;
    let mut seed = 101_027_u32;
    let mut random = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32 - 0.5
    };
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let mut sum = vec![0.0_f32; n * n];
    for octave in 0..8 {
        let cells = 4_usize << octave;
        let field: Vec<f32> = (0..cells * cells).map(|_| random()).collect();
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
                sum[y * n + x] += weight * (top + (bottom - top) * v);
            }
        }
    }
    let data = sum
        .iter()
        .flat_map(|value| {
            let value = (128.0 + value).clamp(0.0, 255.0) as u8;
            [value, value, value, 255]
        })
        .collect();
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
    append_mipmaps(&mut image);
    image.sampler = ImageSampler::Descriptor(repeating());
    commands.insert_resource(Grain(images.add(image)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn survey() -> Survey {
        let site = Site {
            corner: Vec2::new(-20.0, -20.0),
            size: Vec2::new(40.0, 40.0),
            cell: 0.25,
            ground: -7.0,
            tracks: vec![],
        };
        Survey::new(site, &mut Assets::default())
    }

    /// Adds four corners, in order round the edge, as two triangles.
    fn quad(survey: &mut Survey, corners: [Vec3; 4], is_ground: bool) {
        let mut mesh = Mesh::new(
            bevy::mesh::PrimitiveTopology::TriangleList,
            RenderAssetUsages::all(),
        );
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            corners.map(|c| c.to_array()).to_vec(),
        );
        mesh.insert_indices(bevy::mesh::Indices::U32(vec![0, 1, 2, 0, 2, 3]));
        survey.add(&mesh, &GlobalTransform::IDENTITY, is_ground);
    }

    /// A rectangle level at `y`, between two corners.
    fn level(low: Vec2, high: Vec2, y: f32) -> [Vec3; 4] {
        [
            Vec3::new(low.x, y, low.y),
            Vec3::new(high.x, y, low.y),
            Vec3::new(high.x, y, high.y),
            Vec3::new(low.x, y, high.y),
        ]
    }

    /// A wall standing at `x`, from `z0` to `z1` and from `y0` to `y1`.
    fn wall(x: f32, (z0, z1): (f32, f32), (y0, y1): (f32, f32)) -> [Vec3; 4] {
        [
            Vec3::new(x, y0, z0),
            Vec3::new(x, y0, z1),
            Vec3::new(x, y1, z1),
            Vec3::new(x, y1, z0),
        ]
    }

    #[test]
    fn a_roof_covers_what_is_under_it_and_nothing_beside() {
        let mut survey = survey();
        let roof = level(Vec2::new(-4.0, -10.0), Vec2::new(4.0, 10.0), 4.2);
        quad(&mut survey, roof, false);
        assert_eq!(survey.at(0.0, 0.0).0, 4.2);
        assert_eq!(survey.at(3.8, -9.8).0, 4.2);
        assert_eq!(survey.at(5.0, 0.0).0, NOTHING);
        assert_eq!(survey.at(0.0, 11.0).0, NOTHING);
    }

    #[test]
    fn a_wall_seen_edge_on_stands_at_its_top() {
        let mut survey = survey();
        quad(&mut survey, wall(2.0, (-1.0, 1.0), (0.0, 1.8)), false);
        assert_eq!(survey.at(2.0, 0.0).0, 1.8);
    }

    #[test]
    fn only_ground_facing_up_is_ground() {
        let mut survey = survey();
        let platform = level(Vec2::new(-3.0, -5.0), Vec2::new(3.0, 5.0), 0.0);
        quad(&mut survey, platform, true);
        // The platform's edge, standing on the ballast.
        quad(&mut survey, wall(3.0, (-5.0, 5.0), (-1.3, 0.0)), true);
        let ballast = level(Vec2::new(3.0, -5.0), Vec2::new(8.0, 5.0), -1.3);
        quad(&mut survey, ballast, true);
        assert_eq!(survey.at(0.0, 0.0).1, 0.0);
        assert_eq!(survey.at(5.0, 0.0).1, -1.3);
        assert_eq!(survey.at(5.0, 0.0).0, -1.3);
    }
}
