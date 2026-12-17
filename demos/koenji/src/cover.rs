use bevy::prelude::*;
pub use demo_kit::cover::Loading;
use demo_kit::cover::LoadingSign;

pub struct CoverPlugin;
impl Plugin for CoverPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(LoadingSign {
            line: "JC",
            number: "07",
            name: "Kōenji",
            clock: "17:24",
            caption: "TOKYO\u{3000}/\u{3000}LOADING…",
            accent: Color::srgb(0.965, 0.514, 0.204),
            width: 340.,
            visible: true,
        });
    }
}
