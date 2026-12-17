use crate::era::{Era, Live, Travel, Year};
use bevy::prelude::*;
use demo_kit::{
    panel::filming,
    station_ui::{
        AMBER, EDGE, Fade, Fading, Guide, LeadKey, LeadText, PAPER, Reading, StatLine, StationUi,
        Type, across, boxed, show_guide, words,
    },
};

const LINGER: f32 = 2.15;
pub struct UiPlugin;
impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(StationUi {
            fonts: "koenji/fonts",
            prompt: "Click to start",
            lead: Some(("T", AMBER)),
            keys: &[
                ("WASD", "Move"),
                ("Shift", "Walk faster"),
                ("C", "Crouch"),
                ("R", "Restart"),
                ("M", "Mute"),
                ("P", "Stats"),
                ("H", "Black hole"),
                ("Tab", "Settings"),
            ],
        })
        .add_systems(Startup, (spawn_date, spawn_way_back))
        .add_systems(
            Update,
            (
                destination,
                cross_on_click,
                show_date,
                show_way_back.after(show_guide),
            )
                .before(Fading),
        )
        .add_systems(Update, year_reading.before(Reading));
    }
}

fn year_reading(live: Res<Live>, mut extra: ResMut<StatLine>) {
    if live.is_changed() || extra.is_added() {
        extra.0 = match live.0 {
            Era::Now => "\nYear           2026",
            Era::Ruins => "\nYear           2126",
        };
    }
}

fn destination(year: Res<Year>, mut destination: Single<&mut Text, With<LeadText>>) {
    let words = match year.bound_for {
        Era::Now => "Travel to 2126",
        Era::Ruins => "Back to 2026",
    };
    if destination.0 != words {
        destination.0 = words.into();
    }
}

fn cross_on_click(mut commands: Commands, buttons: Query<Entity, Added<LeadKey>>) {
    for button in &buttons {
        commands.entity(button).observe(
            |_: On<PointerClick>, mut travel: MessageWriter<Travel>| {
                travel.write(Travel::Cross);
            },
        );
    }
}

#[derive(Component)]
struct Date;

#[derive(Component)]
struct YearNumber;

#[derive(Component)]
struct EraName;

fn spawn_date(mut commands: Commands, type_: Res<Type>) {
    commands.spawn((
        Date,
        Fade {
            most: 0.94,
            ..Fade::hidden(0.62)
        },
        Visibility::Hidden,
        across(Some(28.0), None),
        GlobalZIndex(10),
        children![(
            Node {
                align_items: AlignItems::Center,
                column_gap: px(15),
                ..default()
            },
            children![
                (
                    YearNumber,
                    // The default face is Fira Mono, so the digits keep still as they count.
                    words("2026", &Handle::default(), 28.0, PAPER, 0.13),
                    TextShadow {
                        offset: Vec2::new(0.0, 2.0),
                        color: Color::srgba(0.0, 0.0, 0.0, 0.7),
                    },
                ),
                (
                    boxed(
                        Node {
                            border: UiRect::left(px(1)),
                            padding: UiRect::new(px(15), px(0), px(3), px(3)),
                            ..default()
                        },
                        Color::NONE,
                        Some(PAPER.with_alpha(0.67)),
                    ),
                    children![(
                        EraName,
                        words("Present day", &type_.regular, 13.0, PAPER, 0.21),
                        TextShadow {
                            offset: Vec2::new(0.0, 2.0),
                            color: Color::srgba(0.0, 0.0, 0.0, 0.7),
                        },
                    )],
                ),
            ],
        )],
    ));
}

fn show_date(
    year: Res<Year>,
    mut date: Single<&mut Fade, With<Date>>,
    mut number: Single<&mut Text, (With<YearNumber>, Without<EraName>)>,
    mut name: Single<&mut Text, (With<EraName>, Without<YearNumber>)>,
) {
    date.shown = !filming() && (year.is_crossing() || year.settled < LINGER);
    let shown = format!("{}", 2026 + (year.age * 100.0).round() as i32);
    if number.0 != shown {
        number.0 = shown;
    }
    let era = if year.age >= 1.0 {
        "100 years later"
    } else if year.age <= 0.0 {
        "Present day"
    } else {
        "Kōenji"
    };
    if name.0 != era {
        name.0 = era.into();
    }
}

#[derive(Component)]
struct WayBack;

fn spawn_way_back(mut commands: Commands, type_: Res<Type>) {
    let bold = &type_.bold;
    commands.spawn((
        WayBack,
        Fade::hidden(0.3),
        Visibility::Hidden,
        across(None, Some(28.0)),
        GlobalZIndex(10),
        children![(
            boxed(
                Node {
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(px(18), px(11)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::all(px(7)),
                    ..default()
                },
                Color::srgba(0.063, 0.09, 0.075, 0.88),
                Some(EDGE),
            ),
            children![
                words("Press", bold, 15.0, PAPER, 0.04),
                (
                    boxed(
                        Node {
                            width: px(27),
                            height: px(27),
                            margin: UiRect::axes(px(8), px(0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            border_radius: BorderRadius::all(px(5)),
                            ..default()
                        },
                        AMBER,
                        None,
                    ),
                    BoxShadow::new(Color::srgb(0.714, 0.494, 0.278), px(0), px(2), px(0), px(0)),
                    children![words("T", bold, 16.0, Color::srgb(0.133, 0.09, 0.055), 0.0)],
                ),
                words("to return to 2026", bold, 15.0, PAPER, 0.04),
            ],
        )],
    ));
}

fn show_way_back(
    year: Res<Year>,
    live: Res<Live>,
    guide: Single<&Fade, (With<Guide>, Without<WayBack>)>,
    mut hint: Single<&mut Fade, With<WayBack>>,
    mut has_gone_back: Local<bool>,
) {
    if year.crossings > 0 && live.0 == Era::Now {
        *has_gone_back = true;
    }
    hint.shown = !filming()
        && !guide.shown
        && !*has_gone_back
        && year.crossings > 0
        && live.0 == Era::Ruins
        && !year.is_crossing();
}
