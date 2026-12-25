use super::pages::Map;
use ash::{ext::external_memory_host as host, vk};
use std::{fs::File, os::fd::AsRawFd, sync::Arc};
use wgpu::hal::{api::Vulkan, vulkan};

const PAGE: u64 = 4096;

pub fn open(
    adapter: &wgpu::Adapter,
    wanted: &wgpu::DeviceDescriptor,
) -> Option<(wgpu::Device, wgpu::Queue)> {
    let opened = {
        let card = unsafe { adapter.as_hal::<Vulkan>() }?;
        let known = card.physical_device_capabilities();
        if !known.supports_extension(host::NAME) {
            return None;
        }
        unsafe {
            card.open_with_callback(
                wanted.required_features,
                &wanted.required_limits,
                &wanted.memory_hints,
                Some(Box::new(|with| with.extensions.push(host::NAME))),
            )
        }
        .ok()?
    };
    unsafe { adapter.create_device_from_hal(opened, wanted) }.ok()
}

struct Lent {
    device: ash::Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    _map: Arc<Map>,
}

impl Drop for Lent {
    fn drop(&mut self) {
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

fn settled(file: &File, size: usize) -> bool {
    let file = file.as_raw_fd();
    unsafe {
        let mut place = std::mem::zeroed::<libc::statfs>();
        libc::fstatfs(file, &mut place) == 0
            && place.f_type == libc::TMPFS_MAGIC
            && libc::posix_fallocate(file, 0, size as libc::off_t) == 0
    }
}

pub fn lend(device: &wgpu::Device, map: &Arc<Map>, file: &File) -> Option<wgpu::Buffer> {
    let (lent, size) = {
        let card = unsafe { device.as_hal::<Vulkan>() }?;
        let known = card.enabled_device_extensions().contains(&host::NAME);
        if !known || !settled(file, map.bytes().len()) {
            return None;
        }
        import(&card, map)?
    };
    let buffer = lent.buffer;
    let done = Box::new(move || drop(lent));
    let wanted = wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    };
    Some(unsafe {
        let buffer = vulkan::Buffer::from_raw_externally_owned(buffer, done);
        device.create_buffer_from_hal::<Vulkan>(buffer, &wanted)
    })
}

fn import(card: &vulkan::Device, map: &Arc<Map>) -> Option<(Lent, u64)> {
    let handle = vk::ExternalMemoryHandleTypeFlags::HOST_ALLOCATION_EXT;
    let (instance, device) = (card.shared_instance().raw_instance(), card.raw_device());
    let physical = card.raw_physical_device();
    let mut rules = vk::PhysicalDeviceExternalMemoryHostPropertiesEXT::default();
    let mut known = vk::PhysicalDeviceProperties2::default().push_next(&mut rules);
    unsafe { instance.get_physical_device_properties2(physical, &mut known) };
    if rules.min_imported_host_pointer_alignment > PAGE {
        return None;
    }
    let bytes = map.bytes();
    let size = (bytes.len() as u64).next_multiple_of(PAGE);
    let start = bytes.as_ptr().cast_mut().cast();
    let mut reach = vk::MemoryHostPointerPropertiesEXT::default();
    let ask = host::Device::new(instance, device);
    let ask = ask.fp().get_memory_host_pointer_properties_ext;
    unsafe { ask(device.handle(), handle, start, &mut reach) }
        .result()
        .ok()?;
    let mut outside = vk::ExternalMemoryBufferCreateInfo::default().handle_types(handle);
    let wanted = vk::BufferCreateInfo::default()
        .size(size)
        .usage(vk::BufferUsageFlags::TRANSFER_SRC)
        .push_next(&mut outside);
    let mut lent = Lent {
        device: device.clone(),
        buffer: unsafe { device.create_buffer(&wanted, None) }.ok()?,
        memory: vk::DeviceMemory::null(),
        _map: map.clone(),
    };
    let needs = unsafe { device.get_buffer_memory_requirements(lent.buffer) };
    let kinds = unsafe { instance.get_physical_device_memory_properties(physical) };
    let coherent = vk::MemoryPropertyFlags::HOST_COHERENT;
    let kinds = kinds.memory_types_as_slice().iter().enumerate();
    let (kind, _) = kinds
        .filter(|(i, _)| needs.memory_type_bits & reach.memory_type_bits & 1 << i != 0)
        .find(|(_, kind)| kind.property_flags.contains(coherent))?;
    if needs.size > size {
        return None;
    }
    let mut from = vk::ImportMemoryHostPointerInfoEXT::default()
        .handle_type(handle)
        .host_pointer(start);
    let wanted = vk::MemoryAllocateInfo::default()
        .allocation_size(size)
        .memory_type_index(kind as u32)
        .push_next(&mut from);
    unsafe {
        lent.memory = device.allocate_memory(&wanted, None).ok()?;
        device
            .bind_buffer_memory(lent.buffer, lent.memory, 0)
            .ok()?;
    }
    Some((lent, size))
}
