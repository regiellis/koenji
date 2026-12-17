//! Walking along the platform, at the original's pace.

use std::f32::consts::PI;

use bevy::{
    input::mouse::AccumulatedMouseMotion,
    picking::hover::Hovered,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

use crate::{
    era::{Era, Travel, Year, era_of},
    hole::{Beats, Event, Hole, STOP},
    panel::Settings,
    station::Timetable,
};

/// How far the walker keeps from things, in metres.
const GIRTH: f32 = 0.248;
/// The edges of the platform, as half its width and length.
const PLATFORM: Vec2 = Vec2::new(3.433, 53.34);
const EYE_HEIGHT: f32 = 1.563;
/// How far off the walker's eyes rest, in metres.
const GAZE: f32 = 5.0;
/// Radians per count of the mouse.
const TURN: f32 = 0.001_92;
/// Where a walker standing still is turned to look as the hole opens: yaw, then pitch.
const GLANCE: Vec2 = Vec2::new(-0.73, 0.20);

/// Where the walk can start: a word for the command line, X and Z, then yaw and pitch.
type View = (&'static str, Vec2, Vec2);

const START: View = ("", Vec2::new(2.36, 10.26), Vec2::new(0.046, -0.036));
const VIEWS: [View; 6] = [
    ("seats", Vec2::new(2.2, -0.6), Vec2::new(0.62, -0.16)),
    ("drinks", Vec2::new(1.75, 5.1), Vec2::new(1.25, -0.12)),
    ("town", Vec2::new(3.2, -9.0), Vec2::new(-1.05, 0.02)),
    ("back", Vec2::new(2.6, -18.0), Vec2::new(3.0, -0.05)),
    // Last, so that `seats hole` starts at the seats.
    ("hole", Vec2::new(3.0, -4.6), Vec2::new(-0.5, 0.1)),
    ("opening", START.1, Vec2::new(0.44, -0.035)),
];

#[derive(Component)]
#[require(Transform)]
pub struct Walker {
    /// X and Z.
    at: Vec2,
    velocity: Vec2,
    /// Where the mouse points: yaw, then pitch.
    aim: Vec2,
    look: Vec2,
    /// Steps taken. A foot lands at each whole number.
    steps: f32,
    /// Walking speed in m/s, smoothed.
    speed: f32,
    crouch: f32,
    /// Where the walker looked as the glance up at the hole began.
    glance: Option<Vec2>,
    /// Whether the walker has looked or walked since the hole came, which ends the glance.
    has_taken_over: bool,
}

impl Default for Walker {
    fn default() -> Self {
        let (_, at, look) = VIEWS
            .into_iter()
            .find(|(name, ..)| demo_kit::panel::asked(name))
            .unwrap_or(START);
        Self {
            at,
            velocity: Vec2::ZERO,
            aim: look,
            look,
            steps: 0.0,
            speed: 0.0,
            crouch: 0.0,
            glance: None,
            has_taken_over: false,
        }
    }
}

pub struct WalkPlugin;

impl Plugin for WalkPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (take_hold, walk).chain().after(Beats));
    }
}

/// A click takes the mouse, and Escape lets it go.
fn take_hold(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    panel: Query<&Hovered>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let on_panel = panel.iter().any(Hovered::get);
    if keys.any_just_pressed([KeyCode::Escape, KeyCode::Tab]) {
        cursor.grab_mode = CursorGrabMode::None;
        cursor.visible = true;
    } else if buttons.just_pressed(MouseButton::Right)
        || (buttons.just_pressed(MouseButton::Left) && !on_panel)
    {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

fn smootherstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Moves `value` toward `goal` by a share that does not depend on the frame rate.
fn ease(value: f32, goal: f32, rate: f32, seconds: f32) -> f32 {
    value + (goal - value) * (1.0 - (-rate * seconds).exp())
}

/// Keeps the walker on the platform and out of what stands on it. Each obstacle is a middle and half
/// its size.
fn keep_clear(mut at: Vec2, obstacles: impl Iterator<Item = (Vec2, Vec2)>) -> Vec2 {
    at = at.clamp(-PLATFORM, PLATFORM);
    for (middle, half) in obstacles {
        let nearest = at.clamp(middle - half, middle + half);
        let away = at - nearest;
        let distance = away.length();
        if distance > 0.0 && distance < GIRTH {
            at = nearest + away / distance * GIRTH;
        }
    }
    at
}

/// Where a step carries the head, in metres right, up and forward of a steady glide.
///
/// The body swings over each planted leg like a pendulum upside down: highest and furthest to that
/// leg's side halfway through the step, lowest as the next foot lands. It hurries through the low
/// point, so the rise is round and the dip is short.
fn gait(steps: f32, speed: f32) -> Vec3 {
    let part = steps.rem_euclid(1.0);
    let foot = if steps.rem_euclid(2.0) < 1.0 {
        1.0
    } else {
        -1.0
    };
    let arc = (part * PI).sin();
    let rise = (arc * arc + 0.06).sqrt() - 0.06_f32.sqrt();
    // The knee gives a little just after landing.
    let landed = part / 0.22;
    let give = landed * (1.0 - landed) * (1.0 - landed) * 6.75;
    let give = if landed < 1.0 { give } else { 0.0 };
    let effort = (speed / 1.69).min(1.8);
    Vec3::new(
        0.016 * foot * arc * effort.min(1.0),
        (0.052 * (rise - 0.78) - 0.006 * give) * effort,
        -0.009 * (part * 2.0 * PI).sin() * effort,
    )
}

#[allow(clippy::too_many_arguments)]
fn walk(
    time: Res<Time>,
    settings: Res<Settings>,
    hole: Res<Hole>,
    event: Res<Event>,
    year: Res<Year>,
    mut timetable: ResMut<Timetable>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<AccumulatedMouseMotion>,
    mut travel: MessageReader<Travel>,
    cursor: Single<&CursorOptions, With<PrimaryWindow>>,
    obstacles: Query<(Entity, &Name, &GlobalTransform), Without<Walker>>,
    eras: Query<&Era>,
    parents: Query<&ChildOf>,
    walker: Single<(&mut Walker, &mut Transform)>,
) {
    let seconds = time.delta_secs().min(0.072);
    let now = time.elapsed_secs();
    let (mut walker, mut place) = walker.into_inner();
    if travel
        .read()
        .any(|travel| matches!(travel, Travel::Restart))
    {
        *walker = Walker::default();
    }
    let held = |code| f32::from(u8::from(keys.pressed(code)));
    let push = Vec2::new(
        held(KeyCode::KeyD) - held(KeyCode::KeyA),
        held(KeyCode::KeyS) - held(KeyCode::KeyW),
    );
    let is_held = cursor.grab_mode != CursorGrabMode::None;
    // The walk, and the train's timetable with it, begins with a click or a step.
    if is_held || push != Vec2::ZERO {
        timetable.is_running = true;
    }
    // The picture of the year being left is a still, so the eye holds still while the front
    // passes over it.
    if year.is_crossing() {
        walker.velocity = Vec2::ZERO;
        walker.speed = 0.0;
        return;
    }

    if is_held {
        walker.aim -= mouse.delta * TURN;
        walker.aim.y = walker.aim.y.clamp(-1.42, 1.42);
    }
    // Follow the incoming cars, then look up once they stop. Walking or looking interrupts
    // either move independently, so a player framing the train still gets the glance skyward.
    let time = hole.opened;
    let (target, u) = if time < STOP {
        (Vec2::new(0.56, -0.035), smootherstep(0.0, 1.35, time))
    } else {
        (GLANCE, smootherstep(STOP + 0.08, STOP + 1.47, time))
    };
    if time < 0.0 || (1.5..STOP).contains(&time) {
        walker.glance = None;
        walker.has_taken_over = false;
    } else if !event.is_manual() && time < STOP + 1.8 {
        walker.has_taken_over |= push != Vec2::ZERO || (is_held && mouse.delta != Vec2::ZERO);
        if !walker.has_taken_over {
            let aim = walker.aim;
            let from = *walker.glance.get_or_insert(aim);
            let arc = target.x - from.x;
            walker.aim = Vec2::new(
                from.x + arc.sin().atan2(arc.cos()) * u,
                from.y + (target.y - from.y) * u,
            );
        }
    }
    walker.look.x = ease(walker.look.x, walker.aim.x, 26.0, seconds);
    walker.look.y = ease(walker.look.y, walker.aim.y, 25.0, seconds);

    walker.crouch = ease(walker.crouch, held(KeyCode::KeyC), 10.0, seconds);
    let pace = if keys.pressed(KeyCode::ShiftLeft) {
        3.12
    } else {
        1.69
    } * (1.0 - walker.crouch * 0.58);
    let (sin, cos) = walker.look.x.sin_cos();
    let wanted = Vec2::new(push.x * cos + push.y * sin, push.y * cos - push.x * sin)
        .normalize_or_zero()
        * pace;
    let rate = if push == Vec2::ZERO { 14.0 } else { 10.0 };
    walker.velocity = wanted + (walker.velocity - wanted) * (-seconds * rate).exp();

    let before = walker.at;
    walker.at = keep_clear(
        before + walker.velocity * seconds,
        obstacles
            .iter()
            .filter(|(entity, name, _)| {
                name.as_str() == "Obstacle" && era_of(*entity, &eras, &parents) == Some(Era::live())
            })
            .map(|(_, _, at)| (at.translation().xz(), at.scale().xz())),
    );
    let walked = walker.at.distance(before);
    let speed = walked / seconds.max(1e-4);
    walker.speed = ease(walker.speed, speed, 9.0, seconds);
    if walker.speed < 0.02 {
        // The next walk starts with a step, not halfway through one.
        walker.steps = 0.0;
    }
    // Faster walkers take longer steps as well as more of them.
    walker.steps += walked / (0.42 + 0.24 * speed);

    let moved = gait(walker.steps, walker.speed) * settings.bob;
    let ahead = Vec2::new(-sin, -cos) * moved.z + Vec2::new(cos, -sin) * moved.x;
    let breath = 0.0039 * (now * 1.74).sin();
    place.translation = Vec3::new(
        walker.at.x + ahead.x,
        EYE_HEIGHT - 0.603 * walker.crouch + moved.y + breath,
        walker.at.y + ahead.y,
    );
    // The ground jolts on each beat of the hole, then settles.
    let jolt = hole.tremor();
    place.translation.y += 0.058 * jolt;
    place.rotation = Quat::from_euler(
        EulerRot::YXZ,
        // The neck turns against the body, to keep the eyes on one spot this far away.
        walker.look.x + moved.x / GAZE + 0.009 * jolt * (63.0 * now).cos(),
        walker.look.y - moved.y / GAZE + 0.032 * jolt,
        -0.15 * moved.x + 0.019 * jolt,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_head_is_lowest_as_a_foot_lands_and_leans_over_each_leg_in_turn() {
        let at = |steps| gait(steps, 1.69);
        let heights: Vec<f32> = (0..100).map(|i| at(i as f32 / 100.0).y).collect();
        let lowest = heights.iter().copied().fold(f32::MAX, f32::min);
        let highest = heights.iter().copied().fold(f32::MIN, f32::max);
        assert!(heights[..12].contains(&lowest));
        assert_eq!(highest, heights[50]);
        // People walking rise and fall by about 4 to 5 cm.
        assert!((0.035..0.055).contains(&(highest - lowest)));
        assert!(at(0.5).x > 0.0 && at(1.5).x < 0.0);
        assert!(
            at(0.9999).distance(at(1.0001)) < 1e-4,
            "no jump between steps"
        );
        assert_eq!(gait(0.3, 0.0), Vec3::ZERO);
    }

    #[test]
    fn nothing_on_the_platform_can_be_walked_into() {
        let bin = (Vec2::new(1.0, 2.0), Vec2::new(0.3, 0.2));
        let at = keep_clear(Vec2::new(1.35, 2.0), [bin].into_iter());
        assert!((at - Vec2::new(1.3 + GIRTH, 2.0)).length() < 1e-5);
        assert_eq!(
            keep_clear(Vec2::new(9.0, 0.0), [bin].into_iter()).x,
            PLATFORM.x
        );
    }
}
