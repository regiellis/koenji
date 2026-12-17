use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use bevy::{
    asset::LoadState,
    prelude::*,
    render::{Render, RenderApp, RenderSystems, render_resource::PipelineCache},
    text::LineHeight,
    world_serialization::WorldAssetRoot,
};

use crate::station_ui::{Fade, Type, boxed, words};

const SETTLE: u32 = 40;
const FADE: f32 = 0.65;

const GROUND: Color = Color::srgb(0.078, 0.09, 0.09);

#[derive(Resource, Copy, Clone)]
pub struct LoadingSign {
    pub line: &'static str,
    pub number: &'static str,
    pub name: &'static str,
    pub clock: &'static str,
    pub caption: &'static str,
    pub accent: Color,
    pub width: f32,
    pub visible: bool,
}

impl Plugin for LoadingSign {
    fn build(&self, app: &mut App) {
        let building = Building::default();
        app.insert_resource(*self)
            .insert_resource(building.clone())
            .init_resource::<Loading>()
            .add_systems(Startup, (spawn, hold_time))
            .add_systems(
                Update,
                (watch, fade.after(crate::station_ui::Fading)).chain(),
            );
        app.sub_app_mut(RenderApp)
            .insert_resource(building)
            .add_systems(Render, count.in_set(RenderSystems::Cleanup));
    }
}

#[derive(Resource, Clone, Default)]
struct Building(Arc<AtomicUsize>);

#[derive(Resource, Default)]
pub struct Loading {
    ready: u32,
    built: bool,
    has_lifted: bool,
    done: f32,
    most_pictures: usize,
    most_pipelines: usize,
}

impl Loading {
    // A hidden cover still holds time while shaders compile.
    pub fn is_hiding(&self) -> bool {
        !self.has_lifted
    }

    pub fn is_building(&self) -> bool {
        !self.built
    }
}

#[derive(Component)]
struct Cover;

#[derive(Component)]
struct Progress;

fn count(cache: Res<PipelineCache>, building: Res<Building>) {
    building
        .0
        .store(cache.waiting_pipelines().count(), Ordering::Relaxed);
}

fn spawn(sign: Res<LoadingSign>, mut commands: Commands, type_: Res<Type>) {
    let (regular, bold) = (&type_.regular, &type_.bold);
    let side = |justify| Node {
        flex_grow: 1.0,
        flex_basis: px(0),
        justify_content: justify,
        ..default()
    };
    commands.spawn((
        Cover,
        if sign.visible {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        },
        Fade {
            shown: sign.visible,
            opacity: if sign.visible { 1.0 } else { 0.0 },
            most: 1.0,
            seconds: FADE,
        },
        boxed(
            Node {
                width: percent(100),
                height: percent(100),
                position_type: PositionType::Absolute,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            GROUND,
            None,
        ),
        GlobalZIndex(1000),
        children![(
            Node {
                width: px(sign.width),
                flex_direction: FlexDirection::Column,
                row_gap: px(13),
                ..default()
            },
            children![
                (
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: px(13),
                        ..default()
                    },
                    children![
                        (
                            side(JustifyContent::End),
                            children![(
                                boxed(
                                    Node {
                                        width: px(40),
                                        height: px(40),
                                        border: UiRect::all(px(3)),
                                        border_radius: BorderRadius::all(px(6)),
                                        flex_direction: FlexDirection::Column,
                                        align_items: AlignItems::Center,
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    Color::NONE,
                                    Some(sign.accent),
                                ),
                                children![
                                    (
                                        words(sign.line, bold, 12.0, Color::WHITE, 0.0),
                                        LineHeight::Px(13.0)
                                    ),
                                    (
                                        words(sign.number, bold, 17.0, Color::WHITE, 0.0),
                                        LineHeight::Px(17.0)
                                    ),
                                ],
                            )],
                        ),
                        (
                            words(sign.name, bold, 34.0, Color::WHITE, 0.035),
                            LineHeight::Px(40.0)
                        ),
                        (
                            side(JustifyContent::Start),
                            children![words(
                                sign.clock,
                                bold,
                                12.0,
                                Color::srgb(0.816, 0.82, 0.812),
                                0.12
                            )],
                        ),
                    ],
                ),
                (
                    boxed(
                        Node {
                            height: px(3),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        Color::srgb(0.259, 0.267, 0.263),
                        None,
                    ),
                    children![(
                        Progress,
                        boxed(
                            Node {
                                width: percent(0),
                                height: percent(100),
                                ..default()
                            },
                            sign.accent,
                            None,
                        ),
                    )],
                ),
                (
                    Node {
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    children![words(
                        sign.caption,
                        regular,
                        12.0,
                        Color::srgb(0.784, 0.796, 0.784),
                        0.18
                    )],
                ),
            ],
        )],
    ));
}

fn hold_time(mut time: ResMut<Time<Virtual>>) {
    time.pause();
}

fn watch(
    mut loading: ResMut<Loading>,
    assets: Res<AssetServer>,
    roots: Query<&WorldAssetRoot>,
    materials: Res<Assets<StandardMaterial>>,
    building: Res<Building>,
    real: Res<Time<Real>>,
    mut progress: Single<&mut Node, With<Progress>>,
    mut cover: Single<&mut Fade, With<Cover>>,
    mut time: ResMut<Time<Virtual>>,
) {
    if !loading.is_hiding() {
        return;
    }
    let models = roots
        .iter()
        .filter(|root| assets.is_loaded_with_dependencies(&root.0))
        .count();
    let pictures = materials
        .iter()
        .flat_map(|(_, material)| {
            [
                &material.base_color_texture,
                &material.normal_map_texture,
                &material.metallic_roughness_texture,
                &material.emissive_texture,
            ]
        })
        .flatten()
        .filter(|picture| {
            matches!(
                assets.get_load_state(picture.id()),
                Some(LoadState::Loading)
            )
        })
        .count();
    let pipelines = building.0.load(Ordering::Relaxed);
    let has_models = models == roots.iter().len();
    let is_ready = has_models && pictures == 0 && pipelines == 0;
    loading.ready = if is_ready { loading.ready + 1 } else { 0 };
    loading.built |= is_ready;

    // Reserve the last stretch for stable frames after the last pipeline.
    loading.most_pictures = loading.most_pictures.max(pictures);
    loading.most_pipelines = loading.most_pipelines.max(pipelines);
    let rest = |left: usize, most: usize| 1.0 - left as f32 / most.max(1) as f32;
    let done = models as f32 / roots.iter().len().max(1) as f32 * 0.5
        + f32::from(u8::from(has_models))
            * (rest(pictures, loading.most_pictures) * 0.2
                + rest(pipelines, loading.most_pipelines) * 0.2
                + loading.ready as f32 / SETTLE as f32 * 0.1);
    let goal = loading.done.max(done);
    // The original eases the line over a quarter of a second.
    loading.done += (goal - loading.done) * (real.delta_secs() / 0.24).min(1.0);
    progress.width = percent(loading.done * 100.0);

    if loading.ready >= SETTLE {
        loading.has_lifted = true;
        cover.shown = false;
        time.unpause();
    }
}

fn fade(
    loading: Res<Loading>,
    mut commands: Commands,
    cover: Single<(Entity, &Fade), With<Cover>>,
) {
    let (entity, fade) = cover.into_inner();
    if !fade.shown && fade.opacity <= 0.0 && !loading.is_hiding() {
        commands.entity(entity).despawn();
    }
}
