//! What the hole lifts: embers rising from the platform, and what its wind takes from where it really
//! is. A Japanese platform is kept clean, so nothing lies about to be lifted: tickets and receipts blow
//! out of the recycling bins, an evening paper left on a seat comes apart page by page, and leaves are
//! torn from the street trees, or in 2126 from the crowns over the ruins. Each waits unseen where it
//! is until the wind reaches it, is drawn in and swirled round the walker while the hole is open,
//! flutters down as it collapses, and lies where it lands until the walk restarts.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    gltf::GltfMaterialName,
    mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology},
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{
        AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    },
    shader::ShaderRef,
};

use crate::{
    era::{Era, Live, Travel, era_of},
    hole::{Beats, COLLAPSE, Event, Hole},
    station::Dressing,
};

const EMBERS: u32 = 12_000;
const SHADER: &str = "koenji/embers.wesl";

/// The recycling bins, from the original's `stationDrinks.ts`: which way each faces across the
/// platform, and where it stands along it. Each has two round mouths in its face.
const BINS: [(f32, f32); 2] = [(1.0, 5.57), (-1.0, -29.38)];
const TICKETS_PER_BIN: u32 = 40;
const RECEIPTS_PER_BIN: u32 = 20;
/// The evening paper left on a seat, from the original's `station.ts`, and the pages it comes apart
/// into.
const NEWSPAPER: Vec3 = Vec3::new(0.374, 0.458, -3.97);
const PAGES: u32 = 12;
/// Leaves torn from the street trees in 2026, and from the crowns over the ruins in 2126.
const LEAVES: [u32; 2] = [300, 420];
/// How far along the platform a crown may be for its leaves to come.
const CROWN_REACH: f32 = 55.0;

/// How far out toward the hole, from where the walker stood, the air is drawn in and turns. The
/// litter is carried away from the walker and up toward the hole, in front of them as they look.
const VORTEX: f32 = 10.0;

/// The ground a piece comes to rest on: the platform, the ballast beside it, and the street below.
const PLATFORM: Vec2 = Vec2::new(3.433, 53.34);
const BALLAST: (f32, f32) = (8.4, -1.33);
const STREET: f32 = -7.36;

pub struct DebrisPlugin;

impl Plugin for DebrisPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<EmberMaterial>::default())
            .add_systems(Startup, (spawn_embers, spawn_litter))
            .add_systems(
                Update,
                (
                    gather.after(Dressing),
                    stir.after(Beats)
                        .run_if(resource_changed::<Hole>.or_else(resource_changed::<Live>)),
                    (restart, blow).chain().after(Beats),
                ),
            );
    }
}

/// Mirrors `Embers` in assets/koenji/embers.wesl.
#[derive(ShaderType, Clone, Copy, Default)]
struct Embers {
    opened: f32,
    closed: f32,
    night: f32,
    seconds: f32,
    summer: f32,
    to_sun: Vec3,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct EmberMaterial {
    #[uniform(0)]
    embers: Embers,
}

impl Material for EmberMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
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
        // The same roof and branches that break up the shafts shade the dust motes.
        demo_kit::rays::read_traced_scene(descriptor);
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// Numbers from 0 to 1 that look random and are the same each run.
struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }
}

fn spawn_embers(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut embers: ResMut<Assets<EmberMaterial>>,
) {
    let mut dice = Dice(516);
    let mut starts = Vec::new();
    let mut corners = Vec::new();
    let mut indices = Vec::new();
    // Send a centre and four UV corners for each particle once. The vertex shader
    // expands the square to face the camera and computes its path from time. No
    // particle positions have to travel from CPU to GPU on subsequent frames.
    // Reserve a quad per drip cell over the flooded tracks. Negative y
    // distinguishes these cell addresses from the normalized ember heights.
    for i in 0..EMBERS + 104 {
        let start = [
            dice.roll() * 21.0 - 10.5,
            dice.roll(),
            dice.roll() * 122.0 - 59.0,
        ];
        let start = if i < EMBERS {
            start
        } else {
            let index = i - EMBERS;
            let x = if index < 52 { 3.0 } else { -3.0 };
            [x, -1.0, (index % 52) as f32 - 26.0]
        };
        starts.extend([start; 4]);
        corners.extend([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        let first = i * 4;
        indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
    }
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, starts)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_indices(Indices::U32(indices));
    commands.spawn((
        Name::new("Embers"),
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(embers.add(EmberMaterial {
            embers: Embers::default(),
        })),
        NoFrustumCulling,
    ));
}

fn stir(live: Res<Live>, hole: Res<Hole>, mut embers: ResMut<Assets<EmberMaterial>>) {
    for (_, material) in embers.iter_mut() {
        material.embers = Embers {
            opened: hole.opened,
            closed: hole.closed,
            night: hole.night,
            seconds: hole.opened.max(0.0),
            summer: live.0.age() * (1.0 - hole.night),
            to_sun: crate::sky::direction_to_sun(),
        };
    }
}

fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// What a piece is, which says how the air carries it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stuff {
    Ticket,
    Receipt,
    Page,
    Leaf,
}

impl Stuff {
    /// How quickly it takes the speed of the air, per second, and how hard it sinks through it, in
    /// m/s². Their ratio is how fast it falls in still air: about a metre a second for a page.
    fn drag_and_sink(self) -> (f32, f32) {
        match self {
            Self::Ticket => (3.0, 4.2),
            Self::Receipt => (3.4, 3.2),
            Self::Page => (2.2, 2.2),
            Self::Leaf => (3.0, 3.6),
        }
    }

    /// How far it swings from side to side as it falls.
    fn flutter(self) -> f32 {
        match self {
            Self::Page => 1.3,
            Self::Receipt => 1.0,
            _ => 0.7,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    /// Unseen where it waits: in a bin, in the paper, in a crown.
    Home,
    Flying,
    Lying,
}

/// One piece of litter or leaf.
#[derive(Component, Clone)]
struct Piece {
    stuff: Stuff,
    /// Where it waits, once known: a crown's leaves are found as the trees load.
    home: Option<Vec3>,
    /// Which way the wind first takes it out of where it waits.
    out: Vec3,
    /// Seconds into the opening when the wind reaches it.
    release: f32,
    /// How high it climbs in the wind.
    reach: f32,
    seed: f32,
    size: Vec3,
    at: Vec3,
    velocity: Vec3,
    turn: Quat,
    spin: Vec3,
    state: State,
    /// Seconds since it was released: a page opens out from its fold over the first moments.
    aloft: f32,
}

impl Piece {
    fn new(stuff: Stuff, size: Vec3, dice: &mut Dice) -> Self {
        Self {
            stuff,
            home: None,
            out: Vec3::Y,
            release: 0.0,
            reach: 2.0,
            seed: dice.roll(),
            size,
            at: Vec3::ZERO,
            velocity: Vec3::ZERO,
            turn: Quat::IDENTITY,
            spin: Vec3::new(
                dice.between(-6.0, 6.0),
                dice.between(-3.0, 3.0),
                dice.between(-6.0, 6.0),
            ),
            state: State::Home,
            aloft: 0.0,
        }
    }
}

/// The air the hole stirs, at one moment.
struct Wind {
    /// From 0 in still air to 1 while the hole is open.
    gust: f32,
    /// Where the air is drawn in toward and swirls round: out from the walker under the hole.
    centre: Vec3,
    /// Seconds into the opening, which drive the swirl.
    clock: f32,
}

impl Wind {
    fn air(&self, piece: &Piece) -> Vec3 {
        let p = piece.at;
        let t = self.clock;
        let s = piece.seed * TAU;
        let swirl = Vec3::new(
            (p.z * 0.37 + t * 1.1 + s).sin() + 0.5 * (p.y * 0.9 + t * 1.7).sin(),
            0.5 * (p.x * 0.8 + t * 1.3 + s * 2.0).sin(),
            (p.x * 0.41 + t * 0.9 + s).cos() + 0.5 * (p.y * 1.1 - t * 1.4).cos(),
        );
        // Drawn in toward the foot of the hole, faster from farther, and round it.
        let from = Vec3::new(self.centre.x - p.x, 0.0, self.centre.z - p.z);
        let inflow = from.normalize_or_zero() * (from.length() * 0.16).min(3.2);
        let around = Vec3::new(-from.z, 0.0, from.x).normalize_or_zero();
        let lift = 2.4 * (1.0 - smoothstep(piece.reach - 0.6, piece.reach + 0.6, p.y)) - 0.6;
        let stirred = swirl * 1.6 + inflow + around * 1.1 + Vec3::Y * lift;
        // In still air a falling sheet swings from side to side.
        let sway =
            Vec3::new((t * 2.7 + s * 3.0).sin(), 0.0, (t * 2.1 + s).cos()) * piece.stuff.flutter();
        stirred * self.gust + sway * (1.0 - self.gust)
    }
}

/// The height of the ground under a point.
fn ground(at: Vec3) -> f32 {
    if at.x.abs() < PLATFORM.x && at.z.abs() < PLATFORM.y {
        0.0
    } else if at.x.abs() < BALLAST.0 {
        BALLAST.1
    } else {
        STREET
    }
}

/// Moves a piece through the air for `step` seconds.
fn carry(piece: &mut Piece, wind: &Wind, step: f32) {
    let (drag, sink) = piece.stuff.drag_and_sink();
    let air = wind.air(piece);
    piece.velocity += ((air - piece.velocity) * drag - Vec3::Y * sink) * step;
    piece.at += piece.velocity * step;
    piece.aloft += step;
    // It tumbles faster the faster it goes.
    let pace = 0.25 + 0.75 * (piece.velocity.length() / 2.0).min(1.0);
    piece.turn = (piece.turn * Quat::from_scaled_axis(piece.spin * pace * step)).normalize();
    let floor = ground(piece.at) + 0.003 + piece.seed * 0.004;
    if piece.at.y < floor {
        piece.at.y = floor;
        if wind.gust < 0.15 {
            // Comes to rest flat, whichever face up, turned as it fell.
            let (yaw, ..) = piece.turn.to_euler(EulerRot::YXZ);
            let face = if piece.seed > 0.5 {
                -FRAC_PI_2
            } else {
                FRAC_PI_2
            };
            piece.turn = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(face);
            piece.velocity = Vec3::ZERO;
            piece.state = State::Lying;
        } else {
            // Skids along the ground in the wind.
            piece.velocity.y = piece.velocity.y.max(0.0);
            piece.velocity *= 1.0 - (4.0 * step).min(1.0);
        }
    }
}

/// The ticket and its kin are cards printed on both faces: the front from the top half of the
/// picture, the back from the bottom half. A leaf shows the same picture on both faces.
fn card(front: Rect, back: Rect) -> Mesh {
    let corners = [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]];
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    for (face, normal) in [(front, 1.0), (back, -1.0)] {
        for [x, y] in corners {
            positions.push([x, y, 0.0]);
            normals.push([0.0, 0.0, normal]);
            uvs.push([
                face.min.x + (x + 0.5) * face.width(),
                face.min.y + (0.5 - y) * face.height(),
            ]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3, 4, 6, 5, 4, 7, 6]))
}

fn halves() -> (Rect, Rect) {
    (Rect::new(0.0, 0.0, 1.0, 0.5), Rect::new(0.0, 0.5, 1.0, 1.0))
}

/// What is spawned for one year, so that it is hidden with that year.
#[derive(Component)]
struct Litter;

fn spawn_litter(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut paper = |path: &'static str| {
        materials.add(StandardMaterial {
            base_color_texture: Some(assets.load(path)),
            perceptual_roughness: 0.85,
            reflectance: 0.3,
            ..default()
        })
    };
    let ticket_look = paper("koenji/ticket.png");
    let receipt_look = paper("koenji/receipt.png");
    let page_look = paper("koenji/newsprint.png");
    let leaf_look = materials.add(StandardMaterial {
        base_color_texture: Some(assets.load("koenji/leaf.png")),
        alpha_mode: AlphaMode::Mask(0.5),
        perceptual_roughness: 0.7,
        reflectance: 0.3,
        ..default()
    });
    let (front, back) = halves();
    let paper_card = meshes.add(card(front, back));
    let leaf_cards: Vec<Handle<Mesh>> = (0..4)
        .map(|i| {
            let corner = Vec2::new((i % 2) as f32, (i / 2) as f32) * 0.5;
            let cell = Rect::from_corners(corner, corner + 0.5);
            meshes.add(card(cell, cell))
        })
        .collect();

    let mut dice = Dice(172_446);
    for (era, leaves) in [(Era::Now, LEAVES[0]), (Era::Ruins, LEAVES[1])] {
        let root = commands
            .spawn((
                era,
                Litter,
                Transform::default(),
                Visibility::default(),
                Name::new("Litter"),
            ))
            .id();
        let mut place = |piece: Piece, mesh: Handle<Mesh>, look: Handle<StandardMaterial>| {
            commands.spawn((
                piece,
                Mesh3d(mesh),
                MeshMaterial3d(look),
                // At no size until the wind takes it, so that its pipeline is built under the
                // loading cover.
                Transform::from_scale(Vec3::ZERO),
                ChildOf(root),
            ));
        };
        if era == Era::Now {
            for (side, z) in BINS {
                for i in 0..TICKETS_PER_BIN + RECEIPTS_PER_BIN {
                    let is_ticket = i < TICKETS_PER_BIN;
                    let (stuff, size) = if is_ticket {
                        (Stuff::Ticket, Vec3::new(0.12, 0.06, 1.0))
                    } else {
                        (Stuff::Receipt, Vec3::new(0.06, 0.16, 1.0))
                    };
                    let mut piece = Piece::new(stuff, size, &mut dice);
                    // Just inside one of its two mouths, out of sight.
                    let mouth = if i % 2 == 0 { 0.141 } else { -0.141 };
                    piece.home = Some(Vec3::new(side * 0.42, 0.88, z - mouth * side));
                    piece.out = Vec3::new(side * 1.6, 0.9, 0.0);
                    // A bin empties over several seconds, not all at once.
                    piece.release = dice.between(1.0, 6.5);
                    piece.reach = dice.between(1.0, 6.0);
                    let look = if is_ticket {
                        ticket_look.clone()
                    } else {
                        receipt_look.clone()
                    };
                    place(piece, paper_card.clone(), look);
                }
            }
            for _ in 0..PAGES {
                let mut piece = Piece::new(Stuff::Page, Vec3::new(0.33, 0.44, 1.0), &mut dice);
                piece.home = Some(NEWSPAPER);
                piece.out = Vec3::new(dice.between(-0.6, 0.6), 1.2, dice.between(-0.6, 0.6));
                piece.release = dice.between(0.9, 3.5);
                piece.reach = dice.between(1.5, 5.5);
                piece.turn = Quat::from_rotation_x(-FRAC_PI_2);
                place(piece, paper_card.clone(), page_look.clone());
            }
        }
        for i in 0..leaves {
            let piece = Piece::new(Stuff::Leaf, Vec3::new(0.09, 0.09, 1.0), &mut dice);
            place(
                piece,
                leaf_cards[i as usize % leaf_cards.len()].clone(),
                leaf_look.clone(),
            );
        }
    }
}

/// Finds where the leaves wait as the trees load: among the leaves of the street trees in 2026,
/// and of the crowns over the ruins in 2126, within reach of the platform.
fn gather(
    loaded: Query<(Entity, &GltfMaterialName, &Mesh3d, &GlobalTransform), Added<GltfMaterialName>>,
    eras: Query<&Era>,
    parents: Query<&ChildOf>,
    meshes: Res<Assets<Mesh>>,
    mut pieces: Query<(&mut Piece, &ChildOf)>,
    roots: Query<&Era, With<Litter>>,
    mut crowns: Local<[Vec<Vec3>; 2]>,
) {
    let mut found = false;
    for (entity, name, mesh, place) in &loaded {
        let Some(era) = era_of(entity, &eras, &parents) else {
            continue;
        };
        let is_crown = match era {
            Era::Now => name.0 == "foliage",
            Era::Ruins => matches!(name.0.as_str(), "cards" | "groundcover"),
        };
        let Some(points) = is_crown
            .then(|| meshes.get(&mesh.0))
            .flatten()
            .and_then(|mesh| mesh.attribute(Mesh::ATTRIBUTE_POSITION))
            .and_then(|points| points.as_float3())
        else {
            continue;
        };
        let lowest = if era == Era::Now { STREET + 3.5 } else { 2.0 };
        crowns[era.age() as usize].extend(
            points
                .iter()
                .step_by(97)
                .map(|&point| place.transform_point(Vec3::from(point)))
                .filter(|p| p.z.abs() < CROWN_REACH && p.x.abs() < 30.0 && p.y > lowest),
        );
        found = true;
    }
    if !found {
        return;
    }
    let mut dice = Dice(9_721);
    for (mut piece, root) in &mut pieces {
        let Ok(era) = roots.get(root.parent()) else {
            continue;
        };
        let points = &crowns[era.age() as usize];
        if piece.stuff != Stuff::Leaf || piece.state != State::Home || points.is_empty() {
            continue;
        }
        let home = points[(dice.roll() * points.len() as f32) as usize % points.len()];
        piece.home = Some(home);
        piece.out = Vec3::new(-home.x.signum() * 1.2, 0.6, 0.0);
        // Leaves near the walker's end of town go first; the wind takes them over seconds.
        piece.release = dice.between(0.8, 5.0);
        piece.reach = home.y.max(0.5) + dice.between(-1.0, 3.0);
    }
}

/// A restart puts everything back where it waits.
fn restart(mut travel: MessageReader<Travel>, mut pieces: Query<(&mut Piece, &mut Transform)>) {
    if !travel.read().any(|travel| *travel == Travel::Restart) {
        return;
    }
    for (mut piece, mut place) in &mut pieces {
        piece.state = State::Home;
        piece.velocity = Vec3::ZERO;
        place.scale = Vec3::ZERO;
    }
}

/// Moves every piece of the live year through the air the hole stirs.
fn blow(
    time: Res<Time>,
    hole: Res<Hole>,
    event: Res<Event>,
    live: Res<Live>,
    eye: Single<&GlobalTransform, With<Camera3d>>,
    roots: Query<&Era, With<Litter>>,
    mut pieces: Query<(&mut Piece, &mut Transform, &ChildOf)>,
) {
    let step = time.delta_secs().min(0.05);
    if step <= 0.0 {
        return;
    }
    let is_open = hole.opened >= 0.0 && event.is_seen(*live);
    let gust = if is_open {
        let fading = if hole.closed >= 0.0 {
            1.0 - smoothstep(0.0, COLLAPSE, hole.closed)
        } else {
            1.0
        };
        smoothstep(0.5, 2.3, hole.opened) * fading
    } else {
        0.0
    };
    let eye = eye.translation();
    let under = Vec3::new(hole.toward.x, 0.0, hole.toward.z).normalize_or_zero();
    let wind = Wind {
        gust,
        centre: Vec3::new(eye.x, 0.0, hole.origin) + under * VORTEX,
        clock: hole.opened.max(0.0),
    };
    for (mut piece, mut place, root) in &mut pieces {
        if roots.get(root.parent()).ok() != Some(&live.0) {
            continue;
        }
        match piece.state {
            State::Home | State::Lying => {
                let is_due = is_open && gust > 0.3 && hole.opened >= piece.release;
                if let (true, Some(home)) = (is_due, piece.home) {
                    if piece.state == State::Home {
                        piece.at = home;
                        piece.velocity = piece.out;
                        piece.aloft = 0.0;
                    } else {
                        piece.velocity = Vec3::Y * 1.5;
                        piece.aloft = 1.0;
                    }
                    piece.state = State::Flying;
                }
            }
            State::Flying => carry(&mut piece, &wind, step),
        }
        if piece.state == State::Home {
            continue;
        }
        // A page opens out from its fold; nothing is drawn right against the eye.
        let unfold = if piece.stuff == Stuff::Page {
            Vec3::new(
                0.5 + 0.5 * smoothstep(0.0, 0.5, piece.aloft),
                0.5 + 0.5 * smoothstep(0.0, 0.3, piece.aloft),
                1.0,
            )
        } else {
            Vec3::ONE
        };
        let near = smoothstep(0.08, 0.3, piece.at.distance(eye));
        *place = Transform {
            translation: piece.at,
            rotation: piece.turn,
            scale: piece.size * unfold * near,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(stuff: Stuff) -> Piece {
        let mut piece = Piece::new(stuff, Vec3::ONE, &mut Dice(3));
        piece.at = Vec3::new(1.0, 0.9, 0.0);
        piece.state = State::Flying;
        piece
    }

    #[test]
    fn the_wind_lifts_a_page_and_it_comes_down_to_lie_on_the_platform() {
        let mut page = piece(Stuff::Page);
        page.reach = 4.0;
        let mut wind = Wind {
            gust: 1.0,
            centre: Vec3::ZERO,
            clock: 0.0,
        };
        let mut highest: f32 = 0.0;
        for _ in 0..600 {
            wind.clock += 1.0 / 60.0;
            carry(&mut page, &wind, 1.0 / 60.0);
            highest = highest.max(page.at.y);
        }
        assert!(highest > 2.0, "lifted to {highest}");
        assert!(page.at.y < 7.0, "and held near its reach");
        wind.gust = 0.0;
        for _ in 0..1_200 {
            if page.state == State::Lying {
                break;
            }
            carry(&mut page, &wind, 1.0 / 60.0);
        }
        assert_eq!(page.state, State::Lying);
        assert!((page.at.y - ground(page.at)).abs() < 0.01);
        assert!((page.turn * Vec3::Z).y.abs() > 0.99, "lying flat");
    }

    #[test]
    fn paper_falls_about_a_metre_a_second_in_still_air() {
        for stuff in [Stuff::Page, Stuff::Ticket, Stuff::Receipt, Stuff::Leaf] {
            let (drag, sink) = stuff.drag_and_sink();
            assert!((0.8..1.5).contains(&(sink / drag)), "{stuff:?}");
        }
    }

    #[test]
    fn the_ground_is_the_platform_the_ballast_or_the_street() {
        assert_eq!(ground(Vec3::new(1.0, 0.0, 10.0)), 0.0);
        assert_eq!(ground(Vec3::new(6.0, 0.0, 10.0)), BALLAST.1);
        assert_eq!(ground(Vec3::new(18.0, 0.0, 10.0)), STREET);
    }
}
