//! The sky and its sun: an evening now, and the summer of 2126.

use std::f32::consts::{PI, TAU};

use bevy::{
    light::{EnvironmentMapLight, Skybox},
    prelude::*,
    render::{RenderApp, extract_resource::ExtractResource, render_resource::TextureUsages},
};
use demo_kit::sky::{cubemap, panorama};

use crate::era::{Era, Live, Turning};

/// A sky photograph and the sun in it.
struct Day {
    photograph: &'static str,
    to_sun: Vec3,
    /// The sun in the photograph: the fraction across, and the angle up in radians.
    photographed_sun: Vec2,
    /// Luminance in cd/m² of one unit in the photograph.
    luminance: f32,
    /// Sunlight square on, in lux.
    sun_lux: f32,
    sun_colour: Vec3,
}

const EVENING: Day = Day {
    photograph: "qwantani_sunrise_puresky",
    // Where the original puts its sun: 14 degrees up, ahead and to the right.
    to_sun: Vec3::new(0.55, 0.245, -0.8),
    photographed_sun: Vec2::new(0.600_34, 0.0383),
    // Puts 7,500 lux of sky on level ground, about what a clear evening gives.
    luminance: 2_200.0,
    // The photograph's own sun is clipped, so its strength comes from a clear evening with the sun
    // at this height.
    sun_lux: 30_000.0,
    sun_colour: Vec3::new(1.0, 0.62, 0.33),
};

/// The original's summer of 2126, behind the right shoulder. Measured from the photograph, whose sun
/// is whole: 48 degrees up, 3.1 units of light on level ground from the sun and 1.7 from the sky.
const SUMMER: Day = Day {
    photograph: "kloofendal_48d_partly_cloudy_puresky",
    to_sun: Vec3::new(0.729, 1.0, 0.534),
    photographed_sun: Vec2::new(0.595, 0.836),
    // Puts 92,000 lux of sun square on, as a clear summer noon does, and so 37,000 of sky on level
    // ground.
    luminance: 22_000.0,
    sun_lux: 92_000.0,
    sun_colour: Vec3::new(0.987, 1.0, 0.911),
};

fn day() -> &'static Day {
    day_in(Era::live())
}

fn day_in(era: Era) -> &'static Day {
    match era {
        Era::Now => &EVENING,
        Era::Ruins => &SUMMER,
    }
}

/// Luminance in cd/m² of one unit of the sky's light.
pub fn luminance() -> f32 {
    day().luminance
}

/// Square-on sunlight in units of `luminance()`.
pub fn sunlight() -> Vec3 {
    let Day {
        sun_colour,
        sun_lux,
        luminance,
        ..
    } = day();
    sun_colour / LinearRgba::from_vec3(*sun_colour).luminance() * sun_lux / luminance
}

pub fn direction_to_sun() -> Vec3 {
    day().to_sun.normalize()
}

#[derive(Resource, ExtractResource, Clone)]
#[extract_app(RenderApp)]
pub struct Sky {
    /// The live year's photograph, as it was taken.
    pub photograph: Handle<Image>,
    /// Each year's, 2026 first.
    years: [Handle<Image>; 2],
    /// What hangs over the station now. `hole.rs` paints it, and everything is lit by it.
    pub live: Handle<Image>,
}

/// Both years' photographs, while they load.
#[derive(Resource)]
struct Photographs([Handle<Image>; 2]);

pub struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, rise).add_systems(
            Update,
            (
                hang_sky.run_if(resource_exists::<Photographs>),
                follow_year
                    .after(Turning)
                    .run_if(resource_exists::<Sky>)
                    .run_if(resource_changed::<Live>),
            ),
        );
    }
}

fn rise(mut commands: Commands, assets: Res<AssetServer>) {
    let load = |era| {
        let photograph = day_in(era).photograph;
        assets.load(format!("koenji/scans/{photograph}/{photograph}.hdr"))
    };
    commands.insert_resource(Photographs([load(Era::Now), load(Era::Ruins)]));
    let Day {
        sun_lux,
        sun_colour,
        ..
    } = day();
    commands.spawn((
        DirectionalLight {
            illuminance: *sun_lux,
            color: LinearRgba::from_vec3(
                sun_colour / LinearRgba::from_vec3(*sun_colour).luminance(),
            )
            .into(),
            // Solari traces shadows itself.
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::default().looking_to(-direction_to_sun(), Vec3::Y),
    ));
}

/// Where a world direction lands on the photograph. Its sun is lower than ours, so the sky is raised
/// to meet it, less and less toward the zenith.
fn photographed_at(day: &Day, direction: Vec3) -> Vec2 {
    let (sun, photographed_sun) = (day.to_sun.normalize(), day.photographed_sun);
    let (height, sun_height) = (direction.y.clamp(-1.0, 1.0).asin(), sun.y.asin());
    let toward_zenith = ((height - sun_height) / (PI / 2.0 - sun_height)).clamp(0.0, 1.0);
    let raised = (sun_height - photographed_sun.y)
        * (1.0 - toward_zenith * toward_zenith * (3.0 - 2.0 * toward_zenith));
    let around = direction.z.atan2(direction.x) - sun.z.atan2(sun.x);
    Vec2::new(
        (photographed_sun.x + around / TAU).rem_euclid(1.0),
        0.5 - (height - raised) / PI,
    )
}

fn hang_sky(
    mut commands: Commands,
    photographs: Res<Photographs>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<Camera3d>>,
) {
    if photographs
        .0
        .iter()
        .any(|photograph| images.get(photograph).is_none())
    {
        return;
    }
    let years = [Era::Now, Era::Ruins].map(|era| {
        let day = day_in(era);
        let sky = {
            let light = panorama(
                images
                    .get(&photographs.0[era.age() as usize])
                    .expect("loaded"),
            );
            cubemap(|direction| light(photographed_at(day, direction)))
        };
        images.add(sky)
    });
    let photograph = years[Era::live().age() as usize].clone();
    let mut live = images.get(&photograph).expect("just made").clone();
    live.data = None;
    live.texture_descriptor.usage |= TextureUsages::STORAGE_BINDING;
    let live = images.add(live);
    commands.entity(*camera).insert((
        Skybox {
            image: Some(live.clone()),
            brightness: luminance(),
            ..default()
        },
        EnvironmentMapLight {
            diffuse_map: live.clone(),
            specular_map: live.clone(),
            intensity: luminance(),
            ..default()
        },
    ));
    commands.insert_resource(Sky {
        photograph,
        years,
        live,
    });
    commands.remove_resource::<Photographs>();
}

/// Hangs the live year's sky, as bright as it was.
fn follow_year(
    live: Res<Live>,
    mut sky: ResMut<Sky>,
    camera: Single<(&mut Skybox, &mut EnvironmentMapLight)>,
) {
    sky.photograph = sky.years[live.0.age() as usize].clone();
    let (mut skybox, mut light) = camera.into_inner();
    skybox.brightness = luminance();
    light.intensity = luminance();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_comes_from_the_sun_in_the_sky() {
        let at = photographed_at(day(), direction_to_sun());
        let photographed_sun = day().photographed_sun;
        assert!((at.x - photographed_sun.x).abs() < 1e-4);
        assert!((at.y - (0.5 - photographed_sun.y / PI)).abs() < 1e-4);
    }
}
