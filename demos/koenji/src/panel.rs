//! What the panel changes about the station.

use bevy::prelude::*;
use demo_kit::panel::{Control, PanelPlugin};

use crate::era::{Era, Live, Travel, Turning};

#[derive(Resource, Clone, Copy)]
pub struct Settings {
    /// Thickness of the evening haze: 1 is the look the demo opens with.
    pub haze: f32,
    /// Camera exposure, EV at ISO 100.
    pub ev: f32,
    /// How much the walker's steps move the view: 1 is a real head, 0 holds it still.
    pub bob: f32,
}

const CONTROLS: &[Control<Settings>] = &[
    Control("Haze", 0.0..=4.0, |s| &mut s.haze),
    Control("Exposure (EV)", 7.0..=16.0, |s| &mut s.ev),
    Control("Head bob", 0.0..=2.0, |s| &mut s.bob),
];

/// Exposure for the evening of 2026 and the summer of 2126. A summer noon is eight times as bright
/// as the evening, less the shade of the roof.
const EXPOSURES: [f32; 2] = [10.9, 13.1];

/// Each year's exposure, as last set.
#[derive(Resource)]
struct Exposures([f32; 2]);

/// Keeps the exposure set for the year being left, and takes up the one for the year arrived in.
fn expose_for_the_year(
    live: Res<Live>,
    mut settings: ResMut<Settings>,
    mut exposures: ResMut<Exposures>,
    mut was: Local<Option<Era>>,
) {
    let now = live.0;
    let Some(before) = was.replace(now) else {
        return;
    };
    if before != now {
        exposures.0[before.age() as usize] = settings.ev;
        settings.ev = exposures.0[now.age() as usize];
    }
}

pub struct StationPanel;

impl Plugin for StationPanel {
    fn build(&self, app: &mut App) {
        app.insert_resource(Settings {
            haze: 1.0,
            ev: EXPOSURES[Era::live().age() as usize],
            bob: 1.0,
        })
        .insert_resource(Exposures(EXPOSURES))
        .add_systems(Update, expose_for_the_year.after(Turning))
            .add_plugins(PanelPlugin {
                keys: "Tab: panel  click: look around  Esc: let go  WASD: walk  Shift: faster  C: crouch  T: years  H: black hole",
                buttons: &[&[
                    ("Black hole", |world| {
                        world.resource_mut::<crate::hole::Event>().toggle();
                    }),
                    ("Switch years", |world| {
                        world.write_message(Travel::Cross);
                    }),
                ]],
                controls: CONTROLS,
            });
    }
}
