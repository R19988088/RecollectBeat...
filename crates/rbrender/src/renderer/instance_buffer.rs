//! CPU staging data and GPU storage for one frame's instanced quads.

use std::mem::size_of;

use bytemuck::cast_slice;

use super::Instance;

/// Rotating upload targets hide the previous frame's GPU reads from this frame's
/// `bufferSubData`. Reusing one buffer made WebGL wait for the prior draw before
/// every dynamic instance upload. 64 slots cover roughly 33 ms at the 1920 Hz
/// stress target, so a busy compositor queue does not immediately wrap back to a
/// buffer that the GPU is still reading.
pub(super) const BUFFER_SLOTS: usize = 64;

pub(super) struct InstanceBuffer {
    buffers: [wgpu::Buffer; BUFFER_SLOTS],
    slot: usize,
    capacity: usize,
    data: Vec<Instance>,
}

impl InstanceBuffer {
    pub(super) fn new(device: &wgpu::Device, capacity: usize) -> Self {
        Self {
            buffers: std::array::from_fn(|_| create_buffer(device, capacity)),
            slot: 0,
            capacity,
            data: Vec::with_capacity(capacity),
        }
    }

    pub(super) fn clear(&mut self) {
        self.data.clear();
    }

    pub(super) fn data_mut(&mut self) -> &mut Vec<Instance> {
        &mut self.data
    }

    pub(super) fn instances(&self) -> &[Instance] {
        &self.data
    }

    pub(super) fn len(&self) -> usize {
        self.data.len()
    }

    pub(super) fn capacity(&self) -> usize {
        self.capacity
    }

    pub(super) fn slot(&self) -> usize {
        self.slot
    }

    pub(super) fn advance_slot(&mut self) {
        self.slot = (self.slot + 1) % BUFFER_SLOTS;
    }

    /// Grow the storage buffer when a frame contains more instances than the current capacity.
    /// Returns whether a new GPU buffer was created, so caches that upload into its prefix can
    /// invalidate their upload state.
    pub(super) fn ensure_capacity(&mut self, device: &wgpu::Device) -> bool {
        if self.data.len() <= self.capacity {
            return false;
        }
        self.capacity = self.data.len().next_power_of_two();
        self.buffers = std::array::from_fn(|_| create_buffer(device, self.capacity));
        self.slot = 0;
        if self.data.capacity() < self.capacity {
            self.data.reserve(self.capacity - self.data.capacity());
        }
        true
    }

    pub(super) fn upload_dynamic(&self, queue: &wgpu::Queue, background_len: usize) {
        if self.data.len() <= background_len {
            return;
        }
        queue.write_buffer(
            &self.buffers[self.slot],
            (background_len * size_of::<Instance>()) as u64,
            cast_slice(&self.data[background_len..]),
        );
    }

    pub(super) fn buffer(&self) -> &wgpu::Buffer {
        &self.buffers[self.slot]
    }
}

fn create_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rbviewer instances"),
        size: (capacity * size_of::<Instance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
