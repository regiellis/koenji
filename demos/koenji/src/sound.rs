//! What the station sounds like, and what the hole does to it. The sounds are in
//! assets/sound; `SOURCE.md` there says where they came from.

use bevy::{audio::Volume, prelude::*};

use crate::{
    cover::Loading,
    era::Year,
    hole::{Beats, COLLAPSE, Hole, RESTORE, REVEAL, STOP},
    station::{TRAIN_LENGTH, Timetable},
};

/// Seconds before a train reaches the walker that the platform announces it.
const NOTICE: f32 = 12.0;

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Muted>()
            .add_systems(Startup, load)
            .add_systems(Update, (mute, announce, mix, cue).chain().after(Beats));
    }
}

/// Whether M has silenced the station.
#[derive(Resource, Default)]
pub struct Muted(pub bool);

fn mute(keys: Res<ButtonInput<KeyCode>>, mut muted: ResMut<Muted>) {
    if keys.just_pressed(KeyCode::KeyM) {
        muted.0 = !muted.0;
    }
}

/// A sound that plays all the time, louder or softer with what is happening.
#[derive(Component, Clone, Copy)]
enum Bed {
    /// The town at sunset.
    Evening,
    /// The platform itself: the concourse below, a crossing bell, the wind under the roof.
    Station,
    /// A train running past, louder the nearer it is.
    Train,
    /// The cicadas, birds and water of 2126.
    Summer,
    /// The lamps, which stop with the power.
    Hum,
    /// The hole itself.
    Drone,
}

#[derive(Resource)]
struct Sounds {
    jolt: Handle<AudioSource>,
    tear: Handle<AudioSource>,
    collapse: Handle<AudioSource>,
    outages: [Handle<AudioSource>; 3],
    restore: Handle<AudioSource>,
    brakes: Handle<AudioSource>,
    announcement: Handle<AudioSource>,
}

/// The platform announcing a train, until the power fails.
#[derive(Component)]
struct Announcement;

/// These recordings have long tails. Cut them back before the next beat.
#[derive(Component)]
enum Accent {
    Brake,
    Collapse,
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    let sound = |name: &str| assets.load(format!("sound/{name}.ogg"));
    for (bed, name) in [
        (Bed::Evening, "evening"),
        (Bed::Station, "station"),
        (Bed::Train, "train"),
        (Bed::Summer, "summer"),
        (Bed::Hum, "hum"),
        (Bed::Drone, "drone"),
    ] {
        commands.spawn((
            bed,
            AudioPlayer(sound(name)),
            PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
        ));
    }
    commands.insert_resource(Sounds {
        jolt: sound("jolt"),
        tear: sound("tear"),
        collapse: sound("collapse"),
        outages: [sound("outage1"), sound("outage2"), sound("outage3")],
        restore: sound("restore"),
        brakes: sound("brakes"),
        announcement: sound("announcement"),
    });
}

/// Announces each train that will not stop, as JR East's platforms do, before it reaches the walker.
/// The first comes as the walk begins, and the power cut silences it.
fn announce(
    mut commands: Commands,
    timetable: Res<Timetable>,
    hole: Res<Hole>,
    year: Res<Year>,
    muted: Res<Muted>,
    sounds: Res<Sounds>,
    eye: Single<&GlobalTransform, With<Camera3d>>,
    mut announced: Local<Option<u32>>,
) {
    let coming = timetable.arrives_in(eye.translation().z);
    let pass = timetable.pass();
    if !timetable.is_running
        || year.age > 0.0
        || hole.opened >= 0.0
        || muted.0
        || !(0.0..=NOTICE).contains(&coming)
        || *announced == Some(pass)
    {
        return;
    }
    *announced = Some(pass);
    commands.spawn((
        Announcement,
        AudioPlayer(sounds.announcement.clone()),
        PlaybackSettings::DESPAWN.with_volume(Volume::Linear(0.0)),
    ));
}

#[allow(clippy::too_many_arguments)]
fn mix(
    mut commands: Commands,
    hole: Res<Hole>,
    year: Res<Year>,
    loading: Res<Loading>,
    muted: Res<Muted>,
    timetable: Res<Timetable>,
    eye: Single<&GlobalTransform, With<Camera3d>>,
    mut beds: Query<(&Bed, &mut AudioSink), Without<Accent>>,
    mut accents: Query<(Entity, &Accent, &mut AudioSink), Without<Announcement>>,
    mut announcements: Query<(Entity, &mut AudioSink), (With<Announcement>, Without<Bed>)>,
) {
    // One year gives way to the other as the front passes.
    let (now, later) = (1.0 - year.age, year.age);
    // Nothing has had power for a century.
    let lit = now * (1.0 - hole.outage(hole.origin.max(0.0)));
    let quiet = 1.0 - 0.85 * hole.night;
    // As the original hears the train: by how far off its nearest car is, gone 100 m past either
    // end. Here it also falls quiet as the hole stops it.
    let eye = eye.translation();
    let along = timetable.nose() - eye.z;
    let away = (-along).max(along - TRAIN_LENGTH).max(0.0);
    let beside = Vec2::new(-5.99 - eye.x, away).length();
    let rumble = 12.0 / (7.0 + beside) * (1.0 - away / 100.0).max(0.0);
    let running = if timetable.is_running {
        hole.brakes()
    } else {
        0.0
    };
    for (entity, accent, mut sink) in &mut accents {
        let level = match accent {
            Accent::Brake => {
                let build = (hole.opened / STOP).min(1.0);
                let release = ((STOP + 0.36 - hole.opened) / 0.48).clamp(0.0, 1.0);
                (0.34 + 0.42 * build) * release * now
            }
            Accent::Collapse => ((COLLAPSE + 0.85 - hole.closed) / 0.6).clamp(0.0, 1.0),
        };
        if hole.opened < 0.0 || level <= 0.0 {
            commands.entity(entity).despawn();
            continue;
        }
        sink.set_volume(Volume::Linear(if muted.0 { 0.0 } else { level }));
    }
    for (entity, mut sink) in &mut announcements {
        // The loudspeakers are on the power that fails, and it never comes back mid-sentence.
        if lit < 0.05 {
            commands.entity(entity).despawn();
        } else {
            sink.set_volume(Volume::Linear(if muted.0 { 0.0 } else { 0.8 * lit }));
        }
    }
    for (bed, mut sink) in &mut beds {
        // The files differ a lot in level; these bring them to one mix. The summer's is 21 dB
        // louder than the evening's.
        let level = if loading.is_hiding() || muted.0 {
            0.0
        } else {
            match bed {
                Bed::Evening => 2.4 * now * quiet,
                Bed::Station => 2.0 * now * quiet,
                Bed::Train => rumble * running * now,
                Bed::Summer => 0.25 * later * quiet,
                Bed::Hum => 1.2 * lit,
                Bed::Drone => 0.3 * hole.size.min(1.2) + 0.15 * hole.surge(),
            }
        };
        sink.set_volume(Volume::Linear(level));
    }
}

/// Plays each beat's sound as the event's clocks pass it. Beats already past when the demo starts
/// stay silent.
fn cue(
    mut commands: Commands,
    hole: Res<Hole>,
    sounds: Res<Sounds>,
    muted: Res<Muted>,
    mut last: Local<Option<(f32, f32)>>,
) {
    let (opened, closed) = (hole.opened, hole.closed);
    let Some((was_opened, was_closed)) = last.replace((opened, closed)) else {
        return;
    };
    // A clock that leaps was set, not run: `hole` starts with the event long under way.
    if opened - was_opened > 1.5 || closed - was_closed > 1.5 {
        return;
    }
    let opening = |at: f32| was_opened < at && opened >= at;
    let powered = !crate::is_ruined();
    if powered && opening(0.05) && !muted.0 {
        commands.spawn((
            Accent::Brake,
            AudioPlayer(sounds.brakes.clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(0.34)),
        ));
    }
    let mut play = |sound: &Handle<AudioSource>, level: f32| {
        if muted.0 {
            return;
        }
        commands.spawn((
            AudioPlayer(sound.clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(level)),
        ));
    };
    let closing = |at: f32| was_closed < at && closed >= at;
    // In 2126 there is no train to brake and no power to cut.
    if powered && opening(STOP - 0.1) {
        play(&sounds.jolt, 0.85);
    }
    // The lamps nearest go first, the rest further off and later. Each file sputters for 0.5 s
    // before it dies, when the lamps do.
    for (sound, (along, level)) in sounds
        .outages
        .iter()
        .zip([(0.0, 0.7), (8.0, 0.4), (16.0, 0.25)])
    {
        if powered && opening(STOP + 0.06 + hole.delay(hole.origin + along)) {
            play(sound, level);
        }
    }
    // Each file's impact is 0.1 s in.
    if opening(REVEAL - 0.1) {
        play(&sounds.tear, 1.0);
    }
    // The collapse file swells for 1.3 s and is cut to land on the beat from the start of the
    // closing; the lights come back 0.2 s into the restore file.
    if powered && closing(RESTORE + 0.13) {
        play(&sounds.restore, 0.8);
    }
    if closing(0.0) && !muted.0 {
        commands.spawn((
            Accent::Collapse,
            AudioPlayer(sounds.collapse.clone()),
            PlaybackSettings::DESPAWN,
        ));
    }
}
