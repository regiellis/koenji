//! The power, which fails as the hole is called, in the station and the town around it alike, as in
//! the original's `materials.ts`. Everything that glows is cut into lengths along the track, so the
//! lights go out one after another, outward from the walker. Nothing simply goes out: tubes stutter
//! and die, then try to strike again in the dark, and strike a few times as the power comes back;
//! the vending machines dim and buzz before they go; the train's cars cut out in bursts.

use std::collections::BTreeMap;

use bevy::{gltf::GltfMaterialName, mesh::Indices, prelude::*, solari::prelude::RaytracingMesh3d};

use crate::{
    hole::{Beats, Hole, RESTORE, STOP},
    station::{Dressing, LetLightThrough},
};

/// Metres of platform whose lights fail together, and of the town, which is further off.
const LENGTH: f32 = 4.0;
const TOWN_LENGTH: f32 = 12.0;
/// Half the width of the station. Beyond it is the town.
const STATION: f32 = 7.5;
/// What is left of a sign's glow once the power has gone, as the original dims it: a tenth, gone
/// blue. The tubes keep less than a twentieth of that.
const ELECTRICAL: Vec3 = Vec3::new(0.061, 0.118, 0.18);
const TUBE_AFTERGLOW: f32 = 0.045;
/// What the emergency tubes give, as a share of a tube's light. Every third one has them.
const EMERGENCY: Vec3 = Vec3::new(0.008, 0.03, 0.045);
/// Where the vending machines stand along the platform, from the original's `stationDrinks.ts`, and
/// how far each reaches either way from its middle.
const VENDING: [Vec2; 3] = [
    Vec2::new(0.28, 4.55),
    Vec2::new(0.28, 3.21),
    Vec2::new(-0.28, -28.36),
];
const VENDING_REACH: Vec3 = Vec3::new(0.45, 2.0, 0.65);
/// Metres of train whose lights fail together: one car.
const CAR: f32 = 20.0;

pub struct PowerPlugin;

impl Plugin for PowerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                cut.after(Dressing),
                fail.after(Beats).run_if(resource_changed::<Hole>),
            ),
        )
        .add_systems(PostUpdate, keep_untraced.in_set(LetLightThrough));
    }
}

/// A length of the platform's lights.
#[derive(Component)]
struct Lamp {
    along: f32,
    glow: LinearRgba,
    is_emergency: bool,
    /// What is left of its glow once the power has gone, as a share of each channel.
    afterglow: Vec3,
    kind: Kind,
    /// A number of its own, so that no two lamps flicker alike.
    seed: f32,
}

/// What a light is, which says how it fails.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// A fluorescent tube of the station's.
    Tube,
    /// A lit sign or picture.
    Sign,
    Vending,
    /// Anything that glows on the train, which fails a car at a time.
    Train,
}

/// A length of lettering with holes in it, which is drawn and never traced, like the mesh it was
/// cut from.
#[derive(Component)]
struct Untraced;

fn keep_untraced(
    mut commands: Commands,
    cut: Query<Entity, (With<Untraced>, Added<RaytracingMesh3d>)>,
) {
    for entity in &cut {
        commands.entity(entity).remove::<RaytracingMesh3d>();
    }
}

/// Cuts each glowing mesh into lengths. The train's lights fail with the rest, as in the original.
fn cut(
    mut commands: Commands,
    loaded: Query<
        (
            Entity,
            &GltfMaterialName,
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
            &Transform,
            &GlobalTransform,
            &ChildOf,
        ),
        Added<GltfMaterialName>,
    >,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, name, mesh, material, place, world, parent) in &loaded {
        let is_train = parents.iter_ancestors(entity).any(|ancestor| {
            names
                .get(ancestor)
                .is_ok_and(|name| name.as_str() == "Train")
        });
        // Vehicles have their own power and move relative to these fixed circuits.
        if name.0 == "glass"
            || parents
                .iter_ancestors(entity)
                .any(|id| names.get(id).is_ok_and(|name| name.as_str() == "StreetCar"))
        {
            continue;
        }
        let Some(look) = materials.get(&material.0).cloned() else {
            continue;
        };
        if look.emissive.luminance() <= 0.0 {
            continue;
        }
        let Some(shape) = meshes.get(&mesh.0).cloned() else {
            continue;
        };
        let (Some(corners), Some(indices)) = (
            shape
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .and_then(|corners| corners.as_float3()),
            shape.indices(),
        ) else {
            continue;
        };
        let indices: Vec<u32> = indices.iter().map(|index| index as u32).collect();
        // Tubes glow by themselves; signs glow through a picture.
        let is_tube = look.emissive_texture.is_none();
        // Lengths by number and kind, of the platform, of the town, and of the train by cars.
        let mut parts = BTreeMap::<(bool, i32, Kind), Vec<u32>>::new();
        for triangle in indices.as_chunks::<3>().0 {
            let middle = triangle
                .iter()
                .map(|&i| Vec3::from(corners[i as usize]))
                .sum::<Vec3>()
                / 3.0;
            let middle = world.transform_point(middle);
            let in_station = middle.x.abs() < STATION;
            let kind = if is_train {
                Kind::Train
            } else if VENDING.iter().any(|machine| {
                (middle - Vec3::new(machine.x, 0.0, machine.y))
                    .abs()
                    .cmplt(VENDING_REACH)
                    .all()
            }) {
                Kind::Vending
            } else if is_tube {
                Kind::Tube
            } else {
                Kind::Sign
            };
            let length = match kind {
                Kind::Train => CAR,
                _ if in_station => LENGTH,
                _ => TOWN_LENGTH,
            };
            parts
                .entry((in_station, (middle.z / length).floor() as i32, kind))
                .or_default()
                .extend(triangle);
        }
        // Lettering with holes in it, such as the board of next trains, is drawn and never traced.
        let is_untraced = matches!(name.0.as_str(), "leaf" | "decal");
        for ((in_station, number, kind), triangles) in parts {
            let mut part = shape.clone();
            part.insert_indices(Indices::U32(triangles));
            let mut spawned = commands.spawn((
                Mesh3d(meshes.add(part)),
                MeshMaterial3d(materials.add(look.clone())),
                *place,
                ChildOf(parent.parent()),
            ));
            if is_untraced {
                spawned.insert(Untraced);
            }
            let is_station_tube = kind == Kind::Tube && in_station;
            let length = match kind {
                Kind::Train => CAR,
                _ if in_station => LENGTH,
                _ => TOWN_LENGTH,
            };
            spawned.insert(Lamp {
                along: (number as f32 + 0.5) * length,
                glow: look.emissive,
                is_emergency: is_station_tube && number.rem_euclid(3) == 1,
                afterglow: if is_station_tube {
                    ELECTRICAL * TUBE_AFTERGLOW
                } else {
                    ELECTRICAL
                },
                kind,
                seed: number as f32 * 7.31 + kind as u8 as f32 * 3.7 + f32::from(in_station),
            });
        }
        commands.entity(entity).despawn();
    }
}

fn noise(a: f32, b: f32) -> f32 {
    ((a * 12.9898 + b * 78.233).sin() * 43_758.547)
        .fract()
        .abs()
}

fn smoothstep(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Seconds into its failing when a lamp is out for good, as the original times the cut.
const DIES: f32 = 0.56;

/// How far a lamp is out, from 0 for lit to 1 for out, as the power fails and comes back.
fn flicker(lamp: &Lamp, hole: &Hole) -> f32 {
    // The train loses its power all at once, wherever it is.
    let along = if lamp.kind == Kind::Train {
        hole.origin
    } else {
        lamp.along
    };
    let mut out = hole.outage(along);
    if hole.opened < 0.0 {
        return out;
    }
    let seed = lamp.seed;
    // When it starts to stutter, and how many times a second it changes.
    let (start, rate) = match lamp.kind {
        Kind::Tube => (0.1, 15.0),
        Kind::Sign => (0.28, 22.0),
        Kind::Vending => (0.0, 28.0),
        Kind::Train => (0.0, 11.0),
    };
    if hole.closed < 0.0 {
        let failing = hole.opened - STOP - hole.delay(along);
        if (start..DIES).contains(&failing) {
            let failed = smoothstep(start, DIES, failing);
            let chance = noise(seed, (failing * rate).floor());
            // The longer it has been failing, the more of the time it is out.
            if chance < 0.2 + 0.65 * failed {
                out = out.max(0.82 + 0.18 * chance);
            }
            // A vending machine's lights sag as its compressor drags the supply down.
            if lamp.kind == Kind::Vending {
                out = out.max(0.5 * failed);
            }
        }
        // In the dark a tube, a machine or a car tries to come on again, and fails.
        let tries = match lamp.kind {
            Kind::Tube => 0.08,
            Kind::Vending => 0.06,
            Kind::Train => 0.07,
            Kind::Sign => 0.0,
        };
        if (0.75..4.0).contains(&failing) {
            let moment = (failing * 9.0).floor();
            if noise(seed + 3.1, moment) < tries {
                out = out.min(1.0 - (0.3 + 0.45 * noise(seed + 7.7, moment)));
            }
        }
    } else if lamp.kind != Kind::Sign {
        // A tube strikes a few times before it holds.
        let back = hole.closed - hole.delay(along) * 0.78 - (RESTORE + 0.28);
        if (0.0..0.7).contains(&back) {
            let chance = noise(seed + 1.7, (back * rate).floor());
            if chance < 0.65 * (1.0 - back / 0.7) {
                out = out.max(0.9);
            }
        }
    }
    out
}

fn fail(
    hole: Res<Hole>,
    lamps: Query<(&Lamp, &MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (lamp, material) in &lamps {
        let out = flicker(lamp, &hole);
        let strength = lamp.glow.luminance();
        let emergency = if lamp.is_emergency {
            let hum = 1.0 + 0.07 * (hole.opened * 3.04 + lamp.along * 0.23).sin();
            EMERGENCY * strength * hole.size.min(1.0) * hum
        } else {
            Vec3::ZERO
        };
        let glow = lamp.glow.to_vec3() * (1.0 - out)
            + (emergency + lamp.glow.to_vec3() * lamp.afterglow) * out;
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.emissive = LinearRgba::from_vec3(glow);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lamp(kind: Kind) -> Lamp {
        Lamp {
            along: 0.0,
            glow: LinearRgba::WHITE,
            is_emergency: false,
            afterglow: ELECTRICAL,
            kind,
            seed: 4.0,
        }
    }

    /// How far the lamp is out at each 60th of a second from `from` to `to`, on the opening's clock,
    /// or on the closing's if `closed` is given.
    fn run(kind: Kind, from: f32, to: f32, closed: bool) -> Vec<f32> {
        let lamp = lamp(kind);
        let frames = ((to - from) * 60.0) as usize;
        (0..frames)
            .map(|frame| {
                let clock = from + frame as f32 / 60.0;
                let mut hole = Hole::default();
                if closed {
                    hole.opened = 8.0;
                    hole.closed = clock;
                } else {
                    hole.opened = STOP + clock;
                }
                flicker(&lamp, &hole)
            })
            .collect()
    }

    fn goes_out_and_back(outs: &[f32]) -> bool {
        outs.iter().any(|&out| out > 0.8) && outs.iter().any(|&out| out < 0.2)
    }

    #[test]
    fn each_light_stutters_before_it_dies() {
        for kind in [Kind::Tube, Kind::Vending, Kind::Train] {
            assert!(goes_out_and_back(&run(kind, 0.0, DIES, false)));
            assert!(run(kind, 0.7, 0.75, false).iter().all(|&out| out > 0.95));
        }
    }

    #[test]
    fn a_vending_machine_sags_as_it_fails() {
        let outs = run(Kind::Vending, 0.4, DIES, false);
        assert!(
            outs.iter()
                .all(|&out| out >= 0.5 * smoothstep(0.0, DIES, 0.4))
        );
    }

    #[test]
    fn a_tube_tries_to_strike_in_the_dark() {
        let outs = run(Kind::Tube, 0.75, 4.0, false);
        assert!(outs.iter().any(|&out| out < 0.75), "at least one try");
        assert!(
            outs.iter().filter(|&&out| out > 0.95).count() > outs.len() / 2,
            "mostly dark"
        );
    }

    #[test]
    fn a_tube_strikes_as_the_power_returns() {
        let back = RESTORE + 0.28;
        assert!(goes_out_and_back(&run(Kind::Tube, back, back + 0.7, true)));
        assert_eq!(run(Kind::Tube, back + 1.0, back + 1.2, true), vec![0.0; 12]);
    }
}
