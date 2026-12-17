//! The station's grime and wear, from `demo_kit::grime`: what each year's survey covers and takes in,
//! and which surfaces carry the layer. 2026's paint, print and roof draw it over themselves; 2126
//! lays it under its moss in `moss.rs`.

use bevy::{gltf::GltfMaterialName, platform::collections::HashMap, prelude::*};
use demo_kit::{
    grime::{Grain, Grimy, Site, Survey, Track},
    traced::draw_with,
};

use crate::{
    era::{Era, era_of},
    station::Dressing,
};

pub struct GrimePlugin;

impl Plugin for GrimePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, prepare)
            .add_systems(Update, (survey, soil).chain().after(Dressing));
    }
}

/// Each year's survey, by `Era::age`.
#[derive(Resource)]
pub struct Surveys(pub [Survey; 2]);

/// The station, its tracks and the streets about it.
fn site() -> Site {
    Site {
        corner: Vec2::new(-60.0, -130.0),
        size: Vec2::new(120.0, 260.0),
        cell: 0.25,
        // The street the town stands on.
        ground: -7.36,
        // Either side of the island platform, where `station.rs` runs the train.
        tracks: [-5.99, 5.99]
            .map(|x| Track {
                from: Vec2::new(x, -180.0),
                to: Vec2::new(x, 180.0),
                rails: -1.1,
            })
            .to_vec(),
    }
}

fn prepare(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let years = [0, 1].map(|_| Survey::new(site(), &mut images));
    commands.insert_resource(Surveys(years));
}

/// Whether a material is ground underfoot: the platforms, the ballast and the street.
fn is_ground(name: &str) -> bool {
    name == "floor"
        || name.starts_with("scan:concrete_floor")
        || name == "scan:ballast"
        || name == "scan:asphalt_02"
}

fn moves(entity: Entity, parents: &Query<&ChildOf>, names: &Query<&Name>) -> bool {
    parents.iter_ancestors(entity).any(|ancestor| {
        names
            .get(ancestor)
            .is_ok_and(|name| matches!(name.as_str(), "Train" | "StreetCar" | "LooseCable"))
    })
}

/// Adds each model's meshes to its year's survey as they load. Plants let the rain through, and the
/// train does not stay.
fn survey(
    loaded: Query<(Entity, &GltfMaterialName, &Mesh3d, &GlobalTransform), Added<GltfMaterialName>>,
    eras: Query<&Era>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    meshes: Res<Assets<Mesh>>,
    mut surveys: ResMut<Surveys>,
    mut images: ResMut<Assets<Image>>,
) {
    for (entity, name, mesh, place) in &loaded {
        let Some(era) = era_of(entity, &eras, &parents) else {
            continue;
        };
        if matches!(
            name.0.as_str(),
            "leaf" | "cards" | "groundcover" | "foliage" | "shade"
        ) || moves(entity, &parents, &names)
        {
            continue;
        }
        if let Some(mesh) = meshes.get(&mesh.0) {
            surveys.0[era.age() as usize].add(mesh, place, is_ground(&name.0));
        }
    }
    for survey in &mut surveys.0 {
        survey.publish(&mut images);
    }
}

/// Swaps each painted or printed surface of 2026 for the same with grime. Lights keep their own
/// material, which `power.rs` dims, and the train stays clean: grime laid by where things are would
/// slide over it.
fn soil(
    mut commands: Commands,
    surveys: Res<Surveys>,
    grain: Res<Grain>,
    loaded: Query<
        (
            Entity,
            &GltfMaterialName,
            &Mesh3d,
            &MeshMaterial3d<StandardMaterial>,
        ),
        Added<GltfMaterialName>,
    >,
    eras: Query<&Era>,
    parents: Query<&ChildOf>,
    names: Query<&Name>,
    looks: Res<Assets<StandardMaterial>>,
    mut grimy: ResMut<Assets<Grimy>>,
    mut made: Local<HashMap<AssetId<StandardMaterial>, Handle<Grimy>>>,
) {
    for (entity, name, mesh, look) in &loaded {
        if era_of(entity, &eras, &parents) != Some(Era::Now) {
            continue;
        }
        // Printed faces are cleaned more often than paint.
        let strength = match name.0.as_str() {
            "paint" | "scan:corrugated_iron" | "scan:concrete_floor" => 1.0,
            "print" => 0.45,
            _ => continue,
        };
        let Some(base) = looks
            .get(&look.0)
            .filter(|base| base.emissive.luminance() <= 0.0 && !moves(entity, &parents, &names))
        else {
            continue;
        };
        let material = made
            .entry(look.0.id())
            .or_insert_with(|| {
                grimy.add(Grimy {
                    base: base.clone(),
                    extension: surveys.0[0].grime(&grain, strength),
                })
            })
            .clone();
        draw_with(&mut commands, entity, mesh, look, material);
    }
}
