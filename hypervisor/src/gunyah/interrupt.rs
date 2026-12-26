// Copyright (c) 2026 OnePlus Pad 3 Pro OHOS Port Contributors.
// SPDX-License-Identifier: MulanPSL-2.0

//! Gunyah virtual GICv3 stub and doorbell-backed IRQ manager (`GUNYAH_FN_IRQFD`).

use std::collections::BTreeMap;
use std::mem::size_of;
use std::os::unix::io::AsRawFd;
use std::sync::{Arc, Mutex};

use anyhow::{bail, Context, Result};
use log::{debug, info, warn};
use vmm_sys_util::eventfd::EventFd;
use vmm_sys_util::ioctl::ioctl_with_ref;

use super::sys::*;
use super::GunyahVmFd;
use devices::pci::MsiVector;
use devices::{GICv3Access, GICv3ItsAccess, LineIrqManager, MsiIrqManager, TriggerMode};

/// No-op GICv3 access: Gunyah EL2 natively emulates GICv3 distributor and redistributors.
#[derive(Default)]
pub struct GunyahGicv3;

impl GICv3Access for GunyahGicv3 {}

/// No-op GICv3 ITS access (Gunyah uses SPI doorbells rather than ITS).
#[derive(Default)]
pub struct GunyahGicv3Its;

impl GICv3ItsAccess for GunyahGicv3Its {}

#[derive(Clone)]
pub struct GunyahIrqRouteEntry {
    pub is_level: bool,
    pub eventfd: Arc<EventFd>,
}

/// Manages Gunyah doorbell-backed SPIs (`GUNYAH_FN_IRQFD`).
///
/// Every registered SPI has a matching `/gunyah-vm-config/vdevices/bell-<spi>` node emitted
/// into the VM FDT prior to `GUNYAH_VM_START`.
pub struct GunyahInterruptManager {
    vm_fd: Arc<GunyahVmFd>,
    routes: Arc<Mutex<BTreeMap<u32, GunyahIrqRouteEntry>>>,
}

impl GunyahInterruptManager {
    pub fn new(
        vm_fd: Arc<GunyahVmFd>,
        routes: Arc<Mutex<BTreeMap<u32, GunyahIrqRouteEntry>>>,
    ) -> Self {
        Self { vm_fd, routes }
    }

    fn bind_irqfd_ioctl(&self, spi: u32, fd: &EventFd, is_level: bool) -> Result<()> {
        let arg = GunyahFnIrqfdArg {
            fd: fd.as_raw_fd() as u32,
            label: spi,
            flags: if is_level {
                GUNYAH_IRQFD_FLAGS_LEVEL
            } else {
                0
            },
            padding: 0,
        };
        let desc = GunyahFnDesc {
            fn_type: GUNYAH_FN_IRQFD,
            arg_size: size_of::<GunyahFnIrqfdArg>() as u32,
            arg: &arg as *const GunyahFnIrqfdArg as u64,
        };

        // SAFETY: `self.vm_fd` is a valid Gunyah VM fd; `desc` references stack `arg`.
        let ret = unsafe { ioctl_with_ref(&*self.vm_fd, GUNYAH_VM_ADD_FUNCTION(), &desc) };
        if ret < 0 {
            let err = std::io::Error::last_os_error();
            bail!(
                "Gunyah GUNYAH_FN_IRQFD failed for spi={} level={}: {}",
                spi,
                is_level,
                err
            );
        }
        Ok(())
    }

    fn unbind_irqfd_ioctl(&self, spi: u32, fd: &EventFd) {
        let arg = GunyahFnIrqfdArg {
            fd: fd.as_raw_fd() as u32,
            label: spi,
            flags: 0,
            padding: 0,
        };
        let desc = GunyahFnDesc {
            fn_type: GUNYAH_FN_IRQFD,
            arg_size: size_of::<GunyahFnIrqfdArg>() as u32,
            arg: &arg as *const GunyahFnIrqfdArg as u64,
        };
        // SAFETY: `self.vm_fd` is a valid Gunyah VM fd.
        let _ = unsafe { ioctl_with_ref(&*self.vm_fd, GUNYAH_VM_REMOVE_FUNCTION(), &desc) };
    }

    /// Ensure an SPI doorbell is registered with Gunyah before `GUNYAH_VM_START`.
    pub fn ensure_doorbell(&self, spi: u32, is_level: bool) -> Result<Arc<EventFd>> {
        let mut routes = self.routes.lock().unwrap();
        if let Some(entry) = routes.get(&spi) {
            return Ok(entry.eventfd.clone());
        }
        let efd = Arc::new(
            EventFd::new(libc::EFD_NONBLOCK)
                .with_context(|| format!("Failed to create EventFd for Gunyah SPI {}", spi))?,
        );
        self.bind_irqfd_ioctl(spi, &efd, is_level)?;
        info!(
            "Gunyah pre-registered doorbell SPI {} (level={})",
            spi, is_level
        );
        routes.insert(
            spi,
            GunyahIrqRouteEntry {
                is_level,
                eventfd: efd.clone(),
            },
        );
        Ok(efd)
    }
}

impl LineIrqManager for GunyahInterruptManager {
    fn irqfd_enable(&self) -> bool {
        true
    }

    fn register_irqfd(
        &self,
        irq_fd: Arc<EventFd>,
        irq: u32,
        trigger_mode: TriggerMode,
    ) -> Result<()> {
        let is_level = matches!(trigger_mode, TriggerMode::Level);
        let mut routes = self.routes.lock().unwrap();
        if let Some(old) = routes.remove(&irq) {
            self.unbind_irqfd_ioctl(irq, &old.eventfd);
        }
        self.bind_irqfd_ioctl(irq, &irq_fd, is_level)?;
        debug!(
            "Gunyah registered device irqfd for SPI {} (level={})",
            irq, is_level
        );
        routes.insert(
            irq,
            GunyahIrqRouteEntry {
                is_level,
                eventfd: irq_fd,
            },
        );
        Ok(())
    }

    fn unregister_irqfd(&self, irq_fd: Arc<EventFd>, irq: u32) -> Result<()> {
        let mut routes = self.routes.lock().unwrap();
        self.unbind_irqfd_ioctl(irq, &irq_fd);
        routes.remove(&irq);
        Ok(())
    }

    fn set_level_irq(&self, gsi: u32, level: bool) -> Result<()> {
        if !level {
            // Gunyah level-triggered doorbells auto-clear bit 0 via bell_set_mask(1, 1) once acked.
            return Ok(());
        }
        let efd = {
            let routes = self.routes.lock().unwrap();
            routes.get(&gsi).map(|e| e.eventfd.clone())
        };
        if let Some(efd) = efd {
            efd.write(1)
                .with_context(|| format!("Failed to ring Gunyah level SPI {}", gsi))?;
        } else {
            warn!(
                "Gunyah set_level_irq(gsi={}, true): no doorbell registered",
                gsi
            );
        }
        Ok(())
    }

    fn set_edge_irq(&self, gsi: u32) -> Result<()> {
        let efd = {
            let routes = self.routes.lock().unwrap();
            routes.get(&gsi).map(|e| e.eventfd.clone())
        };
        if let Some(efd) = efd {
            efd.write(1)
                .with_context(|| format!("Failed to ring Gunyah edge SPI {}", gsi))?;
        } else {
            warn!("Gunyah set_edge_irq(gsi={}): no doorbell registered", gsi);
        }
        Ok(())
    }

    fn write_irqfd(&self, irq_fd: Arc<EventFd>) -> Result<()> {
        irq_fd
            .write(1)
            .with_context(|| "Failed to write Gunyah irqfd")?;
        Ok(())
    }
}

impl MsiIrqManager for GunyahInterruptManager {
    fn irqfd_enable(&self) -> bool {
        false
    }

    fn release_irq(&self, _irq: u32) -> Result<()> {
        Ok(())
    }

    fn register_irqfd(&self, _irq_fd: Arc<EventFd>, _irq: u32) -> Result<()> {
        Ok(())
    }

    fn unregister_irqfd(&self, _irq_fd: Arc<EventFd>, _irq: u32) -> Result<()> {
        Ok(())
    }

    fn trigger(
        &self,
        _irq_fd: Option<Arc<EventFd>>,
        _vector: MsiVector,
        _dev_id: u32,
    ) -> Result<()> {
        Ok(())
    }

    fn update_route_table(&self, _gsi: u32, _vector: MsiVector) -> Result<()> {
        Ok(())
    }
}
