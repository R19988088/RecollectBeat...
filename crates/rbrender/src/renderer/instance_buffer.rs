//! CPU staging data and GPU storage for one frame's instanced quads.

use std::mem::size_of;

use bytemuck::{cast_slice, Pod, Zeroable};
use half::f16;

use super::Instance;

/// Rotating upload targets hide the previous frame's GPU reads from this frame's
/// `bufferSubData`. Reusing one buffer made WebGL wait for the prior draw before
/// every dynamic instance upload. 64 slots cover roughly 33 ms at the 1920 Hz
/// stress target, so a busy compositor queue does not immediately wrap back to a
/// buffer that the GPU is still reading.
pub(super) const BUFFER_SLOTS: usize = 64;

/// Compact GPU-side view of an [`Instance`].
///
/// Animation ids and ticks stay CPU-only, colours and the corner radius use half floats, and
/// flags share their word with the radius. This cuts each upload from 80 to 52 bytes and the
/// vertex layout from six attributes to four without changing the instance-building code.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(super) struct GpuInstance {
    pub(super) placement: [f32; 4],
    pub(super) bounds: [f32; 4],
    pub(super) color: [u32; 2],
    pub(super) radius_flags: u32,
    pub(super) transform: [u32; 2],
}

impl GpuInstance {
    pub(super) const IDENTITY: Self = Self {
        placement: [0.0, 0.0, 1.0, 1.0],
        bounds: [0.0; 4],
        color: [0x3c003c00; 2],
        radius_flags: 0,
        transform: [0x3c00_0000, 0],
    };
}

impl From<&Instance> for GpuInstance {
    fn from(instance: &Instance) -> Self {
        debug_assert_eq!(instance.flags & !0xffff, 0);
        let pair = |a: f32, b: f32| {
            u32::from(f16::from_f32(a).to_bits()) | (u32::from(f16::from_f32(b).to_bits()) << 16)
        };
        Self {
            placement: [
                instance.center[0],
                instance.center[1],
                instance.half[0],
                instance.half[1],
            ],
            bounds: [
                instance.uv_min[0],
                instance.uv_min[1],
                instance.uv_max[0],
                instance.uv_max[1],
            ],
            color: [
                pair(instance.color[0], instance.color[1]),
                pair(instance.color[2], instance.color[3]),
            ],
            radius_flags: (u32::from(f16::from_f32(instance.radius).to_bits()) << 16)
                | instance.flags,
            transform: [
                pair(instance.rotation_sin, instance.rotation_cos),
                pair(instance.perspective[0], instance.perspective[1]),
            ],
        }
    }
}

pub(super) fn pack_instances(instances: &[Instance], out: &mut Vec<GpuInstance>) {
    out.clear();
    out.extend(instances.iter().map(GpuInstance::from));
}

pub(super) struct InstanceBuffer {
    buffers: [wgpu::Buffer; BUFFER_SLOTS],
    slot: usize,
    capacity: usize,
    data: Vec<Instance>,
    gpu_data: Vec<GpuInstance>,
}

impl InstanceBuffer {
    pub(super) fn new(device: &wgpu::Device, capacity: usize) -> Self {
        Self {
            buffers: std::array::from_fn(|_| create_buffer(device, capacity)),
            slot: 0,
            capacity,
            data: Vec::with_capacity(capacity),
            gpu_data: Vec::with_capacity(capacity),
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
        if self.gpu_data.capacity() < self.capacity {
            self.gpu_data
                .reserve(self.capacity - self.gpu_data.capacity());
        }
        true
    }

    pub(super) fn upload_dynamic(&mut self, queue: &wgpu::Queue, background_len: usize) {
        if self.data.len() <= background_len {
            return;
        }
        pack_instances(&self.data[background_len..], &mut self.gpu_data);
        queue.write_buffer(
            &self.buffers[self.slot],
            (background_len * size_of::<GpuInstance>()) as u64,
            cast_slice(&self.gpu_data),
        );
    }

    pub(super) fn buffer(&self) -> &wgpu::Buffer {
        &self.buffers[self.slot]
    }
}

fn create_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rbviewer instances"),
        size: (capacity * size_of::<GpuInstance>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_instance_is_compact_and_preserves_hot_fields() {
        assert_eq!(size_of::<GpuInstance>(), 52);
        let instance = Instance {
            center: [12.0, -4.0],
            half: [8.0, 6.0],
            color: [1.0, 0.5, 0.25, 0.75],
            radius: 3.5,
            uv_min: [0.125, 0.25],
            uv_max: [0.5, 0.75],
            flags: 0x1234,
            rotation_sin: 0.6,
            rotation_cos: 0.8,
            perspective: [-0.2, 0.1],
            animation_id: 7,
            animation_tick: 9,
        };
        let packed = GpuInstance::from(&instance);
        assert_eq!(packed.placement, [12.0, -4.0, 8.0, 6.0]);
        assert_eq!(packed.bounds, [0.125, 0.25, 0.5, 0.75]);
        assert_eq!(
            packed.color.map(|word| {
                [
                    f16::from_bits(word as u16),
                    f16::from_bits((word >> 16) as u16),
                ]
            }),
            [
                [f16::from_f32(1.0), f16::from_f32(0.5)],
                [f16::from_f32(0.25), f16::from_f32(0.75)],
            ]
        );
        assert_eq!(packed.radius_flags & 0xffff, instance.flags);
        assert_eq!(
            f16::from_bits((packed.radius_flags >> 16) as u16),
            f16::from_f32(instance.radius)
        );
        assert_eq!(
            packed.transform.map(|word| {
                [
                    f16::from_bits(word as u16),
                    f16::from_bits((word >> 16) as u16),
                ]
            }),
            [
                [f16::from_f32(0.6), f16::from_f32(0.8)],
                [f16::from_f32(-0.2), f16::from_f32(0.1)],
            ]
        );
    }
}
