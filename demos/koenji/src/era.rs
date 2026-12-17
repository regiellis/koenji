//! The two years the walk can be in, the evening of 2026 and the summer of 2126, and the crossing
//! between them, as the original's T key makes it.
//!
//! Both stations load at the start, and only the live one is drawn and traced: Solari has one scene,
//! and the two would shade each other. So a crossing keeps a still of the year being left
//! (`film.rs`), puts the other year in its place underneath, and sweeps a front across the picture
//! from the still to the live view. The walker holds still while it passes.

use std::sync::{
    LazyLock,
    atomic::{AtomicBool, AtomicU32, Ordering},
};

use bevy::{
    anti_alias::dlss::{Dlss, DlssRayReconstructionFeature},
    prelude::*,
    solari::prelude::{RaytracingMesh3d, SolariLighting},
};

use crate::cover::Loading;

/// Seconds the front takes to cross the picture, as the original's.
pub const CROSSING: f32 = 3.35;
/// How far `crossing` lets the front go before holding it, for a still of it under way.
const HELD: f32 = 0.42;

static RUINED: LazyLock<AtomicBool> =
    LazyLock::new(|| AtomicBool::new(demo_kit::panel::asked("2126")));

/// Whether the walk is in the summer of 2126 now.
pub fn is_ruined() -> bool {
    RUINED.load(Ordering::Relaxed)
}

/// Which year a part of the world belongs to. On the root of each model, on what is made for one
/// year only, and copied onto every traced mesh under them.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Era {
    Now,
    Ruins,
}

impl Era {
    pub fn live() -> Self {
        if is_ruined() { Self::Ruins } else { Self::Now }
    }

    pub fn other(self) -> Self {
        match self {
            Self::Now => Self::Ruins,
            Self::Ruins => Self::Now,
        }
    }

    /// 0 for 2026, 1 for 2126.
    pub fn age(self) -> f32 {
        match self {
            Self::Now => 0.0,
            Self::Ruins => 1.0,
        }
    }
}

/// The year a part of the world belongs to: its own, or that of the nearest part above it.
pub fn era_of(entity: Entity, eras: &Query<&Era>, parents: &Query<&ChildOf>) -> Option<Era> {
    eras.get(entity).ok().copied().or_else(|| {
        parents
            .iter_ancestors(entity)
            .find_map(|ancestor| eras.get(ancestor).ok().copied())
    })
}

/// The year that is drawn and traced. It changes only as a crossing starts, or on a restart.
#[derive(Resource, Clone, Copy, PartialEq)]
pub struct Live(pub Era);

/// Where the walk is in time.
#[derive(Resource)]
pub struct Year {
    /// 0 in 2026, 1 in 2126, and between as the front passes.
    pub age: f32,
    /// Where the walk is going, which is where it is unless it is crossing.
    pub bound_for: Era,
    /// Seconds since the front last stopped, or since a restart.
    pub settled: f32,
    /// Crossings made since the last restart. The way back is offered after the first.
    pub crossings: u32,
    /// The still asked of the render world, while it is still to come.
    waiting: Option<u32>,
}

impl Year {
    /// Whether a crossing is under way: the still is being taken or the front is moving.
    pub fn is_crossing(&self) -> bool {
        self.waiting.is_some() || self.age != self.bound_for.age()
    }
}

/// Stills asked for, and the last the render world has taken. Shared with `film.rs`.
#[derive(Resource, Clone, Default)]
pub struct Stills {
    pub asked: u32,
    pub taken: std::sync::Arc<AtomicU32>,
}

/// A traced mesh of the year that is not live, kept to be traced again.
#[derive(Component)]
struct Stowed(Handle<Mesh>);

/// Asks for a crossing. Sent by the T key and by the controls on screen.
#[derive(Message, Clone, Copy, PartialEq, Eq)]
pub enum Travel {
    /// Across to the other year.
    Cross,
    /// Back to the start of the walk, in 2026.
    Restart,
}

#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Turning;

pub struct EraPlugin;

impl Plugin for EraPlugin {
    fn build(&self, app: &mut App) {
        let live = Era::live();
        app.insert_resource(Live(live))
            .insert_resource(Year {
                age: live.age(),
                bound_for: live,
                settled: f32::MAX,
                crossings: 0,
                waiting: None,
            })
            .init_resource::<Stills>()
            .add_message::<Travel>()
            .add_systems(
                Update,
                ((ask, travel, turn, advance).chain().in_set(Turning),),
            )
            .add_systems(
                PostUpdate,
                (sort, rearrange)
                    .chain()
                    .after(crate::station::LetLightThrough),
            );
    }
}

fn ask(
    keys: Res<ButtonInput<KeyCode>>,
    loading: Res<Loading>,
    mut travel: MessageWriter<Travel>,
    mut cued: Local<bool>,
) {
    // `crossing` sets off as the cover lifts.
    if !*cued && !loading.is_hiding() && demo_kit::panel::asked("crossing") {
        *cued = true;
        travel.write(Travel::Cross);
    }
    if keys.just_pressed(KeyCode::KeyT) {
        travel.write(Travel::Cross);
    }
    if keys.just_pressed(KeyCode::KeyR) {
        travel.write(Travel::Restart);
    }
}

/// Starts a crossing by asking for a still of the year being left, or restarts in 2026 at once.
fn travel(
    mut asked: MessageReader<Travel>,
    mut year: ResMut<Year>,
    mut stills: ResMut<Stills>,
    mut live: ResMut<Live>,
    loading: Res<Loading>,
) {
    for travel in asked.read() {
        match travel {
            // Not while the station loads, nor while a crossing is under way.
            Travel::Cross => {
                if loading.is_hiding() || year.is_crossing() {
                    continue;
                }
                stills.asked += 1;
                year.waiting = Some(stills.asked);
                year.bound_for = live.0.other();
            }
            Travel::Restart => {
                *year = Year {
                    age: 0.0,
                    bound_for: Era::Now,
                    settled: f32::MAX,
                    crossings: 0,
                    waiting: None,
                };
                RUINED.store(false, Ordering::Relaxed);
                live.set_if_neq(Live(Era::Now));
            }
        }
    }
}

/// Once the render world holds the still, puts the other year in place under it.
fn turn(mut year: ResMut<Year>, stills: Res<Stills>, mut live: ResMut<Live>) {
    let Some(asked) = year.waiting else {
        return;
    };
    if stills.taken.load(Ordering::Acquire) < asked {
        return;
    }
    year.waiting = None;
    RUINED.store(year.bound_for == Era::Ruins, Ordering::Relaxed);
    live.0 = year.bound_for;
}

fn advance(time: Res<Time>, mut year: ResMut<Year>) {
    if year.waiting.is_some() {
        return;
    }
    let goal = year.bound_for.age();
    if year.age == goal {
        year.settled += time.delta_secs();
        return;
    }
    let step = time.delta_secs() / CROSSING;
    let stop = if demo_kit::panel::asked("crossing") {
        (1.0 - goal - HELD).abs()
    } else {
        goal
    };
    year.age = if goal > year.age {
        (year.age + step).min(stop)
    } else {
        (year.age - step).max(stop)
    };
    if year.age == goal {
        year.settled = 0.0;
        year.crossings += 1;
    }
}

/// Gives each traced mesh the year of the model it is in, and stows it if that year is not live.
/// Twins and stand-ins are made after the model is, so this looks at every one as it appears.
#[allow(clippy::type_complexity)]
fn sort(
    mut commands: Commands,
    added: Query<(Entity, &RaytracingMesh3d), Added<RaytracingMesh3d>>,
    eras: Query<&Era>,
    parents: Query<&ChildOf>,
    live: Res<Live>,
    loading: Res<Loading>,
) {
    for (entity, traced) in &added {
        let Some(era) = era_of(entity, &eras, &parents) else {
            continue;
        };
        let mut entity = commands.entity(entity);
        entity.insert(era);
        // Under the cover both years are traced, so that nothing is built for the first time later.
        if era != live.0 && !loading.is_building() {
            entity
                .remove::<RaytracingMesh3d>()
                .insert(Stowed(traced.0.clone()));
        }
    }
}

/// Shows and traces the live year alone, and lets the light and the denoiser start afresh.
#[allow(clippy::type_complexity)]
fn rearrange(
    mut commands: Commands,
    live: Res<Live>,
    loading: Res<Loading>,
    mut roots: Query<(&Era, &mut Visibility), Without<ChildOf>>,
    traced: Query<(Entity, &Era, &RaytracingMesh3d)>,
    stowed: Query<(Entity, &Era, &Stowed)>,
    camera: Single<(
        &mut SolariLighting,
        Option<&mut Dlss<DlssRayReconstructionFeature>>,
    )>,
    mut arranged: Local<Option<(Live, bool)>>,
) {
    // Both years are drawn and traced under the cover, so that every pipeline is built.
    let both = loading.is_building();
    if arranged.replace((*live, both)) == Some((*live, both)) {
        return;
    }
    for (era, mut visibility) in &mut roots {
        visibility.set_if_neq(if both || *era == live.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (entity, era, mesh) in &traced {
        if !both && *era != live.0 {
            commands
                .entity(entity)
                .remove::<RaytracingMesh3d>()
                .insert(Stowed(mesh.0.clone()));
        }
    }
    for (entity, era, mesh) in &stowed {
        if both || *era == live.0 {
            commands
                .entity(entity)
                .remove::<Stowed>()
                .insert(RaytracingMesh3d(mesh.0.clone()));
        }
    }
    let (mut solari, denoiser) = camera.into_inner();
    solari.reset = true;
    if let Some(mut denoiser) = denoiser {
        denoiser.reset = true;
    }
}
