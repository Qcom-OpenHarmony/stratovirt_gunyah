// Copyright (c) 2026 OnePlus Pad 3 Pro OHOS Port Contributors.
// SPDX-License-Identifier: MulanPSL-2.0

//! Qualcomm Gunyah EL2 hypervisor backend (`/dev/gunyah`) for StratoVirt on AArch64.

pub mod interrupt;
pub mod listener;
pub mod sys;

use std::collections::{BTreeMap, HashMap};
use std::fs::{File, OpenOptions};
use std::mem::size_of;
use std::os::unix::io::{AsRawFd, FromRawFd, RawFd};
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Barrier, Condvar, Mutex};
use std::thread;

use anyhow::{anyhow, bail, Context, Result};
#[cfg(feature = "vfio_device")]
use kvm_ioctls::DeviceFd;
use libc::{c_int, c_void, siginfo_t};
use log::{debug, error, info, warn};
use vmm_sys_util::ioctl::{ioctl, ioctl_with_ref};
use vmm_sys_util::signal::{register_signal_handler, Killable};

use self::interrupt::{GunyahGicv3, GunyahGicv3Its, GunyahInterruptManager, GunyahIrqRouteEntry};
use self::listener::GunyahMemoryListener;
use self::sys::*;
use super::HypervisorOps;
use address_space::{AddressSpace, Listener};
use cpu::{
    ArchCPU, CPUBootConfig, CPUFeatures, CPUHypervisorOps, CPUInterface, CPUThreadWorker, CpuError,
    CpuLifecycleState, RegsIndex, CPU, VCPU_TASK_SIGNAL,
};
use devices::{GICVersion, GICv3, ICGICConfig, ICGICv3Config, InterruptController, IrqManager};
use machine_manager::machine::HypervisorType;
use migration::{DeviceStateDesc, FieldDesc, MigrateMemSlot, MigrateOps};
use migration_derive::{ByteCode, Desc};
use util::device_tree::{self, FdtBuilder};
use util::num_ops::round_up;
use util::unix::host_page_size;

/// Maximum guest RAM span declared to Gunyah RM (`gunyah-vm-config/memory/size-max`).
pub const GUNYAH_MAX_VM_SIZE: u64 = 0x7_8000_0000;
/// SM8850 Gunyah GICv3 Distributor base and size.
pub const GUNYAH_GIC_DIST: (u64, u64) = (0x3fff_0000, 0x0001_0000);
/// Default shared DMA bounce buffer (`restricted-dma-pool` / `swiotlb`) size carved from top of RAM.
/// Sized at 160 MiB so vioscsi (~33 MiB) + viostor (~33 MiB) + NetKVM + vioserial + vioinput
/// all fit comfortably while keeping host pinned-RAM usage low on 12 GiB devices.
pub const GUNYAH_SWIOTLB_SIZE: u64 = 0x0a00_0000; // 160 MiB
/// Shared linear framebuffer (`simple-framebuffer`) size carved below SWIOTLB for UEFI GOP / Windows.
pub const GUNYAH_SIMPLEFB_SIZE: u64 = 0x0100_0000; // 16 MiB
pub const GUNYAH_SIMPLEFB_WIDTH: u32 = 2160;
pub const GUNYAH_SIMPLEFB_HEIGHT: u32 = 1440;

/// Owned wrapper around the Gunyah VM file descriptor returned by `GUNYAH_CREATE_VM`.
pub struct GunyahVmFd(File);

impl AsRawFd for GunyahVmFd {
    fn as_raw_fd(&self) -> RawFd {
        self.0.as_raw_fd()
    }
}

/// Check if `/dev/gunyah` is available on the host.
pub fn is_gunyah_available() -> bool {
    std::path::Path::new("/dev/gunyah").exists()
}

/// Check if `/dev/kvm` exists and is NOT a symlink pointing to `/dev/gunyah`.
pub fn is_real_kvm_available() -> bool {
    let p = std::path::Path::new("/dev/kvm");
    if !p.exists() {
        return false;
    }
    if let Ok(canon) = std::fs::canonicalize(p) {
        if canon == std::path::Path::new("/dev/gunyah") {
            return false;
        }
    }
    true
}

pub struct GunyahHypervisor {
    _gh_fd: File,
    vm_fd: Arc<GunyahVmFd>,
    irq_routes: Arc<Mutex<BTreeMap<u32, GunyahIrqRouteEntry>>>,
    irq_manager: Option<Arc<GunyahInterruptManager>>,
    started: AtomicBool,
}

impl GunyahHypervisor {
    pub fn new() -> Result<Self> {
        // Demand paging pins guest RAM pages into RLIMIT_MEMLOCK; raise it first.
        unsafe {
            let rl = libc::rlimit {
                rlim_cur: libc::RLIM_INFINITY,
                rlim_max: libc::RLIM_INFINITY,
            };
            if libc::setrlimit(libc::RLIMIT_MEMLOCK, &rl) != 0 {
                warn!(
                    "Gunyah: setrlimit(RLIMIT_MEMLOCK, RLIM_INFINITY) failed: {}",
                    std::io::Error::last_os_error()
                );
            }
        }

        let gh_fd = OpenOptions::new()
            .read(true)
            .write(true)
            .open("/dev/gunyah")
            .with_context(|| "Failed to open /dev/gunyah")?;

        // SAFETY: `gh_fd` is a valid `/dev/gunyah` file descriptor.
        let vm_raw_fd = unsafe { ioctl(&gh_fd, GUNYAH_CREATE_VM()) };
        if vm_raw_fd < 0 {
            bail!(
                "GUNYAH_CREATE_VM failed: {}",
                std::io::Error::last_os_error()
            );
        }

        // SAFETY: `vm_raw_fd` is a freshly returned kernel fd owned by us.
        let vm_fd = Arc::new(GunyahVmFd(unsafe { File::from_raw_fd(vm_raw_fd) }));
        info!("Gunyah VM created successfully (fd={})", vm_raw_fd);

        Ok(Self {
            _gh_fd: gh_fd,
            vm_fd,
            irq_routes: Arc::new(Mutex::new(BTreeMap::new())),
            irq_manager: None,
            started: AtomicBool::new(false),
        })
    }

    fn create_memory_listener(&self) -> Arc<Mutex<dyn Listener>> {
        Arc::new(Mutex::new(GunyahMemoryListener::new(self.vm_fd.clone())))
    }

    fn set_boot_reg(&self, reg_set: u32, reg_idx: u32, value: u64) -> Result<()> {
        let ctx = GunyahVmBootContext {
            reg: gunyah_vm_boot_context_reg(reg_set, reg_idx),
            reserved: 0,
            value,
        };
        // SAFETY: `self.vm_fd` is a valid Gunyah VM fd.
        let ret = unsafe { ioctl_with_ref(&*self.vm_fd, GUNYAH_VM_SET_BOOT_CONTEXT(), &ctx) };
        if ret < 0 {
            bail!(
                "GUNYAH_VM_SET_BOOT_CONTEXT(set={}, idx={}, val=0x{:x}) failed: {}",
                reg_set,
                reg_idx,
                value,
                std::io::Error::last_os_error()
            );
        }
        Ok(())
    }
}

impl HypervisorOps for GunyahHypervisor {
    fn get_hypervisor_type(&self) -> HypervisorType {
        HypervisorType::Gunyah
    }

    fn init_machine(&self, sys_mem: &Arc<AddressSpace>) -> Result<()> {
        sys_mem
            .register_listener(self.create_memory_listener())
            .with_context(|| "Failed to register Gunyah memory listener")
    }

    fn create_interrupt_controller(
        &mut self,
        gic_conf: &ICGICConfig,
    ) -> Result<Arc<InterruptController>> {
        // Match crosvm/SM8850 Gunyah EL2 built-in GICv3 layout:
        // dist = 0x3fff_0000 (64 KiB), redist = dist - (vcpu_count * 128 KiB).
        let redist_size = 0x0002_0000 * gic_conf.vcpu_count.max(1);
        let redist_base = GUNYAH_GIC_DIST.0 - redist_size;
        let gh_v3 = ICGICv3Config {
            msi: false,
            dist_range: GUNYAH_GIC_DIST,
            redist_region_ranges: vec![(redist_base, redist_size)],
            its_range: None,
        };
        let gh_conf = ICGICConfig {
            version: Some(GICVersion::GICv3),
            vcpu_count: gic_conf.vcpu_count,
            max_irq: gic_conf.max_irq,
            v2: None,
            v3: Some(gh_v3),
        };
        let gicv3 = Arc::new(GICv3::new(
            Arc::new(GunyahGicv3),
            Arc::new(GunyahGicv3Its),
            &gh_conf,
        )?);
        Ok(Arc::new(InterruptController::new(gicv3)))
    }

    fn create_hypervisor_cpu(
        &self,
        vcpu_id: u8,
    ) -> Result<Arc<dyn CPUHypervisorOps + Send + Sync>> {
        let cpu = GunyahCpu::new(vcpu_id, self.vm_fd.clone())?;
        Ok(Arc::new(cpu))
    }

    fn create_irq_manager(&mut self) -> Result<IrqManager> {
        let mgr = Arc::new(GunyahInterruptManager::new(
            self.vm_fd.clone(),
            self.irq_routes.clone(),
        ));
        self.irq_manager = Some(mgr.clone());
        Ok(IrqManager {
            line_irq_manager: Some(mgr.clone()),
            msi_irq_manager: Some(mgr),
        })
    }

    #[cfg(feature = "vfio_device")]
    fn create_vfio_device(&self) -> Option<DeviceFd> {
        None
    }

    fn ensure_irq_doorbell(&self, spi: u32, is_level: bool) -> Result<()> {
        if let Some(mgr) = &self.irq_manager {
            mgr.ensure_doorbell(spi, is_level)?;
        }
        Ok(())
    }

    fn append_fdt_nodes(
        &self,
        fdt: &mut FdtBuilder,
        mem_base: u64,
        _mem_size: u64,
        swiotlb: Option<(u64, u64)>,
    ) -> Result<()> {
        // 1. Expose shared DMA pool (`restricted-dma-pool`) and optional `simple-framebuffer`.
        // When `shared_size > GUNYAH_SWIOTLB_SIZE`, the lower `shared_size - GUNYAH_SWIOTLB_SIZE`
        // bytes are reserved for the linear UEFI GOP framebuffer (`SimpleFbDxe`) and the upper
        // `GUNYAH_SWIOTLB_SIZE` bytes are the `restricted-dma-pool` SWIOTLB.
        if let Some((shared_base, shared_size)) = swiotlb.filter(|&(_, sz)| sz > 0) {
            let (fb_range, swiotlb_base, swiotlb_size) = if shared_size > GUNYAH_SWIOTLB_SIZE {
                let fb_sz = shared_size - GUNYAH_SWIOTLB_SIZE;
                (
                    Some((shared_base, fb_sz)),
                    shared_base + fb_sz,
                    GUNYAH_SWIOTLB_SIZE,
                )
            } else {
                (None, shared_base, shared_size)
            };

            let res_dep = fdt.begin_node("reserved-memory")?;
            fdt.set_property_u32("#address-cells", 2)?;
            fdt.set_property_u32("#size-cells", 2)?;
            fdt.set_property("ranges", &[])?;

            let pool_name = format!("restricted_dma_reserved@{:x}", swiotlb_base);
            let pool_dep = fdt.begin_node(&pool_name)?;
            fdt.set_property_string("compatible", "restricted-dma-pool")?;
            fdt.set_property_array_u64("reg", &[swiotlb_base, swiotlb_size])?;
            fdt.set_property_u64("alignment", host_page_size())?;
            fdt.set_property_u32("phandle", device_tree::SWIOTLB_PHANDLE)?;
            fdt.end_node(pool_dep)?;

            if let Some((fb_base, fb_size)) = fb_range {
                let fb_res_name = format!("simplefb_reserved@{:x}", fb_base);
                let fb_res_dep = fdt.begin_node(&fb_res_name)?;
                fdt.set_property_array_u64("reg", &[fb_base, fb_size])?;
                fdt.set_property("no-map", &[])?;
                fdt.end_node(fb_res_dep)?;
            }
            fdt.end_node(res_dep)?;

            if let Some((fb_base, fb_size)) = fb_range {
                let fb_name = format!("framebuffer@{:x}", fb_base);
                let fb_dep = fdt.begin_node(&fb_name)?;
                fdt.set_property_string("compatible", "simple-framebuffer")?;
                fdt.set_property_array_u64("reg", &[fb_base, fb_size])?;
                fdt.set_property_u32("width", GUNYAH_SIMPLEFB_WIDTH)?;
                fdt.set_property_u32("height", GUNYAH_SIMPLEFB_HEIGHT)?;
                fdt.set_property_u32("stride", GUNYAH_SIMPLEFB_WIDTH * 4)?;
                fdt.set_property_string("format", "a8r8g8b8")?;
                fdt.end_node(fb_dep)?;
            }
        }

        // 2. Emit `/gunyah-vm-config` required by SM8850 EL2 Resource Manager.
        let cfg_dep = fdt.begin_node("gunyah-vm-config")?;
        fdt.set_property_string("image-name", "crosvm-vm")?;
        fdt.set_property_string("os-type", "linux")?;

        let mem_dep = fdt.begin_node("memory")?;
        fdt.set_property_u32("#address-cells", 2)?;
        fdt.set_property_u32("#size-cells", 2)?;
        fdt.set_property_u64("base-address", mem_base)?;
        fdt.set_property_u64("size-max", GUNYAH_MAX_VM_SIZE)?;
        fdt.end_node(mem_dep)?;

        let intr_dep = fdt.begin_node("interrupts")?;
        fdt.set_property_u32("config", device_tree::GIC_PHANDLE)?;
        fdt.end_node(intr_dep)?;

        let vcpus_dep = fdt.begin_node("vcpus")?;
        fdt.set_property_string("affinity", "proxy")?;
        fdt.end_node(vcpus_dep)?;

        let vdev_dep = fdt.begin_node("vdevices")?;
        fdt.set_property_string("generate", "/hypervisor")?;

        let routes = self.irq_routes.lock().unwrap();
        for (&spi, entry) in routes.iter() {
            let bell_name = format!("bell-{:x}", spi);
            let bell_dep = fdt.begin_node(&bell_name)?;
            fdt.set_property_string("vdevice-type", "doorbell")?;
            let gen_path = format!("/hypervisor/bell-{:x}", spi);
            fdt.set_property_string("generate", &gen_path)?;
            fdt.set_property_u32("label", spi)?;
            fdt.set_property("peer-default", &[])?;
            fdt.set_property("source-can-clear", &[])?;
            let irq_type = if entry.is_level {
                device_tree::IRQ_TYPE_LEVEL_HIGH
            } else {
                device_tree::IRQ_TYPE_EDGE_RISING
            };
            fdt.set_property_array_u32(
                "interrupts",
                &[device_tree::GIC_FDT_IRQ_TYPE_SPI, spi, irq_type],
            )?;
            fdt.end_node(bell_dep)?;
        }
        drop(routes);

        if let Some((swiotlb_base, _swiotlb_size)) = swiotlb.filter(|&(_, sz)| sz > 0) {
            let shm_dep = fdt.begin_node("shm-1")?;
            fdt.set_property_string("vdevice-type", "shm")?;
            fdt.set_property("peer-default", &[])?;
            fdt.set_property_u64("dma_base", 0)?;
            let shm_mem_dep = fdt.begin_node("memory")?;
            fdt.set_property("optional", &[])?;
            fdt.set_property_u32("label", 1)?;
            fdt.set_property_u32("#address-cells", 2)?;
            fdt.set_property_u64("base", swiotlb_base)?;
            fdt.end_node(shm_mem_dep)?;
            fdt.end_node(shm_dep)?;
        }

        fdt.end_node(vdev_dep)?;
        fdt.end_node(cfg_dep)?;
        Ok(())
    }

    fn prepare_vm_start(&self, boot_pc: u64, fdt_addr: u64, fdt_size: u64) -> Result<()> {
        if self.started.swap(true, Ordering::SeqCst) {
            return Ok(());
        }

        // Leave generous room for RM DT overlay (at least 128 KiB, page-aligned).
        let page_sz = host_page_size();
        let aligned_dtb_sz = round_up(fdt_size.saturating_add(0x1_0000), page_sz)
            .unwrap_or(0x2_0000)
            .max(0x2_0000);

        let dtb_cfg = GunyahVmDtbConfig {
            guest_phys_addr: fdt_addr,
            size: aligned_dtb_sz,
        };
        // SAFETY: `self.vm_fd` is a valid Gunyah VM fd.
        let ret = unsafe { ioctl_with_ref(&*self.vm_fd, GUNYAH_VM_SET_DTB_CONFIG(), &dtb_cfg) };
        if ret < 0 {
            bail!(
                "GUNYAH_VM_SET_DTB_CONFIG(gpa=0x{:x}, size=0x{:x}) failed: {}",
                fdt_addr,
                aligned_dtb_sz,
                std::io::Error::last_os_error()
            );
        }

        self.set_boot_reg(REG_SET_PC, 0, boot_pc)?;
        self.set_boot_reg(REG_SET_X, 0, fdt_addr)?;

        info!(
            "Gunyah starting VM: pc=0x{:x}, dtb=0x{:x} (slot size=0x{:x})",
            boot_pc, fdt_addr, aligned_dtb_sz
        );

        // SAFETY: `self.vm_fd` is a valid Gunyah VM fd.
        let ret = unsafe { ioctl(&*self.vm_fd, GUNYAH_VM_START()) };
        if ret < 0 {
            bail!("GUNYAH_VM_START failed: {}", std::io::Error::last_os_error());
        }

        info!("Gunyah VM_START succeeded!");
        Ok(())
    }
}

impl MigrateOps for GunyahHypervisor {
    fn get_mem_slots(&self) -> Arc<Mutex<HashMap<u32, MigrateMemSlot>>> {
        Arc::new(Mutex::new(HashMap::new()))
    }

    fn get_dirty_log(&self, _slot: u32, _mem_size: u64) -> Result<Vec<u64>> {
        Err(anyhow!("Gunyah backend does not support dirty log migration"))
    }

    fn start_dirty_log(&self) -> Result<()> {
        Err(anyhow!("Gunyah backend does not support dirty log migration"))
    }

    fn stop_dirty_log(&self) -> Result<()> {
        Err(anyhow!("Gunyah backend does not support dirty log migration"))
    }

    fn register_instance(&self) -> Result<()> {
        Ok(())
    }
}

struct MmapRun {
    ptr: NonNull<GunyahVcpuRun>,
    size: usize,
}

// SAFETY: `GunyahVcpuRun` is accessed exclusively by its owning vCPU thread, except
// `immediate_exit` which is written via `write_volatile` to kick the vCPU out of `GUNYAH_VCPU_RUN`.
unsafe impl Send for MmapRun {}
unsafe impl Sync for MmapRun {}

impl Drop for MmapRun {
    fn drop(&mut self) {
        unsafe {
            libc::munmap(self.ptr.as_ptr() as *mut c_void, self.size);
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Desc, ByteCode)]
#[desc_version(compat_version = "0.1.0")]
pub struct GunyahCpuStateDesc {
    id: u8,
}

pub struct GunyahCpu {
    id: u8,
    vcpu_fd: File,
    run: MmapRun,
}

impl GunyahCpu {
    pub fn new(id: u8, vm_fd: Arc<GunyahVmFd>) -> Result<Self> {
        let arg = GunyahFnVcpuArg { id: u32::from(id) };
        let desc = GunyahFnDesc {
            fn_type: GUNYAH_FN_VCPU,
            arg_size: size_of::<GunyahFnVcpuArg>() as u32,
            arg: &arg as *const GunyahFnVcpuArg as u64,
        };

        // SAFETY: `vm_fd` is a valid Gunyah VM fd; kernel returns new vCPU fd.
        let raw_fd = unsafe { ioctl_with_ref(&*vm_fd, GUNYAH_VM_ADD_FUNCTION(), &desc) };
        if raw_fd < 0 {
            bail!(
                "GUNYAH_FN_VCPU(id={}) failed: {}",
                id,
                std::io::Error::last_os_error()
            );
        }
        // SAFETY: `raw_fd` is newly created and owned by us.
        let vcpu_fd = unsafe { File::from_raw_fd(raw_fd) };

        // SAFETY: `vcpu_fd` is a valid Gunyah vCPU fd.
        let mmap_size = unsafe { ioctl(&vcpu_fd, GUNYAH_VCPU_MMAP_SIZE()) };
        if mmap_size <= 0 || (mmap_size as usize) < size_of::<GunyahVcpuRun>() {
            bail!(
                "GUNYAH_VCPU_MMAP_SIZE(vcpu={}) failed: ret={} err={}",
                id,
                mmap_size,
                std::io::Error::last_os_error()
            );
        }

        // SAFETY: mapping the vCPU run shared page returned by Gunyah kernel driver.
        let ptr = unsafe {
            libc::mmap(
                ptr::null_mut(),
                mmap_size as usize,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_SHARED,
                vcpu_fd.as_raw_fd(),
                0,
            )
        };
        if ptr == libc::MAP_FAILED {
            bail!(
                "mmap(gunyah_vcpu_run, vcpu={}) failed: {}",
                id,
                std::io::Error::last_os_error()
            );
        }

        let run = MmapRun {
            ptr: NonNull::new(ptr as *mut GunyahVcpuRun).unwrap(),
            size: mmap_size as usize,
        };
        info!(
            "Gunyah vCPU {} created (fd={}, run_mmap_size={})",
            id, raw_fd, mmap_size
        );
        Ok(Self { id, vcpu_fd, run })
    }

    fn init_signals(&self) -> Result<()> {
        extern "C" fn handle_signal(_signum: c_int, _info: *mut siginfo_t, _ctx: *mut c_void) {}
        register_signal_handler(VCPU_TASK_SIGNAL, handle_signal)
            .with_context(|| "Failed to register VCPU_TASK_SIGNAL handler for Gunyah vCPU")?;
        Ok(())
    }

    fn run_once(&self, cpu: &Arc<CPU>) -> Result<bool> {
        let vm = cpu
            .vm()
            .upgrade()
            .with_context(|| CpuError::NoMachineInterface)?;

        // Clear any pending immediate_exit before entering ioctl.
        unsafe {
            ptr::write_volatile(&mut (*self.run.ptr.as_ptr()).immediate_exit, 0);
        }

        // SAFETY: `self.vcpu_fd` is a valid Gunyah vCPU fd.
        let ret = unsafe { ioctl(&self.vcpu_fd, GUNYAH_VCPU_RUN()) };
        if ret < 0 {
            let err = std::io::Error::last_os_error();
            let raw = err.raw_os_error().unwrap_or(0);
            if raw == libc::EINTR || raw == libc::EAGAIN {
                return Ok(true);
            }
            if raw == libc::ENODEV {
                info!("Gunyah vCPU {} exited (ENODEV: VM stopped)", self.id);
                return Ok(false);
            }
            bail!("GUNYAH_VCPU_RUN(vcpu={}) failed: {}", self.id, err);
        }

        // SAFETY: kernel populated `gunyah_vcpu_run` before returning 0.
        let run = unsafe { &mut *self.run.ptr.as_ptr() };
        match run.exit_reason {
            GUNYAH_VCPU_EXIT_MMIO => {
                let mmio = unsafe { &mut run.payload.mmio };
                let len = (mmio.len as usize).min(mmio.data.len());
                let addr = mmio.phys_addr;
                // Emulate crosvm-compatible 16550A early console at 0x3f8..=0x3ff (used by edk2-gunyah),
                // forwarding TX bytes to StratoVirt's PL011 UART at 0x0900_0000.
                if (0x3f8..=0x3ff).contains(&addr) {
                    if mmio.is_write != 0 {
                        if addr == 0x3f8 && len >= 1 {
                            vm.lock().unwrap().mmio_write(0x0900_0000, &mmio.data[..1]);
                        }
                    } else {
                        mmio.data[..len].fill(0);
                        if addr == 0x3fd && len >= 1 {
                            // LSR: Transmitter Holding Register Empty + Transmitter Empty
                            mmio.data[0] = 0x60;
                        }
                    }
                    mmio.resume_action = GUNYAH_VCPU_RESUME_HANDLED;
                    return Ok(true);
                }
                if mmio.is_write != 0 {
                    vm.lock().unwrap().mmio_write(addr, &mmio.data[..len]);
                } else {
                    mmio.data[..len].fill(0);
                    vm.lock().unwrap().mmio_read(addr, &mut mmio.data[..len]);
                }
                mmio.resume_action = GUNYAH_VCPU_RESUME_HANDLED;
                Ok(true)
            }
            GUNYAH_VCPU_EXIT_STATUS => {
                let st = unsafe { run.payload.status };
                info!(
                    "Gunyah vCPU {} VM exit status={} exit_type={}",
                    self.id, st.status, st.exit_info.exit_type
                );
                if st.status == GUNYAH_VM_STATUS_EXITED
                    && (st.exit_info.exit_type == GUNYAH_RM_VM_EXIT_TYPE_PSCI_SYSTEM_RESET
                        || st.exit_info.exit_type == GUNYAH_RM_VM_EXIT_TYPE_PSCI_SYSTEM_RESET2)
                {
                    cpu.guest_reset()?;
                } else {
                    cpu.guest_shutdown()?;
                }
                Ok(false)
            }
            GUNYAH_VCPU_EXIT_PAGE_FAULT => {
                let pf = unsafe { &mut run.payload.page_fault };
                error!(
                    "Gunyah vCPU {} unhandled PAGE_FAULT at gpa=0x{:x} attempt={}",
                    self.id, pf.phys_addr, pf.attempt
                );
                pf.resume_action = GUNYAH_VCPU_RESUME_FAULT;
                cpu.guest_shutdown()?;
                Ok(false)
            }
            other => {
                debug!("Gunyah vCPU {} unknown exit_reason={}", self.id, other);
                Ok(true)
            }
        }
    }
}

impl CPUHypervisorOps for GunyahCpu {
    fn get_hypervisor_type(&self) -> HypervisorType {
        HypervisorType::Gunyah
    }

    fn init_pmu(&self) -> Result<()> {
        // Gunyah manages vCPU PMU / timer natively; ignore KVM-specific PMU init.
        Ok(())
    }

    fn init_pvtime(&self, _ipa: u64) -> Result<()> {
        Ok(())
    }

    fn vcpu_init(&self) -> Result<()> {
        Ok(())
    }

    fn vcpu_post_init(&self, _features: &CPUFeatures) -> Result<()> {
        Ok(())
    }

    fn set_boot_config(
        &self,
        arch_cpu: Arc<Mutex<ArchCPU>>,
        boot_config: &Option<CPUBootConfig>,
        vcpu_config: &CPUFeatures,
    ) -> Result<()> {
        let mut locked = arch_cpu.lock().unwrap();
        locked.mpidr = u64::from(self.id);
        if let Some(cfg) = boot_config.as_ref() {
            locked.set_core_reg(cfg);
        }
        locked.features = *vcpu_config;
        Ok(())
    }

    fn get_one_reg(&self, _reg_id: u64) -> Result<u128> {
        Err(anyhow!("Gunyah does not expose get_one_reg"))
    }

    fn get_regs(&self, _arch_cpu: Arc<Mutex<ArchCPU>>, _regs_index: RegsIndex) -> Result<()> {
        Ok(())
    }

    fn set_regs(&self, _arch_cpu: Arc<Mutex<ArchCPU>>, _regs_index: RegsIndex) -> Result<()> {
        Ok(())
    }

    fn put_register(&self, _cpu: Arc<CPU>) -> Result<()> {
        Ok(())
    }

    fn reset_vcpu(&self, cpu: Arc<CPU>) -> Result<()> {
        cpu.arch_cpu.lock().unwrap().set(&cpu.boot_state());
        Ok(())
    }

    fn get_state_vec(&self, _arch_cpu: Arc<Mutex<ArchCPU>>) -> Result<Vec<u8>> {
        Ok(vec![self.id])
    }

    fn set_state(&self, _state: &[u8], _arch_cpu: Arc<Mutex<ArchCPU>>) -> Result<()> {
        Ok(())
    }

    fn get_device_alias(&self) -> u64 {
        0
    }

    fn get_device_desc(&self) -> DeviceStateDesc {
        GunyahCpuStateDesc::descriptor()
    }

    fn vcpu_exec(
        &self,
        cpu_thread_worker: CPUThreadWorker,
        thread_barrier: Arc<Barrier>,
    ) -> Result<()> {
        cpu_thread_worker.init_local_thread_vcpu();

        let pre_result = (|| -> Result<()> {
            self.init_signals()?;
            cpu_thread_worker.thread_cpu.set_tid(None);
            Ok(())
        })();

        if pre_result.is_err() {
            let (cpu_state, cvar) = &*cpu_thread_worker.thread_cpu.state;
            *cpu_state.lock().unwrap() = CpuLifecycleState::Stopped;
            cvar.notify_one();
        }

        thread_barrier.wait();
        pre_result?;

        info!("Gunyah vcpu{} start running", self.id);
        let mut run_result = Ok(());
        while let Ok(true) = cpu_thread_worker.ready_for_running() {
            match self.run_once(&cpu_thread_worker.thread_cpu) {
                Ok(true) => {}
                Ok(false) => break,
                Err(e) => {
                    error!("Gunyah vCPU {} error: {:?}", self.id, e);
                    run_result = Err(e);
                    break;
                }
            }
        }

        let (cpu_state, cvar) = &*cpu_thread_worker.thread_cpu.state;
        *cpu_state.lock().unwrap() = CpuLifecycleState::Stopped;
        cvar.notify_one();

        run_result
    }

    fn set_hypervisor_exit(&self) -> Result<()> {
        unsafe {
            ptr::write_volatile(&mut (*self.run.ptr.as_ptr()).immediate_exit, 1);
        }
        Ok(())
    }

    fn pause(
        &self,
        task: Arc<Mutex<Option<thread::JoinHandle<()>>>>,
        state: Arc<(Mutex<CpuLifecycleState>, Condvar)>,
        pause_signal: Arc<AtomicBool>,
    ) -> Result<()> {
        let task = task.lock().unwrap();
        let (cpu_state, cvar) = &*state;
        let need_ack = {
            let mut locked_state = cpu_state.lock().unwrap();
            match *locked_state {
                CpuLifecycleState::Running => {
                    *locked_state = CpuLifecycleState::Paused;
                    cvar.notify_one();
                    true
                }
                CpuLifecycleState::Paused if pause_signal.load(Ordering::SeqCst) => false,
                CpuLifecycleState::Paused => true,
                _ => false,
            }
        };

        if !need_ack {
            return Ok(());
        }

        self.set_hypervisor_exit()?;
        if let Some(thread) = task.as_ref() {
            if let Err(e) = thread.kill(VCPU_TASK_SIGNAL) {
                return Err(anyhow!(CpuError::StopVcpu(format!("{:?}", e))));
            }
        }
        Ok(())
    }

    fn resume(
        &self,
        state: Arc<(Mutex<CpuLifecycleState>, Condvar)>,
        pause_signal: Arc<AtomicBool>,
    ) -> Result<()> {
        let (cpu_state_locked, cvar) = &*state;
        let mut cpu_state = cpu_state_locked.lock().unwrap();
        if *cpu_state == CpuLifecycleState::Running {
            return Ok(());
        }
        *cpu_state = CpuLifecycleState::Running;
        pause_signal.store(false, Ordering::SeqCst);
        drop(cpu_state);
        cvar.notify_one();
        Ok(())
    }

    fn destroy(
        &self,
        task: Arc<Mutex<Option<thread::JoinHandle<()>>>>,
        state: Arc<(Mutex<CpuLifecycleState>, Condvar)>,
    ) -> Result<()> {
        let (cpu_state, cvar) = &*state;
        let mut locked_cpu_state = cpu_state.lock().unwrap();
        match *locked_cpu_state {
            CpuLifecycleState::Stopped => return Ok(()),
            CpuLifecycleState::Created => {
                *locked_cpu_state = CpuLifecycleState::Stopped;
                return Ok(());
            }
            _ => {
                *locked_cpu_state = CpuLifecycleState::Stopping;
                drop(locked_cpu_state);
                cvar.notify_one();
            }
        }
        self.set_hypervisor_exit()?;
        if let Some(thread) = task.lock().unwrap().as_ref() {
            let _ = thread.kill(VCPU_TASK_SIGNAL);
        }
        Ok(())
    }
}
