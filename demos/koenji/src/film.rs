//! The picture of a crossing between the years: a still of the year being left, kept on the GPU as
//! `era.rs` asks, and the front that sweeps it away to the live view, in assets/koenji/film.wesl.
//! Both run over the finished picture, after the denoiser and the shock.

use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

use bevy::{
    core_pipeline::{
        Core3dSystems, FullscreenShader, fullscreen_material::fullscreen_material_system,
        prepass::ViewPrepassTextures, schedule::Core3d, tonemapping::tonemapping,
    },
    prelude::*,
    render::{
        RenderApp, RenderStartup,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, texture_2d, texture_depth_2d, uniform_buffer},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        texture::GpuImage,
        view::ViewTarget,
    },
};

use crate::{
    era::{Era, Stills, Year},
    moss::Erosion,
    shock::Shock,
};

const SHADER: &str = "koenji/film.wesl";
/// The format of the picture of a camera with `Hdr`, which Solari's needs.
const PICTURE: TextureFormat = TextureFormat::Rgba16Float;
/// The camera's near plane, in metres, as `main.rs` sets it.
pub const NEAR: f32 = 0.045;

pub struct FilmPlugin;

/// The render pass that draws the still and the front, for passes that must come after it.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Developing;

impl Plugin for FilmPlugin {
    fn build(&self, app: &mut App) {
        let taken = app.world().resource::<Stills>().taken.clone();
        app.add_plugins(ExtractResourcePlugin::<Film>::default())
            .add_systems(PostUpdate, roll.run_if(resource_exists::<Erosion>));
        app.sub_app_mut(RenderApp)
            .insert_resource(Taken(taken))
            .add_systems(RenderStartup, queue)
            .add_systems(
                Core3d,
                film.in_set(Core3dSystems::PostProcess)
                    .in_set(Developing)
                    .after(tonemapping)
                    .after(fullscreen_material_system::<Shock>),
            );
    }
}

/// Mirrors `Front` in assets/koenji/film.wesl.
#[derive(ShaderType, Clone, Copy, Default)]
struct Front {
    age: f32,
    seconds: f32,
    aspect: f32,
    near: f32,
    still_is_ruins: f32,
}

/// What the render world is to do with the picture this frame.
#[derive(Resource, ExtractResource, Clone)]
#[extract_app(RenderApp)]
struct Film {
    /// The still asked for last.
    still: u32,
    /// Whether the front is crossing the picture.
    is_sweeping: bool,
    front: Front,
    erosion: Handle<Image>,
}

/// The last still the render world took, shared with `era.rs`.
#[derive(Resource)]
struct Taken(Arc<AtomicU32>);

fn roll(
    mut commands: Commands,
    time: Res<Time>,
    year: Res<Year>,
    stills: Res<Stills>,
    erosion: Res<Erosion>,
    camera: Single<&Camera>,
) {
    let aspect = camera
        .logical_viewport_size()
        .map_or(16.0 / 9.0, |size| size.x / size.y.max(1.0));
    // The still is of the year the walk is leaving, which is the one it is not bound for.
    let still_is_ruins = year.bound_for != Era::Ruins;
    commands.insert_resource(Film {
        still: stills.asked,
        is_sweeping: year.is_crossing() && stills.taken.load(Ordering::Acquire) >= stills.asked,
        front: Front {
            age: year.age,
            seconds: time.elapsed_secs_wrapped(),
            aspect,
            near: NEAR,
            still_is_ruins: f32::from(u8::from(still_is_ruins)),
        },
        erosion: erosion.0.clone(),
    });
}

/// The render world's half: the two passes and where they keep the still.
#[derive(Resource)]
struct Pipelines {
    capture_layout: BindGroupLayoutDescriptor,
    sweep_layout: BindGroupLayoutDescriptor,
    capture: CachedRenderPipelineId,
    sweep: CachedRenderPipelineId,
    sampler: Sampler,
}

/// The still, and how far away each of its pixels is.
#[derive(Resource)]
struct Kept {
    colour: TextureView,
    distance: TextureView,
    size: Extent3d,
}

fn queue(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    assets: Res<AssetServer>,
    fullscreen: Res<FullscreenShader>,
    device: Res<RenderDevice>,
) {
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    let capture_layout = BindGroupLayoutDescriptor::new(
        "film_capture",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                picture(),
                sampler(SamplerBindingType::Filtering),
                texture_depth_2d(),
                uniform_buffer::<Front>(false),
            ),
        ),
    );
    let sweep_layout = BindGroupLayoutDescriptor::new(
        "film_sweep",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::FRAGMENT,
            (
                picture(),
                sampler(SamplerBindingType::Filtering),
                texture_depth_2d(),
                uniform_buffer::<Front>(false),
                picture(),
                texture_2d(TextureSampleType::Float { filterable: false }),
                picture(),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    let shader: Handle<Shader> = assets.load(SHADER);
    let target = |format| {
        Some(ColorTargetState {
            format,
            blend: None,
            write_mask: ColorWrites::ALL,
        })
    };
    let pipeline = |label: &'static str, layout: &BindGroupLayoutDescriptor, targets| {
        cache.queue_render_pipeline(RenderPipelineDescriptor {
            label: Some(label.into()),
            layout: vec![layout.clone()],
            vertex: fullscreen.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: shader.clone(),
                entry_point: Some(label.trim_start_matches("film_").to_owned().into()),
                targets,
                ..default()
            }),
            ..default()
        })
    };
    let capture = pipeline(
        "film_capture",
        &capture_layout,
        vec![target(PICTURE), target(TextureFormat::R32Float)],
    );
    let sweep = pipeline("film_sweep", &sweep_layout, vec![target(PICTURE)]);
    commands.insert_resource(Pipelines {
        capture_layout,
        sweep_layout,
        capture,
        sweep,
        sampler: device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        }),
    });
}

/// Holds the still the size of the picture, made again if the window changes size.
fn keep<'a>(device: &RenderDevice, kept: &'a mut Option<Kept>, size: Extent3d) -> &'a Kept {
    if kept.as_ref().is_none_or(|kept| kept.size != size) {
        let make = |label, format| {
            device
                .create_texture(&TextureDescriptor {
                    label: Some(label),
                    size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format,
                    usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
                .create_view(&TextureViewDescriptor::default())
        };
        *kept = Some(Kept {
            colour: make("film_still", PICTURE),
            distance: make("film_still_distance", TextureFormat::R32Float),
            size,
        });
    }
    kept.as_ref().expect("just made")
}

#[allow(clippy::too_many_arguments)]
fn film(
    view: ViewQuery<(&ViewTarget, &ViewPrepassTextures)>,
    film: Option<Res<Film>>,
    pipelines: Option<Res<Pipelines>>,
    taken: Res<Taken>,
    images: Res<RenderAssets<GpuImage>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut kept: Local<Option<Kept>>,
    mut ctx: RenderContext,
) {
    let (Some(film), Some(pipelines)) = (film, pipelines) else {
        return;
    };
    let wants_still = film.still > taken.0.load(Ordering::Acquire);
    if !wants_still && !film.is_sweeping {
        return;
    }
    let (target, prepass) = view.into_inner();
    let (Some(depth), Some(capture), Some(sweep)) = (
        prepass.depth_only_view(),
        cache.get_render_pipeline(pipelines.capture),
        cache.get_render_pipeline(pipelines.sweep),
    ) else {
        return;
    };
    let mut uniform = UniformBuffer::from(film.front);
    uniform.write_buffer(&device, &queue);
    let still = keep(&device, &mut kept, target.main_texture().size());

    if wants_still {
        let group = device.create_bind_group(
            "film_capture",
            &cache.get_bind_group_layout(&pipelines.capture_layout),
            &BindGroupEntries::sequential((
                target.main_texture_view(),
                &pipelines.sampler,
                depth,
                &uniform,
            )),
        );
        let attachment = |view| {
            Some(RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: Operations::default(),
            })
        };
        let mut pass = ctx
            .command_encoder()
            .begin_render_pass(&RenderPassDescriptor {
                label: Some("film_capture"),
                color_attachments: &[attachment(&still.colour), attachment(&still.distance)],
                ..default()
            });
        pass.set_pipeline(capture);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        taken.0.store(film.still, Ordering::Release);
        return;
    }

    let Some(erosion) = images.get(&film.erosion) else {
        return;
    };
    let post_process = target.post_process_write();
    let group = device.create_bind_group(
        "film_sweep",
        &cache.get_bind_group_layout(&pipelines.sweep_layout),
        &BindGroupEntries::sequential((
            post_process.source,
            &pipelines.sampler,
            depth,
            &uniform,
            &still.colour,
            &still.distance,
            &erosion.texture_view,
            &erosion.sampler,
        )),
    );
    let mut pass = ctx
        .command_encoder()
        .begin_render_pass(&RenderPassDescriptor {
            label: Some("film_sweep"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: post_process.destination,
                depth_slice: None,
                resolve_target: None,
                ops: Operations::default(),
            })],
            ..default()
        });
    pass.set_pipeline(sweep);
    pass.set_bind_group(0, &group, &[]);
    pass.draw(0..3, 0..1);
}
