//! A braking train stirs loose scraps under the platform doors and lifts sheets from a folded
//! newspaper. Leaves come from the street trees or, in 2126, from the crowns over the ruins.
//! The tear takes most of the loose pieces. What escapes settles on the ground.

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
    hole::{Beats, COLLAPSE, Event, Hole, REVEAL, STOP},
    station::Dressing,
};

const EMBERS: u32 = 12_000;
const SHADER: &str = "embers.wesl";

/// Each side of the station has 21 door openings, spaced five metres apart.
const GATE_X: f32 = 3.9;
const GATE_SPACING: f32 = 5.0;
/// The evening paper left on a seat, from the original's `station.ts`, and the pages it comes apart
/// into.
const NEWSPAPER: Vec3 = Vec3::new(0.374, 0.458, -3.97);
const PAGES: u32 = 8;
/// Leaves torn from the street trees in 2026, and from the crowns over the ruins in 2126.
const LEAVES: [u32; 2] = [300, 420];
/// How far along the platform a crown may be for its leaves to come.
const CROWN_REACH: f32 = 55.0;

/// Beyond this distance the pieces are too small to resolve against the disc.
const CAPTURE_DISTANCE: f32 = 85.0;

/// The ground a piece comes to rest on: the platform, the ballast beside it, and the street below.
// The walkable area ends before the doors, but the deck continues underneath them.
const PLATFORM: Vec2 = Vec2::new(4.25, 54.0);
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

/// Mirrors `Embers` in assets/embers.wesl.
#[derive(ShaderType, Clone, Copy, Default)]
struct Embers {
    since_tear: f32,
    rush: f32,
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
            since_tear: hole.opened - REVEAL,
            rush: smoothstep(0.0, COLLAPSE, hole.closed),
            night: hole.night * (1.0 - smoothstep(COLLAPSE - 0.08, COLLAPSE + 0.12, hole.closed)),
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
    /// Unseen where it waits: under a door, in the paper, in a crown.
    Home,
    Flying,
    Lying,
    Taken,
}

/// One piece of litter or leaf.
#[derive(Component, Clone)]
struct Piece {
    stuff: Stuff,
    /// Where it waits, once known: a crown's leaves are found as the trees load.
    home: Option<Vec3>,
    /// Local draft before a piece clears the door, seat or crown.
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
            out: Vec3::ZERO,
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

    /// Small scraps are caught flat under the door leaves and the intervening panels.
    /// Jitter the positions along each section and stagger both sides independently.
    fn scrap(side: f32, section: i32, dice: &mut Dice) -> Self {
        let (stuff, size) = if dice.roll() < 0.65 {
            (Stuff::Ticket, Vec3::new(0.12, 0.06, 1.0))
        } else {
            (Stuff::Receipt, Vec3::new(0.06, 0.16, 1.0))
        };
        let mut piece = Self::new(stuff, size, dice);
        let z = section as f32 * GATE_SPACING * 0.5 + dice.between(-0.65, 0.65);
        piece.home = Some(Vec3::new(side * GATE_X, 0.006, z));
        piece.out = Vec3::new(
            -side * dice.between(0.9, 1.6),
            0.0,
            dice.between(-0.42, 0.65),
        );
        // Some scraps catch the first draft. Others stay pinned until the last car slows.
        piece.release = 0.25 + dice.roll().powi(2) * (STOP - 0.75);
        piece.reach = dice.between(1.05, 2.7);
        piece
    }

    fn lift_off(&mut self, home: Vec3) {
        if self.state == State::Home {
            self.at = home;
            self.turn = match self.stuff {
                Stuff::Page => Quat::from_rotation_x(-FRAC_PI_2),
                Stuff::Leaf => Quat::IDENTITY,
                _ => Quat::from_rotation_y(self.seed * TAU) * Quat::from_rotation_x(-FRAC_PI_2),
            };
        }
        self.velocity = Vec3::ZERO;
        // A page already on the ground stays unfolded on a second pass.
        self.aloft = if self.state == State::Lying && self.stuff == Stuff::Page {
            0.5
        } else {
            0.0
        };
        self.state = State::Flying;
    }
}

/// The air the hole stirs, at one moment.
struct Wind {
    /// From 0 in still air to 1 while the hole is open.
    gust: f32,
    /// The eye at the start of the event and the direction of the singularity.
    centre: Vec3,
    toward: Vec3,
    /// Seconds into the opening, which drive the swirl.
    clock: f32,
}

impl Wind {
    // Stagger the pull. A quarter of the pieces lose lift instead, close to the platform.
    fn lift(&self, piece: &Piece) -> f32 {
        if piece.seed < 0.25 {
            let drop = REVEAL + 1.0 + 16.0 * piece.seed;
            self.gust * (1.0 - smoothstep(drop, drop + 0.65, self.clock))
        } else {
            self.gust
        }
    }

    fn air(&self, piece: &Piece) -> Vec3 {
        let p = piece.at;
        let t = self.clock;
        let s = piece.seed * TAU;
        let swirl = Vec3::new(
            (p.z * 0.37 + t * 1.1 + s).sin() + 0.5 * (p.y * 0.9 + t * 1.7).sin(),
            0.5 * (p.x * 0.8 + t * 1.3 + s * 2.0).sin(),
            (p.x * 0.41 + t * 0.9 + s).cos() + 0.5 * (p.y * 1.1 - t * 1.4).cos(),
        );
        // Spiral into the walker's field of view at shoulder height before the sky opens.
        let drift = smoothstep(STOP - 0.5, REVEAL, t);
        let target = self.centre + Vec3::new(1.8 * drift, 0.0, -3.8);
        let from = (target - p) * Vec3::new(1.0, 0.0, 1.0);
        let inflow = (from * 0.58).clamp_length_max(6.5);
        let around = Vec3::new(-from.z, 0.0, from.x).normalize_or_zero();
        let (drag, sink) = piece.stuff.drag_and_sink();
        let lift = sink / drag + ((piece.reach - p.y) * 1.45).clamp(-2.5, 2.5);
        let mut stirred = swirl * 1.1 + inflow + around * 0.92 + Vec3::Y * lift;
        // The draft reaches each piece locally. It slides flat first, then catches an
        // edge and lifts. Only loose paper responds to the stronger cross-platform wind.
        if piece.aloft < 2.0 && t < REVEAL {
            let local = match piece.stuff {
                Stuff::Ticket | Stuff::Receipt => {
                    let rise = smoothstep(0.41, 0.85 + piece.seed * 0.38, piece.aloft);
                    piece.out + Vec3::Y * (sink / drag + rise * 1.95)
                }
                Stuff::Page => piece.out + Vec3::Y * (sink / drag + 0.9),
                Stuff::Leaf => piece.out + Vec3::Y * (sink / drag),
            };
            let free = if piece.stuff == Stuff::Page {
                smoothstep(0.38, 1.20, piece.aloft)
            } else {
                smoothstep(0.85, 1.95, piece.aloft)
            };
            stirred = local.lerp(stirred, free);
        }
        if piece.seed >= 0.25 && t >= REVEAL {
            // Accelerate along the sightline. Pull the transverse offset inward so even
            // leaves coming from the street converge on the centre of the disc.
            let age = (t - REVEAL - (piece.seed - 0.25) * 3.4).max(0.0);
            let offset = p - self.centre;
            let off_axis = offset - self.toward * offset.dot(self.toward);
            let speed = (3.0 + age * age * 3.2).min(48.0);
            let pull = self.toward * speed - (off_axis * 1.45).clamp_length_max(22.0)
                + self.toward.cross(off_axis) * 0.65
                + Vec3::Y * (sink / drag);
            stirred = stirred.lerp(pull, smoothstep(0.0, 0.65, age));
        }
        // In still air a falling sheet swings from side to side.
        let sway =
            Vec3::new((t * 2.7 + s * 3.0).sin(), 0.0, (t * 2.1 + s).cos()) * piece.stuff.flutter();
        let gust = self.lift(piece);
        stirred * gust + sway * (1.0 - gust)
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
    if wind.clock >= REVEAL && (piece.at - wind.centre).dot(wind.toward) >= CAPTURE_DISTANCE {
        piece.state = State::Taken;
        return;
    }
    // It tumbles faster the faster it goes.
    let clearance = (piece.at.y - ground(piece.at)).max(0.0);
    let loose = smoothstep(0.01, 0.16, clearance) * smoothstep(0.0, 0.65, piece.aloft);
    let pace = loose * (0.25 + 0.75 * (piece.velocity.length() / 2.0).min(1.0));
    piece.turn = (piece.turn * Quat::from_scaled_axis(piece.spin * pace * step)).normalize();
    let floor = ground(piece.at) + 0.003 + piece.seed * 0.004;
    if piece.at.y < floor {
        piece.at.y = floor;
        if wind.lift(piece) < 0.15 {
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
    let ticket_look = paper("ticket.png");
    let receipt_look = paper("receipt.png");
    let page_look = paper("newsprint.png");
    let leaf_look = materials.add(StandardMaterial {
        base_color_texture: Some(assets.load("leaf.png")),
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
            for side in [-1.0, 1.0] {
                for section in -20..=20 {
                    let piece = Piece::scrap(side, section, &mut dice);
                    let look = if piece.stuff == Stuff::Ticket {
                        ticket_look.clone()
                    } else {
                        receipt_look.clone()
                    };
                    place(piece, paper_card.clone(), look);
                }
            }
            for i in 0..PAGES {
                let mut piece = Piece::new(Stuff::Page, Vec3::new(0.33, 0.44, 1.0), &mut dice);
                piece.home = Some(NEWSPAPER);
                piece.out = Vec3::new(dice.between(0.65, 1.3), 0.0, dice.between(0.35, 1.45));
                piece.release = 0.20 + i as f32 * 0.43 + dice.between(0.0, 0.18);
                piece.reach = dice.between(1.25, 2.6);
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
        piece.release = dice.between(0.15, STOP + 0.6);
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
            1.0 - smoothstep(COLLAPSE - 0.18, COLLAPSE, hole.closed)
        } else {
            1.0
        };
        smoothstep(0.0, 0.55, hole.opened) * fading
    } else {
        0.0
    };
    let eye = eye.translation();

    let wind = Wind {
        gust,
        centre: Vec3::new(eye.x, eye.y, hole.origin),
        toward: hole.toward,
        clock: hole.opened.max(0.0),
    };
    for (mut piece, mut place, root) in &mut pieces {
        if roots.get(root.parent()).ok() != Some(&live.0) {
            continue;
        }
        match piece.state {
            State::Taken => continue,
            State::Home | State::Lying => {
                let is_due = is_open && wind.lift(&piece) > 0.3 && hole.opened >= piece.release;
                if let (true, Some(home)) = (is_due, piece.home) {
                    piece.lift_off(home);
                }
            }
            State::Flying => carry(&mut piece, &wind, step),
        }
        if piece.state == State::Taken {
            place.scale = Vec3::ZERO;
            continue;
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
    fn scraps_slide_clear_of_both_door_lines_before_lifting() {
        let mut dice = Dice(172_446);
        let mut wind = Wind {
            gust: 1.0,
            centre: Vec3::new(2.36, 1.56, 10.26),
            toward: Hole::default().toward,
            clock: 0.0,
        };
        for side in [-1.0, 1.0] {
            for section in -20..=20 {
                let mut scrap = Piece::scrap(side, section, &mut dice);
                let home = scrap.home.unwrap();
                assert_eq!(home.x.abs(), GATE_X);
                assert_eq!(ground(home), 0.0);
                scrap.lift_off(home);
                assert_eq!(scrap.velocity, Vec3::ZERO);
                for frame in 0..90 {
                    wind.clock = scrap.release + frame as f32 / 60.0;
                    carry(&mut scrap, &wind, 1.0 / 60.0);
                    if frame < 24 {
                        assert!(scrap.at.y < 0.01);
                        assert!((scrap.turn * Vec3::Z).y > 0.99);
                    }
                    if scrap.at.y > 0.04 {
                        assert!(scrap.at.x.abs() < GATE_X - 0.24);
                    }
                }
                assert!(scrap.at.y > 0.2);
            }
        }
    }

    #[test]
    fn the_wind_lifts_a_page_and_it_comes_down_to_lie_on_the_platform() {
        let mut page = piece(Stuff::Page);
        page.reach = 4.0;
        let mut wind = Wind {
            gust: 1.0,
            centre: Vec3::new(0.0, 0.0, 3.0),
            toward: Vec3::NEG_Z,
            clock: 0.0,
        };
        let mut highest: f32 = 0.0;
        for _ in 0..300 {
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
    fn the_tear_takes_some_pages_and_leaves_others_on_the_ground() {
        for (seed, expected) in [(0.1, State::Lying), (0.55, State::Taken)] {
            let mut page = piece(Stuff::Page);
            page.seed = seed;
            let mut wind = Wind {
                gust: 1.0,
                centre: Vec3::new(1.0, 1.56, 3.0),
                toward: Hole::default().toward,
                clock: 0.0,
            };
            for frame in 0..840 {
                wind.clock = frame as f32 / 60.0;
                carry(&mut page, &wind, 1.0 / 60.0);
                if wind.clock < REVEAL {
                    assert_eq!(page.state, State::Flying);
                    assert!(page.at.distance(wind.centre) < 7.0);
                }
                if page.state != State::Flying {
                    break;
                }
            }
            assert_eq!(page.state, expected);
        }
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
