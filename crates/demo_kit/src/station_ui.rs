use bevy::{
    diagnostic::{DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    prelude::*,
    text::LetterSpacing,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

use crate::{cover::Loading, panel::filming};

const BARS: usize = 86;

const INK: Color = Color::srgb(0.965, 0.953, 0.929);
pub const AMBER: Color = Color::srgb(1.0, 0.808, 0.569);
pub const PAPER: Color = Color::srgb(1.0, 0.976, 0.922);
const GLASS: Color = Color::srgba(0.067, 0.078, 0.071, 0.675);
pub const EDGE: Color = Color::srgba(1.0, 1.0, 1.0, 0.19);
const MINT: Color = Color::srgb(0.522, 0.859, 0.627);

#[derive(Resource, Copy, Clone)]
pub struct StationUi {
    pub fonts: &'static str,
    pub prompt: &'static str,
    pub lead: Option<(&'static str, Color)>,
    pub keys: &'static [(&'static str, &'static str)],
}

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Reading;

#[derive(Resource, Default)]
pub struct StatLine(pub &'static str);

impl Plugin for StationUi {
    fn build(&self, app: &mut App) {
        app.insert_resource(*self)
            .init_resource::<StatLine>()
            .add_systems(PreStartup, load_type)
            .add_systems(Startup, (spawn_guide, spawn_stats))
            .add_systems(
                Update,
                (
                    (show_guide, show_stats.in_set(Reading)),
                    fade.in_set(Fading),
                )
                    .chain(),
            );
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Fading;

// Each demo packages the subset its labels need.
#[derive(Resource, Clone)]
pub struct Type {
    pub regular: Handle<Font>,
    pub bold: Handle<Font>,
}

fn load_type(ui: Res<StationUi>, mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Type {
        regular: assets.load(format!("{}/NotoSansJP-Regular.otf", ui.fonts)),
        bold: assets.load(format!("{}/NotoSansJP-Bold.otf", ui.fonts)),
    });
}

#[derive(Component)]
pub struct Fade {
    pub shown: bool,
    pub opacity: f32,
    pub most: f32,
    pub seconds: f32,
}

impl Fade {
    pub fn hidden(seconds: f32) -> Self {
        Self {
            shown: false,
            opacity: 0.0,
            most: 1.0,
            seconds,
        }
    }
}

#[derive(Component, Clone, Copy, Default)]
pub struct Base {
    pub background: Option<Color>,
    pub border: Option<Color>,
    pub text: Option<Color>,
}

pub fn words(
    text: impl Into<String>,
    font: &Handle<Font>,
    size: f32,
    colour: Color,
    spacing_em: f32,
) -> impl Bundle {
    (
        Text::new(text),
        TextFont::from_font_size(size).with_font(font.clone()),
        TextColor(colour),
        LetterSpacing::Px(size * spacing_em),
        Base {
            text: Some(colour),
            ..default()
        },
    )
}

pub fn boxed(node: Node, background: Color, border: Option<Color>) -> impl Bundle {
    (
        node,
        BackgroundColor(background),
        BorderColor::all(border.unwrap_or(Color::NONE)),
        Base {
            background: Some(background),
            border,
            text: None,
        },
    )
}

fn pane(node: Node) -> impl Bundle {
    (
        boxed(
            Node {
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(7)),
                ..node
            },
            GLASS,
            Some(EDGE),
        ),
        BoxShadow::new(
            Color::srgba(0.0, 0.0, 0.0, 0.13),
            px(0),
            px(2),
            px(0),
            px(20),
        ),
    )
}

fn key(name: &str, font: &Handle<Font>, colour: Color) -> impl Bundle {
    (
        boxed(
            Node {
                padding: UiRect::axes(px(5), px(2)),
                margin: UiRect::right(px(6)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            Color::NONE,
            Some(colour.with_alpha(0.5)),
        ),
        children![words(name, font, 11.0, colour, 0.09)],
    )
}

pub fn across(top: Option<f32>, bottom: Option<f32>) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(0),
        right: px(0),
        top: top.map_or(Val::Auto, px),
        bottom: bottom.map_or(Val::Auto, px),
        justify_content: JustifyContent::Center,
        ..default()
    }
}

#[derive(Component)]
pub struct Guide;

#[derive(Component)]
pub struct LeadKey;

#[derive(Component)]
pub struct LeadText;
fn spawn_guide(ui: Res<StationUi>, mut commands: Commands, type_: Res<Type>) {
    let (regular, bold) = (&type_.regular, &type_.bold);
    let item = |name: &'static str, what: &'static str| {
        (
            Node {
                align_items: AlignItems::Center,
                ..default()
            },
            children![
                key(name, regular, INK),
                words(what, regular, 12.0, INK, 0.06)
            ],
        )
    };
    let mouse = (
        boxed(
            Node {
                width: px(13),
                height: px(19),
                border: UiRect::all(px(1.4)),
                border_radius: BorderRadius::all(px(9)),
                margin: UiRect::right(px(9)),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Color::NONE,
            Some(Color::WHITE),
        ),
        children![boxed(
            Node {
                width: px(2),
                height: px(5),
                margin: UiRect::top(px(2)),
                border_radius: BorderRadius::all(px(2)),
                ..default()
            },
            Color::WHITE,
            None,
        )],
    );

    commands
        .spawn((
            Guide,
            Fade::hidden(0.3),
            Visibility::Hidden,
            across(None, Some(28.0)),
            GlobalZIndex(10),
        ))
        .with_children(|root| {
            root.spawn(pane(Node {
                align_items: AlignItems::Center,
                column_gap: px(21),
                padding: UiRect::axes(px(17), px(10)),
                ..default()
            }))
            .with_children(|row| {
                let aligned = || Node {
                    align_items: AlignItems::Center,
                    ..default()
                };
                if let Some((name, accent)) = ui.lead {
                    row.spawn((
                        LeadKey,
                        aligned(),
                        children![
                            key(name, regular, accent),
                            (LeadText, words("", regular, 12., accent, 0.06))
                        ],
                    ));
                }
                row.spawn((
                    aligned(),
                    children![mouse, words(ui.prompt, bold, 12., INK, 0.06)],
                ));
                for &(name, what) in ui.keys {
                    row.spawn(item(name, what));
                }
            });
        });
}

pub fn show_guide(
    loading: Res<Loading>,
    cursor: Single<&CursorOptions, With<PrimaryWindow>>,
    mut guide: Single<&mut Fade, With<Guide>>,
) {
    guide.shown = !filming() && !loading.is_hiding() && cursor.grab_mode == CursorGrabMode::None;
}
#[derive(Component)]
struct Stats;

#[derive(Component)]
struct Rate;

#[derive(Component)]
struct Readings;

#[derive(Component)]
struct Bar(usize);

fn spawn_stats(mut commands: Commands, type_: Res<Type>) {
    let mono = Handle::<Font>::default();
    let bars = commands
        .spawn(boxed(
            Node {
                height: px(26),
                margin: UiRect::new(px(0), px(0), px(2), px(6)),
                align_items: AlignItems::End,
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            Color::srgba(0.02, 0.035, 0.027, 0.52),
            None,
        ))
        .with_children(|graph| {
            for i in 0..BARS {
                graph.spawn((
                    Bar(i),
                    boxed(
                        Node {
                            width: px(2),
                            height: px(0),
                            ..default()
                        },
                        MINT.with_alpha(0.8),
                        None,
                    ),
                ));
            }
            graph.spawn(boxed(
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    right: px(0),
                    top: px(13),
                    height: px(1),
                    ..default()
                },
                Color::srgba(1.0, 1.0, 1.0, 0.18),
                None,
            ));
        })
        .id();
    commands
        .spawn((
            Stats,
            Fade::hidden(0.25),
            Visibility::Hidden,
            GlobalZIndex(10),
            pane(Node {
                position_type: PositionType::Absolute,
                // Below the frame rate every demo shows, which `just rate` reads.
                left: px(12),
                top: px(40),
                min_width: px(196),
                flex_direction: FlexDirection::Column,
                padding: UiRect::new(px(12), px(12), px(9), px(10)),
                ..default()
            }),
        ))
        .with_children(|stats| {
            stats.spawn((
                Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::End,
                    column_gap: px(12),
                    margin: UiRect::bottom(px(4)),
                    ..default()
                },
                children![
                    (Rate, words("-- FPS", &type_.bold, 15.0, AMBER, 0.02)),
                    words(
                        "Vulkan · Solari · DLSS",
                        &type_.regular,
                        10.0,
                        Color::srgb(0.722, 0.761, 0.733),
                        0.04
                    ),
                ],
            ));
            stats.spawn((
                Readings,
                words("", &mono, 11.0, Color::srgb(0.914, 0.922, 0.902), 0.0),
            ));
        })
        .insert_children(1, &[bars]);
}

fn show_stats(
    keys: Res<ButtonInput<KeyCode>>,
    diagnostics: Res<DiagnosticsStore>,
    extra: Res<StatLine>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut stats: Single<&mut Fade, With<Stats>>,
    mut rate: Single<&mut Text, (With<Rate>, Without<Readings>)>,
    mut readings: Single<&mut Text, (With<Readings>, Without<Rate>)>,
    mut bars: Query<(&Bar, &mut Node)>,
) {
    if keys.just_pressed(KeyCode::KeyP) {
        stats.shown = !stats.shown;
    }
    if filming() {
        stats.shown = false;
    }
    if !stats.shown {
        return;
    }
    let frame_time = diagnostics.get(&FrameTimeDiagnosticsPlugin::FRAME_TIME);
    let fps = diagnostics
        .get(&FrameTimeDiagnosticsPlugin::FPS)
        .and_then(|fps| fps.smoothed());
    if let Some(fps) = fps {
        rate.0 = format!("{fps:.0} FPS");
    }
    let milliseconds = frame_time.and_then(|time| time.smoothed()).unwrap_or(0.0);
    let size = window.physical_size();
    readings.0 = format!(
        "Frame  {milliseconds:>9.2} ms\nRes    {:>12}{}",
        format!("{}x{}", size.x, size.y),
        extra.0
    );
    // The line marks the frame budget at 60 Hz.
    let times: Vec<f64> = frame_time
        .map(|time| time.values().copied().collect())
        .unwrap_or_default();
    for (bar, mut node) in &mut bars {
        let back = BARS - 1 - bar.0;
        let time = times.len().checked_sub(1 + back).map_or(0.0, |i| times[i]);
        node.height = px((time / (1000.0 / 60.0) * 13.0).min(26.0) as f32);
    }
}

fn fade(
    real: Res<Time<Real>>,
    mut roots: Query<(Entity, &mut Fade, &mut Visibility)>,
    children: Query<&Children>,
    mut parts: Query<(
        &Base,
        Option<&mut BackgroundColor>,
        Option<&mut BorderColor>,
        Option<&mut TextColor>,
    )>,
) {
    let step = real.delta_secs().min(1.0 / 30.0);
    for (root, mut fade, mut visibility) in &mut roots {
        let goal = if fade.shown { fade.most } else { 0.0 };
        if fade.opacity == goal {
            continue;
        }
        let rate = step / fade.seconds.max(1e-3);
        fade.opacity = if goal > fade.opacity {
            (fade.opacity + rate).min(goal)
        } else {
            (fade.opacity - rate).max(goal)
        };
        visibility.set_if_neq(if fade.opacity > 0.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let opacity = fade.opacity;
        for part in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok((base, background, border, text)) = parts.get_mut(part) else {
                continue;
            };
            let faded = |colour: Color| colour.with_alpha(colour.alpha() * opacity);
            if let (Some(colour), Some(mut background)) = (base.background, background) {
                background.0 = faded(colour);
            }
            if let (Some(colour), Some(mut border)) = (base.border, border) {
                *border = BorderColor::all(faded(colour));
            }
            if let (Some(colour), Some(mut text)) = (base.text, text) {
                text.0 = faded(colour);
            }
        }
    }
}
