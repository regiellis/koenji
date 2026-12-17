//! The tuning panel every demo shares: rows of buttons, sliders bound to a resource, and the frame
//! rate. Tab shows it.

use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    ecs::component::Mutable,
    feathers::{
        FeathersPlugins,
        controls::{FeathersButton, FeathersSlider},
        dark_theme::create_dark_theme,
        display::{caption, label_small},
        theme::{ThemeBackgroundColor, UiTheme},
        tokens::{self, semantic},
    },
    prelude::*,
    ui_widgets::{Activate, SliderPrecision, SliderValue, ValueChange},
};

/// One slider: its label, its range, and the setting it drives.
pub struct Control<S>(
    pub &'static str,
    pub std::ops::RangeInclusive<f32>,
    pub fn(&mut S) -> &mut f32,
);

/// A labelled button and what pressing it does to the world.
pub type Button = (&'static str, fn(&mut World));

/// A panel whose sliders read and write the resource `S`. Change `S` anywhere and they follow.
pub struct PanelPlugin<S: 'static> {
    /// The line of key bindings at the top.
    pub keys: &'static str,
    pub buttons: &'static [&'static [Button]],
    pub controls: &'static [Control<S>],
}

#[derive(Resource)]
struct Contents<S: 'static> {
    keys: &'static str,
    buttons: &'static [&'static [Button]],
    controls: &'static [Control<S>],
}

impl<S: Resource<Mutability = Mutable> + Copy> Plugin for PanelPlugin<S> {
    fn build(&self, app: &mut App) {
        app.add_plugins((FeathersPlugins, FrameTimeDiagnosticsPlugin::default()))
            .insert_resource(theme())
            .insert_resource(Contents {
                keys: self.keys,
                buttons: self.buttons,
                controls: self.controls,
            })
            .add_systems(Startup, spawn_panel::<S>)
            .add_systems(
                Update,
                (
                    toggle_panel,
                    follow_settings::<S>.run_if(resource_changed::<S>),
                    show_frame_rate.run_if(|| !filming()),
                ),
            );
    }
}

/// Whether the demo was started with the word `film`, which keeps text off the picture.
pub fn filming() -> bool {
    asked("film")
}

/// Whether a word was given on the command line.
pub fn asked(word: &str) -> bool {
    std::env::args().skip(1).any(|argument| argument == word)
}

/// The stock dark widgets in the colours KARA.md sets.
fn theme() -> UiTheme {
    let primary = Srgba::rgb_u8(0xDC, 0xDD, 0xDE);
    let pane = Srgba::rgb_u8(0x24, 0x25, 0x28);
    let accent = Srgba::rgb_u8(0xD9, 0x96, 0x3B);

    let mut props = create_dark_theme();
    props.semantic_base.extend([
        (semantic::SURFACE_WINDOW, pane.with_alpha(0.92).into()),
        (semantic::TEXT_DEFAULT, primary.into()),
        // The value is printed across the slider's bar, so the bar is darkened to keep it readable.
        (semantic::FILL_ACCENT_DEFAULT, pane.mix(&accent, 0.5).into()),
        (semantic::FILL_ACCENT_HOVER, pane.mix(&accent, 0.6).into()),
        (semantic::FOCUS_RING, accent.into()),
    ]);
    UiTheme(props)
}

#[derive(Component)]
struct Panel;

/// Index into the panel's controls.
#[derive(Component)]
struct ControlIndex(usize);

#[derive(Component)]
struct FrameRate;

fn spawn_panel<S: Resource<Mutability = Mutable> + Copy>(
    mut commands: Commands,
    contents: Res<Contents<S>>,
    settings: Res<S>,
) {
    commands.spawn((
        FrameRate,
        Text::default(),
        TextFont::from_font_size(14.0),
        Node {
            position_type: PositionType::Absolute,
            left: px(12),
            top: px(12),
            ..default()
        },
    ));

    let panel = commands
        .spawn((
            Panel,
            // Tab brings the controls in over the scene.
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                right: px(12),
                top: px(12),
                width: px(320),
                padding: px(8).all(),
                row_gap: px(2),
                flex_direction: FlexDirection::Column,
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            ThemeBackgroundColor(tokens::WINDOW_BG),
        ))
        .id();
    commands
        .spawn_scene(label_small(contents.keys))
        .insert(ChildOf(panel));

    for buttons in contents.buttons {
        let row = commands
            .spawn((
                Node {
                    column_gap: px(4),
                    margin: UiRect::vertical(px(2)),
                    ..default()
                },
                ChildOf(panel),
            ))
            .id();
        for &(name, press) in *buttons {
            commands
                .spawn_scene(bsn! {
                    @FeathersButton { @caption: bsn! { @caption(name) } }
                    Node { flex_grow: 1.0 }
                })
                .insert(ChildOf(row))
                .observe(move |_: On<Activate>, mut commands: Commands| {
                    commands.queue(press);
                });
        }
    }

    let mut settings = *settings;
    for (index, Control(name, range, field)) in contents.controls.iter().enumerate() {
        let row = commands
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    ..default()
                },
                ChildOf(panel),
            ))
            .id();
        let label = commands
            .spawn((
                Node {
                    width: px(112),
                    flex_shrink: 0.0,
                    ..default()
                },
                ChildOf(row),
            ))
            .id();
        commands
            .spawn_scene(label_small(*name))
            .insert(ChildOf(label));

        let value = *field(&mut settings);
        let (min, max) = (*range.start(), *range.end());
        commands
            .spawn_scene(bsn! {
                @FeathersSlider { @min: min, @max: max }
                SliderValue(value)
                SliderPrecision(2)
            })
            .insert((ChildOf(row), ControlIndex(index)))
            .observe(tune::<S>);
    }
}

fn tune<S: Resource<Mutability = Mutable> + Copy>(
    change: On<ValueChange<f32>>,
    sliders: Query<&ControlIndex>,
    contents: Res<Contents<S>>,
    mut settings: ResMut<S>,
) -> Result {
    let Control(_, _, field) = &contents.controls[sliders.get(change.source)?.0];
    *field(&mut settings) = change.value;
    Ok(())
}

fn follow_settings<S: Resource<Mutability = Mutable> + Copy>(
    settings: Res<S>,
    contents: Res<Contents<S>>,
    sliders: Query<(Entity, &ControlIndex, &SliderValue)>,
    mut commands: Commands,
) {
    let mut settings = *settings;
    for (slider, index, shown) in &sliders {
        let value = *(contents.controls[index.0].2)(&mut settings);
        if shown.0 != value {
            commands.entity(slider).insert(SliderValue(value));
        }
    }
}

fn toggle_panel(keys: Res<ButtonInput<KeyCode>>, mut panel: Single<&mut Visibility, With<Panel>>) {
    if keys.just_pressed(KeyCode::Tab) {
        panel.toggle_inherited_hidden();
    }
}

fn show_frame_rate(
    diagnostics: Res<DiagnosticsStore>,
    mut text: Single<&mut Text, With<FrameRate>>,
) {
    let rate = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|fps| fps.smoothed());
    if let Some(rate) = rate {
        text.0 = format!("FPS {rate:.0}");
    }
}
