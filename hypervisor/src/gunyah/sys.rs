// Copyright (c) 2026 OnePlus Pad 3 Pro OHOS Port Contributors.
// SPDX-License-Identifier: MulanPSL-2.0

//! Raw UAPI structures and ioctl definitions for Qualcomm Gunyah (`/dev/gunyah`),
//! matching SM8850 GKI 6.12 `include/uapi/linux/gunyah.h`.

#![allow(dead_code)]

use vmm_sys_util::{ioctl_io_nr, ioctl_ioc_nr, ioctl_iow_nr};

pub const GUNYAH_IOCTL_TYPE: u32 = b'G' as u32;
pub const GH_ANDROID_IOCTL_TYPE: u32 = b'A' as u32;

pub const GUNYAH_MEM_ALLOW_READ: u32 = 1 << 0;
pub const GUNYAH_MEM_ALLOW_WRITE: u32 = 1 << 1;
pub const GUNYAH_MEM_ALLOW_EXEC: u32 = 1 << 2;

pub const GUNYAH_FN_VCPU: u32 = 1;
pub const GUNYAH_FN_IRQFD: u32 = 2;
pub const GUNYAH_FN_IOEVENTFD: u32 = 3;

pub const GUNYAH_IRQFD_FLAGS_LEVEL: u32 = 1 << 0;
pub const GUNYAH_IOEVENTFD_FLAGS_DATAMATCH: u32 = 1 << 0;

pub const GUNYAH_VCPU_EXIT_MMIO: u32 = 1;
pub const GUNYAH_VCPU_EXIT_STATUS: u32 = 2;
pub const GUNYAH_VCPU_EXIT_PAGE_FAULT: u32 = 3;

pub const GUNYAH_VCPU_RESUME_HANDLED: u8 = 0;
pub const GUNYAH_VCPU_RESUME_FAULT: u8 = 1;

pub const GUNYAH_VM_STATUS_LOAD_FAILED: u32 = 1;
pub const GUNYAH_VM_STATUS_EXITED: u32 = 2;
pub const GUNYAH_VM_STATUS_CRASHED: u32 = 3;

pub const GUNYAH_RM_VM_EXIT_TYPE_VM_EXIT: u16 = 0;
pub const GUNYAH_RM_VM_EXIT_TYPE_PSCI_POWER_OFF: u16 = 1;
pub const GUNYAH_RM_VM_EXIT_TYPE_PSCI_SYSTEM_RESET: u16 = 2;
pub const GUNYAH_RM_VM_EXIT_TYPE_PSCI_SYSTEM_RESET2: u16 = 3;
pub const GUNYAH_RM_VM_EXIT_TYPE_WDT_BITE: u16 = 4;
pub const GUNYAH_RM_VM_EXIT_TYPE_HYP_ERROR: u16 = 5;
pub const GUNYAH_RM_VM_EXIT_TYPE_ASYNC_EXT_ABORT: u16 = 6;
pub const GUNYAH_RM_VM_EXIT_TYPE_VM_FORCE_STOPPED: u16 = 7;

pub const REG_SET_X: u32 = 0;
pub const REG_SET_PC: u32 = 1;
pub const REG_SET_SP: u32 = 2;

#[inline]
pub const fn gunyah_vm_boot_context_reg(reg_set: u32, reg_idx: u32) -> u32 {
    ((reg_set & 0xff) << 8) | (reg_idx & 0xff)
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
pub struct GunyahUserspaceMemoryRegion {
    pub label: u32,
    pub flags: u32,
    pub guest_phys_addr: u64,
    pub memory_size: u64,
    pub userspace_addr: u64,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
pub struct GunyahVmDtbConfig {
    pub guest_phys_addr: u64,
    pub size: u64,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
pub struct GunyahFnVcpuArg {
    pub id: u32,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
pub struct GunyahFnIrqfdArg {
    pub fd: u32,
    pub label: u32,
    pub flags: u32,
    pub padding: u32,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
pub struct GunyahFnIoeventfdArg {
    pub datamatch: u64,
    pub addr: u64,
    pub len: u32,
    pub fd: i32,
    pub flags: u32,
    pub padding: u32,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
pub struct GunyahFnDesc {
    pub fn_type: u32,
    pub arg_size: u32,
    pub arg: u64,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
pub struct GunyahVmBootContext {
    pub reg: u32,
    pub reserved: u32,
    pub value: u64,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
pub struct GunyahVmExitInfo {
    pub exit_type: u16,
    pub padding: u16,
    pub reason_size: u32,
    pub reason: [u8; 8],
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
pub struct GunyahVcpuRunMmio {
    pub phys_addr: u64,
    pub data: [u8; 8],
    pub len: u32,
    pub is_write: u8,
    pub resume_action: u8,
    pub _pad: [u8; 2],
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
pub struct GunyahVcpuRunStatus {
    pub status: u32,
    pub exit_info: GunyahVmExitInfo,
}

#[repr(C)]
#[derive(Debug, Default, Copy, Clone)]
pub struct GunyahVcpuRunPageFault {
    pub phys_addr: u64,
    pub attempt: i32,
    pub resume_action: u8,
    pub _pad: [u8; 3],
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union GunyahVcpuRunPayload {
    pub mmio: GunyahVcpuRunMmio,
    pub status: GunyahVcpuRunStatus,
    pub page_fault: GunyahVcpuRunPageFault,
}

#[repr(C)]
pub struct GunyahVcpuRun {
    pub immediate_exit: u8,
    pub padding: [u8; 7],
    pub exit_reason: u32,
    pub _pad_align: u32,
    pub payload: GunyahVcpuRunPayload,
}

// Verify field offset of payload matches C union alignment (8-byte aligned at offset 16).
const _: () = assert!(std::mem::offset_of!(GunyahVcpuRun, exit_reason) == 8);
const _: () = assert!(std::mem::offset_of!(GunyahVcpuRun, payload) == 16);

ioctl_io_nr!(GUNYAH_CREATE_VM, GUNYAH_IOCTL_TYPE, 0x0);
ioctl_iow_nr!(
    GH_VM_SET_USER_MEM_REGION,
    GUNYAH_IOCTL_TYPE,
    0x1,
    GunyahUserspaceMemoryRegion
);
ioctl_iow_nr!(
    GH_VM_ANDROID_LEND_USER_MEM,
    GH_ANDROID_IOCTL_TYPE,
    0x11,
    GunyahUserspaceMemoryRegion
);
ioctl_iow_nr!(
    GUNYAH_VM_SET_DTB_CONFIG,
    GUNYAH_IOCTL_TYPE,
    0x2,
    GunyahVmDtbConfig
);
ioctl_io_nr!(GUNYAH_VM_START, GUNYAH_IOCTL_TYPE, 0x3);
ioctl_iow_nr!(GUNYAH_VM_ADD_FUNCTION, GUNYAH_IOCTL_TYPE, 0x4, GunyahFnDesc);
ioctl_iow_nr!(
    GUNYAH_VM_REMOVE_FUNCTION,
    GUNYAH_IOCTL_TYPE,
    0x7,
    GunyahFnDesc
);
ioctl_io_nr!(GUNYAH_VCPU_RUN, GUNYAH_IOCTL_TYPE, 0x5);
ioctl_io_nr!(GUNYAH_VCPU_MMAP_SIZE, GUNYAH_IOCTL_TYPE, 0x6);
ioctl_iow_nr!(
    GUNYAH_VM_SET_BOOT_CONTEXT,
    GUNYAH_IOCTL_TYPE,
    0xa,
    GunyahVmBootContext
);
