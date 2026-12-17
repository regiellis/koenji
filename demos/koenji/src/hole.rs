//! The black hole that takes the sun's place. It is followed ray by ray in assets/hole.wesl,
//! painted into the sky that lights the station, and stands in for the sun as its light.

use bevy::{
    anti_alias::dlss::{Dlss, DlssRayReconstructionFeature},
    camera::visibility::NoFrustumCulling,
    core_pipeline::schedule::camera_driver,
    light::SunDisk,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::{
        RenderApp, RenderStartup,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{
                sampler, texture_2d_array, texture_cube, texture_storage_2d_array, uniform_buffer,
            },
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderGraph, RenderQueue},
        texture::GpuImage,
    },
    shader::ShaderRef,
    solari::prelude::SolariLighting,
};
use demo_kit::{compute::Kernels, panel::asked};

use crate::{
    cover::Loading,
    era::{Era, Live, Travel, Turning, Year},
    sky::{self, Sky},
    station::Timetable,
};

/// The train slows from line speed to rest. All opening beats use the start of braking as zero.
pub const STOP: f32 = 3.6;
const RIPPLE: f32 = STOP + 1.55;
const IGNITE: f32 = STOP + 2.05;
pub const REVEAL: f32 = STOP + 3.05;
const CLOSES: f32 = REVEAL + 6.0;
/// The collapse sound winds up for 1.31 seconds. Only its last fraction closes the horizon.
pub const COLLAPSE: f32 = 1.31;
const CROSSES: f32 = COLLAPSE + 1.2;
/// Hold the dark, quiet platform until the crossing has taken its still.
pub const RESTORE: f32 = CROSSES + 0.2;
const OPENED: f32 = REVEAL + 4.0;
const CLOSED: f32 = RESTORE + 2.0;
const FORGET: [f32; 3] = [STOP + 0.95, STOP + 1.15, STOP + 1.35];
const FORGET_CLOSING: [f32; 3] = [RESTORE + 0.14, RESTORE + 0.44, RESTORE + 0.74];
/// What the disc sheds on the station, in lux square on. A disc this bright would light far less;
/// this is enough to see by.
const DISC_LUX: f32 = 2_000.0;
const DISC_COLOUR: Vec3 = Vec3::new(1.0, 0.43, 0.14);
/// Width in radians of the light that stands for the disc. The bright part of it is about this wide.
const DISC_WIDTH: f32 = 0.16;
/// Stops the eye opens by in the dark.
const ADAPTATION: f32 = 2.3;
/// Seconds the eye takes to open up once the hole gives it light.
const ADAPTING: f32 = 2.5;

pub struct HolePlugin;

impl Plugin for HolePlugin {
    fn build(&self, app: &mut App) {
        // `opening` runs the actual train approach. Only `hole` skips straight to the open sky.
        let is_open = asked("hole");
        let opening = is_open.then_some(OPENED);
        // The original comes once a walk, and not to a walk that starts in 2126.
        let has_come = opening.is_some() || asked("2126");
        app.add_plugins((
            MaterialPlugin::<Firmament>::default(),
            ExtractResourcePlugin::<Hole>::default(),
            ExtractResourcePlugin::<Sky>::default(),
        ))
        .insert_resource(Event {
            opening,
            closing: None,
            over: Era::live(),
            has_come,
            is_manual: is_open,
        })
        .init_resource::<Hole>()
        .init_resource::<Daylight>()
        .add_systems(
            Update,
            (
                (toggle, arrive, follow_year, advance.in_set(Beats), relight)
                    .chain()
                    .after(Turning),
                spawn_firmament.run_if(resource_added::<Sky>),
                show.after(advance).run_if(resource_exists::<Sky>),
            ),
        );
        app.sub_app_mut(RenderApp)
            .add_systems(RenderStartup, queue_painter)
            .add_systems(
                RenderGraph,
                paint.run_if(resource_exists::<Sky>).before(camera_driver),
            );
    }
}

/// Where the event's clocks move on. Whatever follows it reads this frame's `Hole`.
#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Beats;

/// Seconds since the hole was called, and since it was sent away until all of that has played.
/// Neither on an ordinary evening.
///
/// As in the original, it comes once a walk, by itself: the train sets it off as it passes the
/// walker. After the collapse the walk crosses to 2126. H calls it or sends it away
/// by hand, and T crosses at any time; either way it no longer closes or crosses by itself.
#[derive(Resource)]
pub struct Event {
    opening: Option<f32>,
    closing: Option<f32>,
    /// The year it came over. It is not seen from the other.
    over: Era,
    /// Whether it has come this walk, or been forgone by crossing before it came.
    has_come: bool,
    /// Whether the walker has taken charge of it with H or T.
    is_manual: bool,
}

impl Event {
    /// Calls the hole on an ordinary evening, or sends it away. Once it is going, it goes.
    pub fn toggle(&mut self) {
        self.has_come = true;
        self.is_manual = true;
        match (self.opening, self.closing) {
            (None, _) => {
                self.opening = Some(0.0);
                self.over = Era::live();
            }
            (Some(_), None) => self.closing = Some(0.0),
            (Some(_), Some(_)) => {}
        }
    }

    /// Whether the walker has taken charge of it, so that nothing happens by itself.
    pub fn is_manual(&self) -> bool {
        self.is_manual
    }

    /// Whether it can be seen from the year that is live: it cannot from the other.
    pub fn is_seen(&self, live: Live) -> bool {
        live.0 == self.over
    }
}

/// Mirrors `Hole` in assets/hole.wesl.
#[derive(Resource, ExtractResource, ShaderType, Clone, Copy, PartialEq)]
#[extract_app(RenderApp)]
pub struct Hole {
    pub toward: Vec3,
    pub size: f32,
    axis: Vec3,
    seconds: f32,
    pub night: f32,
    /// Seconds since it was called and since it was sent away, or -1.
    pub opened: f32,
    pub closed: f32,
    /// How far along the platform the walker stood when it was called. The power fails outward
    /// from there.
    pub origin: f32,
    /// Shared by the visible sky and the reflected sky. Negative wave age means no wave.
    wave_age: f32,
    wave_strength: f32,
    ignition: f32,
    flare: f32,
}

impl Default for Hole {
    fn default() -> Self {
        // Offset the evening disc to clear the overhead line mast at the start of the walk.
        let mut toward = (sky::direction_to_sun() + Vec3::Y * 0.06).normalize();
        if !crate::is_ruined() {
            toward = Quat::from_rotation_y(-0.24) * toward;
        }
        // The disc is seen from just above its edge, rising to the right as the original's does.
        let right = toward.cross(Vec3::Y).normalize();
        let up = right.cross(toward);
        let rolled = up * 0.3_f32.cos() - right * 0.3_f32.sin();
        Self {
            toward,
            size: 0.0,
            axis: rolled * 0.11_f32.cos() - toward * 0.11_f32.sin(),
            seconds: 0.0,
            night: 0.0,
            opened: -1.0,
            closed: -1.0,
            origin: 0.0,
            wave_age: -1.0,
            wave_strength: 0.0,
            ignition: 0.0,
            flare: 0.0,
        }
    }
}

impl Hole {
    /// How much of the haze is left. A light this wide would fill it with glow, and the shadow has to
    /// be the darkest thing in the sky.
    pub fn haze(&self) -> f32 {
        1.0 - 0.99 * self.night
    }

    /// Stops to take off the camera's exposure value. The eye only opens up once there is light to
    /// see by: until the hole tears open, the station goes dark.
    pub fn adaptation(&self) -> f32 {
        let opening = if self.opened >= 0.0 {
            smoothstep(REVEAL, REVEAL + ADAPTING, self.opened)
        } else {
            0.0
        };
        ADAPTATION * self.night * opening
    }

    /// How dark it is with nothing yet to see by: from the sun going until the eye has adapted to
    /// the hole's light.
    pub fn darkness(&self) -> f32 {
        self.night - self.adaptation() / ADAPTATION
    }

    /// Seconds since a beat of the opening, or of the closing, and never before it.
    fn after(clock: f32, beat: f32) -> Option<f32> {
        (clock >= beat).then_some(clock - beat)
    }

    /// How hard the ground is shaking: the first jolt, the tear, and the collapse, each dying away.
    pub fn tremor(&self) -> f32 {
        let jolt = |since: Option<f32>| since.map_or(0.0, |u| (-4.1 * u).exp() * (22.0 * u).sin());
        0.46 * jolt(Self::after(self.opened, STOP))
            + 0.18 * jolt(Self::after(self.opened, RIPPLE))
            + 1.1 * jolt(Self::after(self.opened, REVEAL))
            + 1.26 * jolt(Self::after(self.closed, COLLAPSE))
    }

    pub fn wave(&self) -> (f32, f32) {
        (self.wave_age, self.wave_strength)
    }

    pub fn surge(&self) -> f32 {
        self.flare
    }

    /// A near-constant deceleration, softened as the brakes engage and release.
    /// Symmetry puts the stopping distance at exactly half line speed times STOP.
    pub fn brakes(&self) -> f32 {
        if self.opened < 0.0 {
            return 1.0;
        }
        let t = (self.opened / STOP).min(1.0);
        let speed = 1.0 - (0.65 * t + 0.35 * smoothstep(0.0, 1.0, t));
        speed.max(smoothstep(RESTORE, CLOSED, self.closed))
    }

    /// Seconds the failing power takes to reach a place `along` the platform.
    pub fn delay(&self, along: f32) -> f32 {
        ((along - self.origin).abs() * 0.021).min(0.61)
    }

    /// How far the power has gone, at a place `along` the platform: 0 is on. It fails outward from
    /// where the walker stood, and comes back as the hole collapses.
    pub fn outage(&self, along: f32) -> f32 {
        if self.opened < 0.0 {
            return 0.0;
        }
        let delay = self.delay(along);
        let back = if self.closed >= 0.0 {
            smoothstep(RESTORE + 0.28, RESTORE + 0.38, self.closed - delay * 0.78)
        } else {
            0.0
        };
        smoothstep(0.52, 0.596, self.opened - STOP - delay) * (1.0 - back)
    }
}

/// The one strong light outdoors, whichever it is now.
#[derive(Resource, Clone, Copy, PartialEq)]
pub struct Daylight {
    pub toward: Vec3,
    /// Square-on light in units of `sky::luminance()`.
    pub strength: Vec3,
}

impl Default for Daylight {
    fn default() -> Self {
        Self {
            toward: sky::direction_to_sun(),
            strength: sky::sunlight(),
        }
    }
}

fn toggle(
    keys: Res<ButtonInput<KeyCode>>,
    mut travel: MessageReader<Travel>,
    mut event: ResMut<Event>,
    mut hole: ResMut<Hole>,
) {
    if keys.just_pressed(KeyCode::KeyH) {
        event.toggle();
    }
    for travel in travel.read() {
        match travel {
            // Crossing before it comes forgoes it, as in the original.
            Travel::Cross => {
                event.has_come = true;
                event.is_manual = true;
            }
            // A restart is an ordinary evening again, whatever was in the sky, and it will come.
            Travel::Restart => {
                *event = Event {
                    opening: None,
                    closing: None,
                    over: Era::Now,
                    has_come: false,
                    is_manual: false,
                };
                *hole = Hole {
                    origin: hole.origin,
                    ..default()
                };
            }
        }
    }
}

/// Start braking early enough for the nose to come to rest six metres past the walker.
fn arrive(
    timetable: Res<Timetable>,
    walker: Single<&Transform, With<Camera3d>>,
    mut event: ResMut<Event>,
) {
    if event.has_come
        || !timetable.has_run()
        || timetable.arrives_in(walker.translation.z + 6.0) > STOP * 0.5
    {
        return;
    }
    event.has_come = true;
    event.opening = Some(0.0);
    event.over = Era::live();
}

/// Hangs the hole where the live year's sun is, for the next time it comes.
fn follow_year(mut hole: ResMut<Hole>) {
    if hole.opened < 0.0 {
        let home = Hole {
            origin: hole.origin,
            ..default()
        };
        hole.set_if_neq(home);
    }
}

fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How dark it is and how large the hole, so many seconds into the opening and the closing.
fn stage(opened: f32, closed: Option<f32>) -> (f32, f32) {
    let night = smoothstep(0.47, 1.3, opened - STOP);
    let closed = closed.unwrap_or(-1.0);
    // A fast tear followed by a short, monotone deceleration. No overshoot.
    let size = 1.0 - (1.0 - ((opened - REVEAL) / 0.52).clamp(0.0, 1.0)).powi(3);
    let pinch = (1.0 + (closed - COLLAPSE) / 0.24).clamp(0.0, 1.0);
    (
        night * (1.0 - smoothstep(RESTORE, RESTORE + 0.82, closed)),
        size * (1.0 - pinch.powi(3)),
    )
}

/// Keep sky, glass, camera and lighting on one clock, including the low-energy precursor.
fn effects(opened: f32, closed: f32) -> (f32, f32, f32, f32) {
    let ignition =
        smoothstep(IGNITE, REVEAL, opened) * (1.0 - smoothstep(REVEAL, REVEAL + 0.15, opened));
    if closed >= COLLAPSE {
        let age = closed - COLLAPSE;
        return (age, 1.12, 0.0, (-9.0 * age).exp());
    }
    if opened >= REVEAL {
        let age = opened - REVEAL;
        let flare =
            (-6.5 * (age - 0.08).abs()).exp() + smoothstep(COLLAPSE - 0.42, COLLAPSE, closed);
        (age, 1.0, ignition, flare)
    } else if opened >= RIPPLE {
        (opened - RIPPLE, 0.18, ignition, 0.0)
    } else {
        (-1.0, 0.0, 0.0, 0.0)
    }
}

/// Moves a clock on by a step, held at its end, and says whether it passed one of the moments.
fn tick(clock: &mut f32, step: f32, end: f32, moments: &[f32]) -> bool {
    let before = *clock;
    *clock = (before + step).min(end);
    moments
        .iter()
        .any(|moment| (before..*clock).contains(moment))
}

#[allow(clippy::too_many_arguments)]
pub fn advance(
    time: Res<Time>,
    live: Res<Live>,
    year: Res<Year>,
    mut event: ResMut<Event>,
    mut hole: ResMut<Hole>,
    mut travel: MessageWriter<Travel>,
    walker: Single<&Transform, With<Camera3d>>,
    camera: Single<(
        Option<&mut Dlss<DlssRayReconstructionFeature>>,
        &mut SolariLighting,
    )>,
) {
    let step = time.delta_secs();
    let Event {
        opening,
        closing,
        over,
        is_manual,
        ..
    } = &mut *event;
    let mut forget = false;
    if let Some(opened) = opening {
        forget |= tick(opened, step, f32::MAX, &FORGET);
    }
    if let Some(closed) = closing {
        let before = *closed;
        forget |= tick(closed, step, CLOSED, &FORGET_CLOSING);
        if !*is_manual && before < CROSSES && *closed >= CROSSES {
            travel.write(Travel::Cross);
        }
        if *closed >= CLOSED {
            *opening = None;
            *closing = None;
        }
    }
    // Carry only the excess past CLOSES into this frame's closing clock.
    if !*is_manual
        && closing.is_none()
        && let Some(opened) = opening
        && *opened >= CLOSES
    {
        *closing = Some(*opened - CLOSES);
    }
    // Once the walk has crossed away from it, it is over.
    if opening.is_some() && live.0 != *over && !year.is_crossing() {
        *opening = None;
        *closing = None;
    }
    if forget {
        let (denoiser, mut solari) = camera.into_inner();
        if let Some(mut denoiser) = denoiser {
            denoiser.reset = true;
        }
        solari.reset = true;
    }
    let origin = if hole.opened < 0.0 {
        walker.translation.z
    } else {
        hole.origin
    };
    // The year it came over is left as a still, and the other has an ordinary sky.
    let is_seen = live.0 == *over;
    let (night, size) = opening
        .filter(|_| is_seen)
        .map_or((0.0, 0.0), |opened| stage(opened, *closing));
    let (wave_age, wave_strength, ignition, flare) = if night > 0.0 {
        effects(opening.unwrap_or(-1.0), closing.unwrap_or(-1.0))
    } else {
        (-1.0, 0.0, 0.0, 0.0)
    };
    let now = Hole {
        wave_age,
        wave_strength,
        ignition,
        flare,
        night,
        size,
        seconds: if night > 0.0 {
            time.elapsed_secs_wrapped()
        } else {
            0.0
        },
        opened: opening.unwrap_or(-1.0),
        closed: closing.unwrap_or(-1.0),
        origin,
        ..*hole
    };
    hole.set_if_neq(now);
}

fn relight(
    hole: Res<Hole>,
    live: Res<Live>,
    mut daylight: ResMut<Daylight>,
    sun: Single<(Entity, &mut DirectionalLight, &mut Transform)>,
    mut commands: Commands,
) {
    if !hole.is_changed() && !live.is_changed() {
        return;
    }
    let disc =
        DISC_COLOUR / LinearRgba::from_vec3(DISC_COLOUR).luminance() * DISC_LUX / sky::luminance();
    // They are never out together: the hole opens once the sun is gone.
    let is_hole = hole.size > 0.0 || hole.ignition > 0.0 || hole.flare > 0.001;
    let now = if is_hole {
        Daylight {
            toward: hole.toward,
            strength: disc * (hole.size * hole.size + 0.14 * hole.ignition + 2.5 * hole.surge()),
        }
    } else {
        Daylight {
            toward: sky::direction_to_sun(),
            strength: sky::sunlight() * (1.0 - hole.night),
        }
    };
    if !daylight.set_if_neq(now) {
        return;
    }
    let (entity, mut light, mut place) = sun.into_inner();
    let lux = LinearRgba::from_vec3(now.strength).luminance();
    light.illuminance = lux * sky::luminance();
    if lux > 0.0 {
        light.color = LinearRgba::from_vec3(now.strength / lux).into();
    }
    place.look_to(-now.toward, Vec3::Y);
    commands.entity(entity).insert(SunDisk {
        angular_size: if is_hole {
            DISC_WIDTH
        } else {
            SunDisk::EARTH.angular_size
        },
        ..SunDisk::EARTH
    });
}

// ---------- the sky as the eye sees it ----------

#[derive(ShaderType, Clone, Copy)]
struct Look {
    hole: Hole,
    luminance: f32,
}

#[derive(Asset, AsBindGroup, TypePath, Clone)]
struct Firmament {
    #[uniform(0)]
    look: Look,
    #[texture(1, dimension = "cube")]
    #[sampler(2)]
    evening: Handle<Image>,
}

const FIRMAMENT: &str = "firmament.wesl";

impl Material for Firmament {
    fn vertex_shader() -> ShaderRef {
        FIRMAMENT.into()
    }

    fn fragment_shader() -> ShaderRef {
        FIRMAMENT.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    // Before the glass and the air, which go over it.
    fn depth_bias(&self) -> f32 {
        -1e5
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
        // The bias is for the order of drawing alone.
        if let Some(depth) = &mut descriptor.depth_stencil {
            depth.bias = default();
        }
        Ok(())
    }
}

fn spawn_firmament(
    mut commands: Commands,
    sky: Res<Sky>,
    hole: Res<Hole>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Firmament>>,
) {
    commands.spawn((
        Name::new("Firmament"),
        Mesh3d(meshes.add(Rectangle::new(2.0, 2.0))),
        NoFrustumCulling,
        MeshMaterial3d(materials.add(Firmament {
            look: Look {
                hole: *hole,
                luminance: sky::luminance(),
            },
            evening: sky.photograph.clone(),
        })),
    ));
}

fn show(
    hole: Res<Hole>,
    loading: Res<Loading>,
    sky: Res<Sky>,
    firmament: Single<(&MeshMaterial3d<Firmament>, &mut Visibility)>,
    mut materials: ResMut<Assets<Firmament>>,
) {
    let (material, mut visibility) = firmament.into_inner();
    visibility.set_if_neq(if hole.night > 0.0 || loading.is_hiding() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if (hole.is_changed() || sky.is_changed())
        && let Some(mut material) = materials.get_mut(&material.0)
    {
        material.look = Look {
            hole: *hole,
            luminance: sky::luminance(),
        };
        material.evening = sky.photograph.clone();
    }
}

// ---------- the sky the station mirrors ----------

#[derive(Resource)]
struct Painter {
    layout: BindGroupLayoutDescriptor,
    kernels: Kernels,
    /// What the sky shows now, and over which photograph.
    painted: Option<(Hole, AssetId<Image>)>,
}

fn queue_painter(mut commands: Commands, cache: Res<PipelineCache>, assets: Res<AssetServer>) {
    let layout = BindGroupLayoutDescriptor::new(
        "heavens",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<Hole>(false),
                texture_cube(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                texture_2d_array(TextureSampleType::Float { filterable: true }),
                texture_storage_2d_array(
                    TextureFormat::Rgba16Float,
                    StorageTextureAccess::WriteOnly,
                ),
            ),
        ),
    );
    let kernels = Kernels::queue(
        &cache,
        &assets,
        "heavens.wesl",
        &layout,
        &["paint", "shrink"],
    );
    commands.insert_resource(Painter {
        layout,
        kernels,
        painted: None,
    });
}

fn paint(
    mut context: RenderContext,
    mut painter: ResMut<Painter>,
    hole: Res<Hole>,
    sky: Res<Sky>,
    images: Res<RenderAssets<GpuImage>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
) {
    let painting = (*hole, sky.photograph.id());
    if painter.painted == Some(painting) {
        return;
    }
    let (Some(evening), Some(live), Some(kernels)) = (
        images.get(&sky.photograph),
        images.get(&sky.live),
        painter.kernels.ready(&cache),
    ) else {
        return;
    };
    let mut uniform = UniformBuffer::from(*hole);
    uniform.write_buffer(&device, &queue);
    let level = |image: &GpuImage, level: u32| {
        image.texture.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            base_mip_level: level,
            mip_level_count: Some(1),
            ..default()
        })
    };
    let layout = cache.get_bind_group_layout(&painter.layout);
    let mut pass = context
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor::default());
    for to in 0..live.texture.mip_level_count() {
        let larger = if to == 0 {
            level(evening, 0)
        } else {
            level(live, to - 1)
        };
        let group = device.create_bind_group(
            "heavens",
            &layout,
            &BindGroupEntries::sequential((
                &uniform,
                &evening.texture_view,
                &evening.sampler,
                &larger,
                &level(live, to),
            )),
        );
        let tiles = (live.texture.width() >> to).max(1).div_ceil(8);
        pass.set_pipeline(kernels[usize::from(to > 0)]);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(tiles, tiles, 6);
    }
    drop(pass);
    painter.painted = Some(painting);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_is_gone_before_the_hole_opens() {
        assert_eq!(stage(0.0, None), (0.0, 0.0));
        assert_eq!(stage(REVEAL, None), (1.0, 0.0));
        let (night, size) = stage(OPENED, None);
        assert_eq!(night, 1.0);
        assert!((size - 1.0).abs() < 0.01, "fully open");
        assert_eq!(stage(OPENED, Some(CLOSED)), (0.0, 0.0));
    }

    #[test]
    fn approach_and_horizon_never_reverse() {
        let mut hole = Hole::default();
        let mut speed = 1.0;
        let mut distance = 0.0;
        let mut radius = 0.0;
        for i in 0..=1400 {
            hole.opened = i as f32 / 100.0;
            let next = hole.brakes();
            assert!((0.0..=speed).contains(&next));
            if i > 0 {
                distance += 0.005 * (speed + next);
            }
            speed = next;
            let size = stage(hole.opened, None).1;
            assert!((radius..=1.0).contains(&size));
            radius = size;
        }
        assert!((distance - STOP * 0.5).abs() < 0.001);
        assert_eq!(speed, 0.0);
        assert_eq!(radius, 1.0);
        assert_eq!(stage(CLOSES, Some(COLLAPSE - 0.25)).1, 1.0);
        assert_eq!(stage(CLOSES, Some(COLLAPSE)).1, 0.0);
        assert_eq!(stage(CLOSES, Some(CROSSES)), (1.0, 0.0));
    }

    #[test]
    fn blackout_then_ripple_then_ignition_then_tear() {
        assert_eq!(stage(STOP, None), (0.0, 0.0));
        assert_eq!(stage(RIPPLE, None), (1.0, 0.0));
        assert_eq!(effects(RIPPLE, -1.0), (0.0, 0.18, 0.0, 0.0));
        assert!(effects(REVEAL - 0.4, -1.0).2 > 0.0);
        assert_eq!(effects(REVEAL, -1.0).0, 0.0);
        assert_eq!(effects(CLOSES, COLLAPSE).0, 0.0);
    }

    #[test]
    fn the_power_fails_outward_from_the_walker() {
        let hole = Hole {
            opened: STOP + 0.56,
            origin: 10.0,
            ..default()
        };
        assert!(hole.outage(10.0) > 0.4);
        assert_eq!(hole.outage(-30.0), 0.0, "farther along, it is still on");
        let back = Hole {
            opened: OPENED,
            closed: CLOSED,
            ..hole
        };
        assert_eq!(back.outage(10.0), 0.0);
    }

    #[test]
    fn the_disc_is_seen_from_above_its_edge() {
        let hole = Hole::default();
        assert!(hole.axis.is_normalized());
        assert!((0.0..0.3).contains(&-hole.axis.dot(hole.toward)));
    }
}
