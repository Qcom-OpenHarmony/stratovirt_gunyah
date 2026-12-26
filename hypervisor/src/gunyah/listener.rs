// Copyright (c) 2026 OnePlus Pad 3 Pro OHOS Port Contributors.
// SPDX-License-Identifier: MulanPSL-2.0

//! AddressSpace listener for Gunyah: maps guest private RAM via `LEND`,
//! shared DMA pools (`swiotlb`) via `SHARE`, and VirtIO kick registers via `GUNYAH_FN_IOEVENTFD`.

use std::collections::BTreeMap;
use std::mem::size_of;
use std::os::unix::io::AsRawFd;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{bail, Context, Result};
use log::{debug, info, warn};
use vmm_sys_util::ioctl::ioctl_with_ref;

use super::sys::*;
use super::GunyahVmFd;
use address_space::{
    AddressAttr, AddressRange, AddressSpaceError, FlatRange, Listener, ListenerReqType,
    RegionIoEventFd, RegionType,
};
use util::{num_ops::round_down, unix::host_page_size};

/// Main guest RAM on Qualcomm SM8850 Gunyah starts at 0x8000_0000.
pub const GUNYAH_RAM_BASE: u64 = 0x8000_0000;
/// Gunyah VMMIO / shared DMA pool aperture lower bound (never map GPA 0x0!).
pub const GUNYAH_SHARED_MIN_GPA: u64 = 0x1000_0000;
/// Gunyah VMMIO / shared DMA pool aperture upper bound (below GICv3 redist @ 0x3fed_0000).
pub const GUNYAH_SHARED_MAX_GPA: u64 = 0x3f00_0000;

pub struct GunyahMemoryListener {
    vm_fd: Arc<GunyahVmFd>,
    next_label: AtomicU32,
    mapped_regions: Mutex<BTreeMap<u64, u64>>,
    enabled: bool,
}

impl GunyahMemoryListener {
    pub fn new(vm_fd: Arc<GunyahVmFd>) -> Self {
        Self {
            vm_fd,
            next_label: AtomicU32::new(0),
            mapped_regions: Mutex::new(BTreeMap::new()),
            enabled: false,
        }
    }

    fn align_mem_slot(range: AddressRange, alignment: u64) -> Result<AddressRange> {
        let aligned_addr = range
            .base
            .align_up(alignment)
            .with_context(|| AddressSpaceError::AddrAlignUp(range.base.raw_value(), alignment))?;

        let aligned_size = range
            .size
            .checked_sub(aligned_addr.offset_from(range.base))
            .and_then(|sz| round_down(sz, alignment))
            .filter(|&sz| sz > 0_u64)
            .with_context(|| {
                format!(
                    "Gunyah mem slot size is zero after align: addr=0x{:X}, size=0x{:X}",
                    range.base.raw_value(),
                    range.size
                )
            })?;

        Ok(AddressRange::new(aligned_addr, aligned_size))
    }

    fn add_region(&self, flat_range: &FlatRange) -> Result<()> {
        let attr = match flat_range.owner.region_type() {
            RegionType::Ram => AddressAttr::Ram,
            RegionType::RamDevice => AddressAttr::RamDevice,
            RegionType::RomDevice => {
                if !flat_range.owner.get_rom_device_romd().unwrap_or(false) {
                    return Ok(());
                }
                AddressAttr::RomDevice
            }
            _ => return Ok(()),
        };

        let (aligned_addr, aligned_size) =
            Self::align_mem_slot(flat_range.addr_range, host_page_size())
                .map(|r| (r.base.raw_value(), r.size))?;
        let align_adjust = aligned_addr - flat_range.addr_range.base.raw_value();
        let aligned_hva = unsafe { flat_range.owner.get_host_address(attr).unwrap() }
            + flat_range.offset_in_region
            + align_adjust;

        let mut mapped = self.mapped_regions.lock().unwrap();
        if mapped.contains_key(&aligned_addr) {
            return Ok(());
        }

        let is_swiotlb = flat_range.owner.name == "gunyah_swiotlb";
        let is_lend = if is_swiotlb {
            false
        } else if aligned_addr >= GUNYAH_RAM_BASE {
            true
        } else {
            // Do NOT map GPA 0x0 (pflash) or other low MMIO regions into Gunyah!
            // SM8850 EL2 Gunyah rejects/panics on VMMIO share at 0x0; firmware is loaded
            // into LEND RAM at 0x8000_0000 instead.
            info!(
                "Gunyah: skipping non-Gunyah RAM/ROM region '{}' gpa=0x{:x} size=0x{:x}",
                flat_range.owner.name,
                aligned_addr,
                aligned_size
            );
            return Ok(());
        };

        let label = if is_swiotlb {
            1
        } else {
            let l = self.next_label.fetch_add(1, Ordering::SeqCst);
            if l == 1 {
                self.next_label.fetch_add(1, Ordering::SeqCst)
            } else {
                l
            }
        };
        let readonly = flat_range.owner.get_rom_device_romd().unwrap_or(false);
        let mut flags = GUNYAH_MEM_ALLOW_READ;
        if !readonly {
            flags |= GUNYAH_MEM_ALLOW_WRITE;
        }
        if is_lend {
            flags |= GUNYAH_MEM_ALLOW_EXEC;
        }

        let region = GunyahUserspaceMemoryRegion {
            label,
            flags,
            guest_phys_addr: aligned_addr,
            memory_size: aligned_size,
            userspace_addr: aligned_hva,
        };

        let ioctl_nr = if is_lend {
            GH_VM_ANDROID_LEND_USER_MEM()
        } else {
            GH_VM_SET_USER_MEM_REGION()
        };

        // Prevent host coredump / faultloggerd from reading LENT pages (which triggers a TZ XPU reset),
        // and hint 2 MiB THP folios to minimize Gunyah EL2 stage-2 page table usage.
        if is_lend {
            // SAFETY: `aligned_hva`..`aligned_hva + aligned_size` is a valid host RAM mapping.
            unsafe {
                libc::madvise(
                    aligned_hva as *mut libc::c_void,
                    aligned_size as usize,
                    libc::MADV_DONTDUMP,
                );
                libc::madvise(
                    aligned_hva as *mut libc::c_void,
                    aligned_size as usize,
                    libc::MADV_HUGEPAGE,
                );
            }
        }

        // SAFETY: `self.vm_fd` is a valid Gunyah VM fd and `region` points to valid mapped host RAM.
        let ret = unsafe { ioctl_with_ref(&*self.vm_fd, ioctl_nr, &region) };
        if ret != 0 {
            let err = std::io::Error::last_os_error();
            bail!(
                "Gunyah {} failed for gpa=0x{:x} size=0x{:x} hva=0x{:x}: {}",
                if is_lend { "LEND" } else { "SHARE" },
                aligned_addr,
                aligned_size,
                aligned_hva,
                err
            );
        }

        info!(
            "Gunyah mapped {} region label={} gpa=0x{:x} size=0x{:x} hva=0x{:x} flags=0x{:x}",
            if is_lend { "LEND" } else { "SHARE" },
            label,
            aligned_addr,
            aligned_size,
            aligned_hva,
            flags
        );
        mapped.insert(aligned_addr, aligned_size);
        Ok(())
    }

    fn register_ioeventfd(&self, ioevtfd: &RegionIoEventFd) -> Result<()> {
        let mut flags = 0_u32;
        let mut datamatch = 0_u64;
        if ioevtfd.data_match {
            flags |= GUNYAH_IOEVENTFD_FLAGS_DATAMATCH;
            datamatch = ioevtfd.data;
        }
        let arg = GunyahFnIoeventfdArg {
            datamatch,
            addr: ioevtfd.addr_range.base.raw_value(),
            len: ioevtfd.addr_range.size as u32,
            fd: ioevtfd.fd.as_raw_fd(),
            flags,
            padding: 0,
        };
        let desc = GunyahFnDesc {
            fn_type: GUNYAH_FN_IOEVENTFD,
            arg_size: size_of::<GunyahFnIoeventfdArg>() as u32,
            arg: &arg as *const GunyahFnIoeventfdArg as u64,
        };

        // SAFETY: `self.vm_fd` is a valid Gunyah VM fd; `desc` points to stack `arg`.
        let ret = unsafe { ioctl_with_ref(&*self.vm_fd, GUNYAH_VM_ADD_FUNCTION(), &desc) };
        if ret < 0 {
            let err = std::io::Error::last_os_error();
            warn!(
                "Gunyah add ioeventfd addr=0x{:x} len={} failed (falling back to MMIO exit): {}",
                arg.addr, arg.len, err
            );
        } else {
            debug!(
                "Gunyah registered ioeventfd addr=0x{:x} len={} match={} data={}",
                arg.addr, arg.len, ioevtfd.data_match, datamatch
            );
        }
        Ok(())
    }

    fn unregister_ioeventfd(&self, ioevtfd: &RegionIoEventFd) -> Result<()> {
        let mut flags = 0_u32;
        let mut datamatch = 0_u64;
        if ioevtfd.data_match {
            flags |= GUNYAH_IOEVENTFD_FLAGS_DATAMATCH;
            datamatch = ioevtfd.data;
        }
        let arg = GunyahFnIoeventfdArg {
            datamatch,
            addr: ioevtfd.addr_range.base.raw_value(),
            len: ioevtfd.addr_range.size as u32,
            fd: ioevtfd.fd.as_raw_fd(),
            flags,
            padding: 0,
        };
        let desc = GunyahFnDesc {
            fn_type: GUNYAH_FN_IOEVENTFD,
            arg_size: size_of::<GunyahFnIoeventfdArg>() as u32,
            arg: &arg as *const GunyahFnIoeventfdArg as u64,
        };

        // SAFETY: `self.vm_fd` is a valid Gunyah VM fd; `desc` points to stack `arg`.
        let _ = unsafe { ioctl_with_ref(&*self.vm_fd, GUNYAH_VM_REMOVE_FUNCTION(), &desc) };
        Ok(())
    }
}

impl Listener for GunyahMemoryListener {
    fn priority(&self) -> i32 {
        10
    }

    fn enabled(&self) -> bool {
        self.enabled
    }

    fn enable(&mut self) {
        self.enabled = true;
    }

    fn disable(&mut self) {
        self.enabled = false;
    }

    fn handle_request(
        &self,
        range: Option<&FlatRange>,
        evtfd: Option<&RegionIoEventFd>,
        req_type: ListenerReqType,
    ) -> Result<()> {
        match req_type {
            ListenerReqType::AddRegion => {
                if let Some(fr) = range {
                    self.add_region(fr)?;
                }
            }
            ListenerReqType::DeleteRegion => {
                // Gunyah VM memory bindings live until VM destruction.
            }
            ListenerReqType::AddIoeventfd => {
                if let Some(io) = evtfd {
                    self.register_ioeventfd(io)?;
                }
            }
            ListenerReqType::DeleteIoeventfd => {
                if let Some(io) = evtfd {
                    self.unregister_ioeventfd(io)?;
                }
            }
        }
        Ok(())
    }
}
