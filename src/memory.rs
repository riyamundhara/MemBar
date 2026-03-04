// src/memory.rs

// Use libc for all mach-related functions and types
use libc::{
    c_int, integer_t, mach_msg_type_number_t, vm_statistics64_data_t,
    HOST_VM_INFO64, KERN_SUCCESS, vm_page_size,
    host_statistics64, sysctl, CTL_HW, size_t
};
use std::mem::size_of;

// `libc::mach_host_self` is deprecated in the `libc` crate. We still need the Mach symbol on
// macOS, so declare it ourselves to avoid the deprecation warning without bringing `mach2` back.
unsafe extern "C" {
    fn mach_host_self() -> libc::mach_port_t;
}

// HW_MEMSIZE constant for sysctl - gets physical memory size
const HW_MEMSIZE: c_int = 24;

#[derive(Debug, Default, Clone)]
pub struct MemoryData {
    pub total: u64,
    pub used: u64,
    pub free: u64,
    pub active: u64,
    pub wired: u64,
    pub compressed: u64,
    pub pressure: f64,
    pub swap_used: u64,
}

impl MemoryData {
    pub fn usage_percentage(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.used as f64 / self.total as f64
        }
    }
    
    pub fn active_percentage(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.active as f64 / self.total as f64
        }
    }
    
    pub fn wired_percentage(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.wired as f64 / self.total as f64
        }
    }
    
    pub fn compressed_percentage(&self) -> f64 {
        if self.total == 0 {
            0.0
        } else {
            self.compressed as f64 / self.total as f64
        }
    }
}

pub fn get_memory_info() -> Option<MemoryData> {
    let mut stats: vm_statistics64_data_t = unsafe { std::mem::zeroed() };
    let mut count = std::mem::size_of::<vm_statistics64_data_t>() as mach_msg_type_number_t
        / std::mem::size_of::<integer_t>() as mach_msg_type_number_t;

    // This code now uses the correctly imported functions and types.
    let result = unsafe {
        host_statistics64(
            mach_host_self(),
            HOST_VM_INFO64,                      // from libc
            &mut stats as *mut _ as *mut integer_t, // from libc
            &mut count,                          // from libc
        )
    };

    if result != KERN_SUCCESS as c_int {
        eprintln!("Error calling host_statistics64");
        return None;
    }

    // Use the vm_page_size static from libc.
    let page_size = unsafe { vm_page_size } as u64;

    // Get the actual total physical memory using sysctl (accurate on macOS)
    let mut total: u64 = 0;
    let mut len: size_t = size_of::<u64>();
    let mut mib = [CTL_HW, HW_MEMSIZE];
    
    let sysctl_result = unsafe {
        sysctl(
            mib.as_mut_ptr(),
            2,
            &mut total as *mut _ as *mut _,
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };

    if sysctl_result != 0 {
        eprintln!("Error calling sysctl for memory size");
        return None;
    }

    let free = stats.free_count as u64 * page_size;
    let active = stats.active_count as u64 * page_size;
    let _inactive = stats.inactive_count as u64 * page_size;
    let wired = stats.wire_count as u64 * page_size;
    let compressed = stats.compressor_page_count as u64 * page_size;
    let _external = stats.external_page_count as u64 * page_size;
    let _purgeable = stats.purgeable_count as u64 * page_size;
    let internal = stats.internal_page_count as u64 * page_size;

    // Activity Monitor's exact calculation:
    // "App Memory" = Internal + Purgeable (but we use active + inactive - external for compatibility)
    // For most accurate: Internal is the actual app memory
    // "Memory Used" = Internal + Wired + Compressed
    let used = internal + wired + compressed;
    
    // Calculate memory pressure (simple approximation based on free memory)
    let pressure = 1.0 - (free as f64 / total as f64);
    let pressure = (pressure * 100.0).min(100.0);
    
    // Get swap usage (xsu_used from vm_swapusage struct)
    // For now, we'll set it to 0 as getting swap info requires additional syscalls
    let swap_used = 0;

    Some(MemoryData {
        total,
        used,
        free,
        active,
        wired,
        compressed,
        pressure,
        swap_used,
    })
}