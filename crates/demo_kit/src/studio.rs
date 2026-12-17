//! A room with a wooden floor for showing one thing in good light.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::{
    asset::RenderAssetUsages,
    ecs::system::SystemParam,
    math::Affine2,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::mipmaps::tiled;

/// Metres across the room, up, and deep. The camera stands inside it.
const ROOM: Vec3 = Vec3::new(8.0, 3.8, 7.0);
/// Where the back wall is.
const BACK: f32 = -1.9;

#[derive(SystemParam)]
pub struct Studio<'w, 's> {
    pub commands: Commands<'w, 's>,
    assets: Res<'w, AssetServer>,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
}

/// A lamp made of one lit rectangle. Solari has no other kind.
#[derive(Clone, Copy)]
pub struct Panel {
    pub at: Vec3,
    pub aim: Vec3,
    pub size: Vec2,
    /// Candela per square metre.
    pub light: Vec3,
}

impl Studio<'_, '_> {
    /// A Poly Haven scan spread over a surface of `size` metres, one repeat every `span`.
    pub fn scan(&self, folder: &str, size: Vec2, span: f32, paint: f32) -> StandardMaterial {
        let map = |name: &str, is_srgb| {
            Some(
                self.assets
                    .load_builder()
                    .with_settings(tiled(is_srgb))
                    .load(format!("{folder}/{name}.jpg")),
            )
        };
        StandardMaterial {
            base_color: Color::linear_rgb(paint, paint, paint),
            base_color_texture: map("Diffuse", true),
            normal_map_texture: map("nor_gl", false),
            metallic_roughness_texture: map("arm", false),
            perceptual_roughness: 1.0,
            metallic: 0.0,
            uv_transform: Affine2::from_scale(size / span),
            ..default()
        }
    }

    pub fn place(
        &mut self,
        name: &'static str,
        mesh: Mesh,
        material: StandardMaterial,
        place: Transform,
    ) -> Result {
        // Solari traces nothing without tangents.
        self.commands.spawn((
            Name::new(name),
            Mesh3d(self.meshes.add(mesh.with_generated_tangents()?)),
            MeshMaterial3d(self.materials.add(material)),
            place,
        ));
        Ok(())
    }

    /// Floor, four walls and a ceiling, from the scans `herringbone_parquet` and
    /// `plastered_wall_04` in a demo's folder. `paint` darkens the walls: a low one makes the
    /// subject stand out and throws little light back.
    pub fn room(&mut self, scans: &str, paint: f32) -> Result {
        let middle = BACK + ROOM.z / 2.0;
        let half = ROOM / 2.0;
        let upright = Quat::from_rotation_x(FRAC_PI_2);
        // Where each side is, how it is turned, and its size.
        let sides = [
            (Vec3::new(0.0, half.y, BACK), upright, ROOM.xy()),
            (
                Vec3::new(0.0, half.y, BACK + ROOM.z),
                Quat::from_rotation_x(-FRAC_PI_2),
                ROOM.xy(),
            ),
            (
                Vec3::new(-half.x, half.y, middle),
                Quat::from_rotation_y(FRAC_PI_2) * upright,
                ROOM.zy(),
            ),
            (
                Vec3::new(half.x, half.y, middle),
                Quat::from_rotation_y(-FRAC_PI_2) * upright,
                ROOM.zy(),
            ),
            (
                Vec3::new(0.0, ROOM.y, middle),
                Quat::from_rotation_x(PI),
                ROOM.xz(),
            ),
        ];
        let plane = |size: Vec2| Plane3d::default().mesh().size(size.x, size.y).build();
        for (place, turn, size) in sides {
            let wall = self.scan(&format!("{scans}/plastered_wall_04"), size, 3.2, paint);
            let place = Transform::from_translation(place).with_rotation(turn);
            self.place("Wall", plane(size), wall, place)?;
        }
        let floor = self.scan(
            &format!("{scans}/herringbone_parquet"),
            ROOM.xz(),
            3.4,
            0.55,
        );
        let place = Transform::from_xyz(0.0, 0.0, middle);
        self.place("Floor", plane(ROOM.xz()), floor, place)
    }

    pub fn lamp(&mut self, name: &'static str, panel: Panel) -> Result {
        let material = StandardMaterial {
            base_color: Color::BLACK,
            emissive: LinearRgba::from_vec3(panel.light),
            ..default()
        };
        // A rectangle's face is its back to `looking_at`.
        let place =
            Transform::from_translation(panel.at).looking_at(panel.at * 2.0 - panel.aim, Vec3::Y);
        self.place(
            name,
            Rectangle::from_size(panel.size).mesh().build(),
            material,
            place,
        )
    }
}

/// A box whose edges are cut at an angle, because real ones catch the light.
pub fn bevelled(size: Vec3, cut: f32) -> Mesh {
    let half = size / 2.0;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();
    let mut face = |corners: &[Vec3]| {
        let mut normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize();
        let first = positions.len() as u32;
        let flipped = normal.dot(corners[0]) < 0.0;
        if flipped {
            normal = -normal;
        }
        let side = normal.any_orthonormal_vector();
        let up = normal.cross(side);
        for corner in corners {
            positions.push(*corner);
            normals.push(normal);
            uvs.push(Vec2::new(corner.dot(side), corner.dot(up)));
        }
        for i in 1..corners.len() as u32 - 1 {
            let turn = if flipped {
                [0, i + 1, i]
            } else {
                [0, i, i + 1]
            };
            indices.extend(turn.map(|corner| first + corner));
        }
    };
    // The corner of one face of the box, after the cut.
    let corner = |axis: usize, sign: Vec3| {
        let mut at = half - cut;
        at[axis] = half[axis];
        at * sign
    };
    let signs = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
    for axis in 0..3 {
        let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
        let sign = |a: f32, (u, v): (f32, f32)| {
            let mut sign = Vec3::ZERO;
            (sign[axis], sign[b], sign[c]) = (a, u, v);
            sign
        };
        for a in [-1.0, 1.0] {
            face(&signs.map(|uv| corner(axis, sign(a, uv))));
        }
        // The four cuts that run along this axis.
        for uv in signs {
            let (low, high) = (sign(-1.0, uv), sign(1.0, uv));
            face(&[
                corner(b, low),
                corner(b, high),
                corner(c, high),
                corner(c, low),
            ]);
        }
    }
    for x in [-1.0, 1.0] {
        for y in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                let sign = Vec3::new(x, y, z);
                face(&[corner(0, sign), corner(1, sign), corner(2, sign)]);
            }
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}
