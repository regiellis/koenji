//! The part of running compute shaders that every simulation repeats.

use std::borrow::Cow;

use bevy::{
    prelude::*,
    render::render_resource::{
        BindGroupLayoutDescriptor, CachedComputePipelineId, CachedPipelineState, ComputePipeline,
        ComputePipelineDescriptor, PipelineCache,
    },
    shader::ShaderCacheError,
};

/// Compute pipelines made from one shader file, in the order their entry points were given.
pub struct Kernels {
    shader: &'static str,
    pipelines: Vec<CachedComputePipelineId>,
}

impl Kernels {
    pub fn queue(
        cache: &PipelineCache,
        assets: &AssetServer,
        shader: &'static str,
        layout: &BindGroupLayoutDescriptor,
        entry_points: &[&'static str],
    ) -> Self {
        let file = assets.load(shader);
        let pipelines = entry_points
            .iter()
            .map(|&entry| {
                cache.queue_compute_pipeline(ComputePipelineDescriptor {
                    label: Some(entry.into()),
                    layout: vec![layout.clone()],
                    shader: file.clone(),
                    entry_point: Some(Cow::from(entry)),
                    ..default()
                })
            })
            .collect();
        Self { shader, pipelines }
    }

    /// The pipelines, once every one of them has compiled.
    ///
    /// A shader that fails to compile would otherwise leave the simulation silently standing still.
    pub fn ready<'a>(&self, cache: &'a PipelineCache) -> Option<Vec<&'a ComputePipeline>> {
        self.pipelines
            .iter()
            .map(|&id| {
                if let CachedPipelineState::Err(error) = cache.get_compute_pipeline_state(id)
                    && !matches!(error, ShaderCacheError::ShaderNotLoaded(_))
                {
                    panic!("assets/{}: {error}", self.shader);
                }
                cache.get_compute_pipeline(id)
            })
            .collect()
    }
}
