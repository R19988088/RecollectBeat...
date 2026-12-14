//! Synchronized renderer diagnostics and wgpu error callbacks.

use std::sync::{Arc, Mutex};

use log::{error, warn};

#[derive(Clone)]
pub(super) struct DiagnosticsHandle {
    state: Arc<Mutex<Diagnostics>>,
}

/// Counters for the most recently submitted playfield frame.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FrameDiagnostics {
    /// Contiguous animation batches after coalescing by role and sampled frame.
    pub(super) animation_runs: usize,
    /// Animation batches containing exactly one instance.
    pub(super) animation_single_runs: usize,
    /// Instances covered by animation batches.
    pub(super) animation_instances: usize,
    /// `draw` calls issued by the ordinary quad path.
    pub(super) ordinary_quad_draw_calls: usize,
    /// Draw calls issued by the frame-coherent animation batch path.
    pub(super) animation_batch_draws: usize,
    /// Vertices uploaded for the frame-coherent animation batch path.
    pub(super) animation_batch_vertices: usize,
}

#[derive(Debug, Default)]
struct Diagnostics {
    render_errors: u32,
    last_surface_error: Option<String>,
    uncaptured_errors: u32,
    last_uncaptured_error: Option<String>,
    device_lost: bool,
    device_lost_message: Option<String>,
}

impl DiagnosticsHandle {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let state = Arc::new(Mutex::new(Diagnostics::default()));

        let uncaptured_state = Arc::clone(&state);
        device.on_uncaptured_error(Arc::new(move |error| {
            if let Ok(mut diagnostics) = uncaptured_state.lock() {
                diagnostics.uncaptured_errors = diagnostics.uncaptured_errors.saturating_add(1);
                diagnostics.last_uncaptured_error = Some(error.to_string());
            }
            error!("wgpu uncaptured error: {error}");
        }));

        let lost_state = Arc::clone(&state);
        device.set_device_lost_callback(move |reason, message| {
            if let Ok(mut diagnostics) = lost_state.lock() {
                diagnostics.device_lost = true;
                diagnostics.device_lost_message = Some(format!("{reason:?}: {message}"));
            }
            error!("wgpu device lost ({reason:?}): {message}");
        });

        Self { state }
    }

    pub(super) fn record_surface_error(&self, message: &str) {
        let mut should_log = false;
        if let Ok(mut diagnostics) = self.state.lock() {
            should_log = diagnostics.last_surface_error.as_deref() != Some(message);
            diagnostics.render_errors = diagnostics.render_errors.saturating_add(1);
            diagnostics.last_surface_error = Some(message.to_owned());
        }
        if should_log {
            warn!("wgpu surface: {message}");
        }
    }

    pub(super) fn json(
        &self,
        frame_instances: usize,
        peak_frame_instances: usize,
        instance_capacity: usize,
        frame: FrameDiagnostics,
    ) -> String {
        let Ok(diagnostics) = self.state.lock() else {
            return serde_json::json!({"error": "diagnostics lock poisoned"}).to_string();
        };
        serde_json::json!({
            "render_errors": diagnostics.render_errors,
            "last_surface_error": diagnostics.last_surface_error,
            "uncaptured_errors": diagnostics.uncaptured_errors,
            "last_uncaptured_error": diagnostics.last_uncaptured_error,
            "device_lost": diagnostics.device_lost,
            "device_lost_message": diagnostics.device_lost_message,
            "frame_instances": frame_instances,
            "peak_frame_instances": peak_frame_instances,
            "instance_capacity": instance_capacity,
            "animation_runs": frame.animation_runs,
            "animation_single_runs": frame.animation_single_runs,
            "animation_instances": frame.animation_instances,
            "ordinary_quad_draw_calls": frame.ordinary_quad_draw_calls,
            "animation_batch_draws": frame.animation_batch_draws,
            "animation_batch_vertices": frame.animation_batch_vertices,
        })
        .to_string()
    }
}
