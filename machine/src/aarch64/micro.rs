// Copyright (c) 2023 Huawei Technologies Co.,Ltd. All rights reserved.
//
// StratoVirt is licensed under Mulan PSL v2.
// You can use this software according to the terms and conditions of the Mulan
// PSL v2.
// You may obtain a copy of Mulan PSL v2 at:
//         http://license.coscl.org.cn/MulanPSL2
// THIS SOFTWARE IS PROVIDED ON AN "AS IS" BASIS, WITHOUT WARRANTIES OF ANY
// KIND, EITHER EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO
// NON-INFRINGEMENT, MERCHANTABILITY OR FIT FOR A PARTICULAR PURPOSE.
// See the Mulan PSL v2 for more details.

use std::sync::{Arc, Mutex};

use anyhow::{bail, Context, Result};

use crate::{micro_common::syscall::syscall_whitelist, MachineBase, MachineError};
use crate::{register_shutdown_event, LightMachine, MachineOps};
use address_space::{AddressAttr, AddressSpace, AliasRegionState, GuestAddress, Region};
use cpu::CPUTopology;
use devices::legacy::{PL011, PL031};
use devices::{Device, ICGICConfig, ICGICv2Config, ICGICv3Config, GIC_IRQ_MAX};
use hypervisor::gunyah::{listener::GUNYAH_RAM_BASE, GUNYAH_MAX_VM_SIZE};
use hypervisor::kvm::aarch64::*;
use machine_manager::config::{MachineMemConfig, Param, SerialConfig, VmConfig};
use migration::{MigrationManager, MigrationStatus};
use util::device_tree::{self, CompileFDT, FdtBuilder};
use util::gen_base_func;
use util::seccomp::{BpfRule, SeccompCmpOpt};
use virtio::{VirtioDevice, VirtioMmioDevice};

#[repr(usize)]
pub enum LayoutEntryType {
    GicDist,
    GicCpu,
    GicIts,
    GicRedist,
    Uart,
    Rtc,
    PvTime,
    Mmio,
    Mem,
    HighGicRedist,
}

pub const MEM_LAYOUT: &[(u64, u64)] = &[
    (0x0800_0000, 0x0001_0000),    // GicDist
    (0x0801_0000, 0x0001_0000),    // GicCpu
    (0x0808_0000, 0x0002_0000),    // GicIts
    (0x080A_0000, 0x00F6_0000),    // GicRedist (max 123 redistributors)
    (0x0900_0000, 0x0000_1000),    // Uart
    (0x0901_0000, 0x0000_1000),    // Rtc
    (0x090a_0000, 0x0001_0000),    // PvTime
    (0x0A00_0000, 0x0000_0200),    // Mmio
    (0x4000_0000, 0x80_0000_0000), // Mem
    (256 << 30, 0x200_0000),       // HighGicRedist, (where remaining redistributors locates)
];

impl MachineOps for LightMachine {
    gen_base_func!(machine_base, machine_base_mut, MachineBase, base);

    fn init_machine_ram(
        &self,
        sys_mem: &Arc<AddressSpace>,
        mem_config: &MachineMemConfig,
    ) -> Result<()> {
        let vm_ram = self.get_vm_ram();
        let (mem_base, layout_size) = if self.base.is_gunyah() {
            (GUNYAH_RAM_BASE, GUNYAH_MAX_VM_SIZE)
        } else {
            MEM_LAYOUT[LayoutEntryType::Mem as usize]
        };
        let total_size = std::cmp::min(layout_size, mem_config.mem_size);
        if self.base.is_gunyah() {
            let (swiotlb_base, swiotlb_size) = self.base.gunyah_swiotlb_range(total_size);
            let main_size = total_size - swiotlb_size;
            let ram = Region::init_alias_region(vm_ram.clone(), 0, main_size, "pc_ram");
            sys_mem.root().add_subregion(ram, mem_base)?;
            self.base
                .init_gunyah_swiotlb(sys_mem, swiotlb_base, swiotlb_size)?;
        } else {
            let ram = Region::init_alias_region(vm_ram.clone(), 0, total_size, "pc_ram");
            sys_mem.root().add_subregion(ram, mem_base)?;
        }
        Ok(())
    }

    fn expected_alias_region_states(&self, mem_config: &MachineMemConfig) -> Vec<AliasRegionState> {
        let (mem_base, layout_size) = if self.base.is_gunyah() {
            (GUNYAH_RAM_BASE, GUNYAH_MAX_VM_SIZE)
        } else {
            MEM_LAYOUT[LayoutEntryType::Mem as usize]
        };
        vec![AliasRegionState {
            name: "pc_ram".to_string(),
            alias_offset: 0,
            offset: mem_base,
            size: std::cmp::min(layout_size, mem_config.mem_size),
        }]
    }

    fn get_plug_addr_base(&self, mem_config: &MachineMemConfig) -> u64 {
        let mem_base = if self.base.is_gunyah() {
            GUNYAH_RAM_BASE
        } else {
            MEM_LAYOUT[LayoutEntryType::Mem as usize].0
        };
        mem_base.checked_add(mem_config.mem_size).unwrap()
    }

    fn init_interrupt_controller(&mut self, vcpu_count: u64) -> Result<()> {
        let v3 = ICGICv3Config {
            msi: true,
            dist_range: MEM_LAYOUT[LayoutEntryType::GicDist as usize],
            redist_region_ranges: vec![
                MEM_LAYOUT[LayoutEntryType::GicRedist as usize],
                MEM_LAYOUT[LayoutEntryType::HighGicRedist as usize],
            ],
            its_range: Some(MEM_LAYOUT[LayoutEntryType::GicIts as usize]),
        };
        let v2 = ICGICv2Config {
            dist_range: MEM_LAYOUT[LayoutEntryType::GicDist as usize],
            cpu_range: MEM_LAYOUT[LayoutEntryType::GicCpu as usize],
            v2m_range: None,
            sys_mem: None,
        };
        // Passing both v2 and v3, leave GIC self to decide which one to use.
        let intc_conf = ICGICConfig {
            version: None,
            vcpu_count,
            max_irq: GIC_IRQ_MAX,
            v3: Some(v3),
            v2: Some(v2),
        };

        let hypervisor = self.get_hypervisor();
        let mut locked_hypervisor = hypervisor.lock().unwrap();
        self.base.irq_chip = Some(locked_hypervisor.create_interrupt_controller(&intc_conf)?);
        self.base.irq_chip.as_ref().unwrap().realize()?;

        let irq_manager = locked_hypervisor.create_irq_manager()?;
        self.base.sysbus.lock().unwrap().irq_manager = irq_manager.line_irq_manager;
        Ok(())
    }

    fn add_rtc_device(&mut self) -> Result<()> {
        let pl031 = PL031::new(
            &self.base.sysbus,
            MEM_LAYOUT[LayoutEntryType::Rtc as usize].0,
            MEM_LAYOUT[LayoutEntryType::Rtc as usize].1,
        )?;
        pl031
            .realize()
            .with_context(|| "Failed to realize pl031.")?;
        Ok(())
    }

    fn add_serial_device(&mut self, config: &SerialConfig) -> Result<()> {
        let region_base: u64 = MEM_LAYOUT[LayoutEntryType::Uart as usize].0;
        let region_size: u64 = MEM_LAYOUT[LayoutEntryType::Uart as usize].1;
        let pl011 = PL011::new(config.clone(), &self.base.sysbus, region_base, region_size)
            .with_context(|| "Failed to create PL011")?;
        pl011.realize().with_context(|| "Failed to realize PL011")?;
        let mut bs = self.base.boot_source.lock().unwrap();
        bs.kernel_cmdline.push(Param {
            param_type: "earlycon".to_string(),
            value: format!("pl011,mmio,0x{:08x}", region_base),
        });
        Ok(())
    }

    fn realize(vm: &Arc<Mutex<Self>>, vm_config: &mut VmConfig) -> Result<()> {
        let mut locked_vm = vm.lock().unwrap();

        trace::sysbus(&locked_vm.base.sysbus.lock().unwrap());
        trace::vm_state(locked_vm.get_vm_state());

        let topology = CPUTopology::new().set_topology((
            vm_config.machine_config.nr_threads,
            vm_config.machine_config.nr_cores,
            vm_config.machine_config.nr_dies,
        ));
        trace::cpu_topo(&topology);
        locked_vm.base.numa_nodes = locked_vm.add_numa_nodes(vm_config)?;
        let locked_hypervisor = locked_vm.base.hypervisor.lock().unwrap();
        locked_hypervisor.init_machine(&locked_vm.base.sys_mem)?;
        drop(locked_hypervisor);
        if locked_vm.base.is_gunyah() {
            // Gunyah LEND RAM is private to the VM (removed from host stage-2);
            // using MAP_PRIVATE|MAP_ANONYMOUS enables 2 MiB THP + Linux 6.12 mTHP
            // so gunyah_vm_provide_folio lends large contiguous folios without
            // exhausting EL2's stage-2 pool.
            if vm_config.machine_config.mem_config.mem_share {
                log::info!("Gunyah microvm: switching main LEND RAM from mem-share to private 2 MiB THP/mTHP anon mapping");
                vm_config.machine_config.mem_config.mem_share = false;
            }
            const GUNYAH_LOW_HOST_CAP: u64 = 3584 * 1024 * 1024;
            const HOST_RAM_THRESHOLD_KB: u64 = 14 * 1024 * 1024;
            let host_mem_kb = std::fs::read_to_string("/proc/meminfo")
                .ok()
                .and_then(|s| {
                    s.lines()
                        .find(|l| l.starts_with("MemTotal:"))
                        .and_then(|l| l.split_whitespace().nth(1))
                        .and_then(|v| v.parse::<u64>().ok())
                })
                .unwrap_or(u64::MAX);
            if host_mem_kb < HOST_RAM_THRESHOLD_KB
                && vm_config.machine_config.mem_config.mem_size > GUNYAH_LOW_HOST_CAP
            {
                log::info!(
                    "Gunyah microvm: capping guest RAM from {} MiB to {} MiB on {} MiB host (mTHP EL2 ceiling)",
                    vm_config.machine_config.mem_config.mem_size >> 20,
                    GUNYAH_LOW_HOST_CAP >> 20,
                    host_mem_kb >> 10
                );
                vm_config.machine_config.mem_config.mem_size = GUNYAH_LOW_HOST_CAP;
                vm_config.machine_config.mem_config.max_size = GUNYAH_LOW_HOST_CAP;
                vm_config.machine_config.mem_config.current_size = GUNYAH_LOW_HOST_CAP;
            }
            locked_vm.base.vm_config.lock().unwrap().machine_config.mem_config =
                vm_config.machine_config.mem_config.clone();
        }
        locked_vm.init_memory(
            &vm_config.machine_config.mem_config,
            &locked_vm.base.sys_mem,
            vm_config.machine_config.nr_cpus,
        )?;

        let mem_base = if locked_vm.base.is_gunyah() {
            GUNYAH_RAM_BASE
        } else {
            MEM_LAYOUT[LayoutEntryType::Mem as usize].0
        };
        let boot_config = Some(locked_vm.load_boot_source(None, mem_base)?);
        let cpu_config = locked_vm.load_cpu_features(vm_config)?;

        let hypervisor = locked_vm.base.hypervisor.clone();
        // vCPUs init,and apply CPU features (for aarch64)
        locked_vm.base.cpus.extend(<Self as MachineOps>::init_vcpu(
            vm.clone(),
            hypervisor,
            vm_config.machine_config.nr_cpus,
            &topology,
            &boot_config,
            &cpu_config,
        )?);

        locked_vm.init_interrupt_controller(u64::from(vm_config.machine_config.nr_cpus))?;

        locked_vm.cpu_post_init(
            &cpu_config,
            MEM_LAYOUT[LayoutEntryType::PvTime as usize].0,
            MEM_LAYOUT[LayoutEntryType::PvTime as usize].1,
            vm_config.machine_config.max_cpus,
        )?;

        // Add mmio devices
        locked_vm
            .create_replaceable_devices()
            .with_context(|| "Failed to create replaceable devices.")?;
        locked_vm.add_devices(vm_config)?;
        trace::replaceable_info(&locked_vm.replaceable_info);

        if let Some(boot_cfg) = boot_config {
            locked_vm.base.register_gunyah_sysbus_doorbells()?;
            let mut fdt_helper = FdtBuilder::new();
            locked_vm
                .generate_fdt_node(&mut fdt_helper)
                .with_context(|| MachineError::GenFdtErr)?;
            let fdt_vec = fdt_helper.finish()?;
            if !locked_vm.is_migrating() {
                locked_vm
                    .base
                    .sys_mem
                    .write(
                        &mut fdt_vec.as_slice(),
                        GuestAddress(boot_cfg.fdt_addr),
                        fdt_vec.len() as u64,
                        AddressAttr::Ram,
                    )
                    .with_context(|| MachineError::WrtFdtErr(boot_cfg.fdt_addr, fdt_vec.len()))?;
                locked_vm
                    .base
                    .hypervisor
                    .lock()
                    .unwrap()
                    .prepare_vm_start(boot_cfg.boot_pc, boot_cfg.fdt_addr, fdt_vec.len() as u64)
                    .with_context(|| "Failed to start Gunyah VM")?;
            }
        }
        register_shutdown_event(locked_vm.shutdown_req.clone(), vm.clone())
            .with_context(|| "Failed to register shutdown event")?;

        MigrationManager::register_vm_instance(vm.clone());
        MigrationManager::register_migration_instance(locked_vm.base.migration_hypervisor.clone());
        if let Err(e) = MigrationManager::set_status(MigrationStatus::Setup) {
            bail!("Failed to set migration status {}", e);
        }

        Ok(())
    }

    fn add_virtio_mmio_net(&mut self, vm_config: &mut VmConfig, cfg_args: &str) -> Result<()> {
        self.add_virtio_mmio_net(vm_config, cfg_args)
    }

    fn add_virtio_mmio_block(&mut self, vm_config: &mut VmConfig, cfg_args: &str) -> Result<()> {
        self.add_virtio_mmio_block(vm_config, cfg_args)
    }

    fn add_virtio_mmio_device(
        &mut self,
        name: String,
        device: Arc<Mutex<dyn VirtioDevice>>,
    ) -> Result<Arc<Mutex<VirtioMmioDevice>>> {
        self.add_virtio_mmio_device(name, device)
    }

    fn syscall_whitelist(&self) -> Vec<BpfRule> {
        syscall_whitelist()
    }
}

pub(crate) fn arch_ioctl_allow_list(bpf_rule: BpfRule) -> BpfRule {
    use hypervisor::gunyah::sys::{
        GH_VM_ANDROID_LEND_USER_MEM, GH_VM_SET_USER_MEM_REGION, GUNYAH_CREATE_VM,
        GUNYAH_VCPU_MMAP_SIZE, GUNYAH_VCPU_RUN, GUNYAH_VM_ADD_FUNCTION,
        GUNYAH_VM_REMOVE_FUNCTION, GUNYAH_VM_SET_BOOT_CONTEXT, GUNYAH_VM_SET_DTB_CONFIG,
        GUNYAH_VM_START,
    };
    bpf_rule
        .add_constraint(SeccompCmpOpt::Eq, 1, KVM_GET_ONE_REG() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, KVM_GET_DEVICE_ATTR() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, KVM_GET_REG_LIST() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, KVM_SET_ONE_REG() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, GUNYAH_CREATE_VM() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, GH_VM_SET_USER_MEM_REGION() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, GH_VM_ANDROID_LEND_USER_MEM() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, GUNYAH_VM_SET_DTB_CONFIG() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, GUNYAH_VM_START() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, GUNYAH_VM_ADD_FUNCTION() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, GUNYAH_VM_REMOVE_FUNCTION() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, GUNYAH_VCPU_RUN() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, GUNYAH_VCPU_MMAP_SIZE() as u32)
        .add_constraint(SeccompCmpOpt::Eq, 1, GUNYAH_VM_SET_BOOT_CONTEXT() as u32)
}

pub(crate) fn arch_syscall_whitelist() -> Vec<BpfRule> {
    vec![
        BpfRule::new(libc::SYS_epoll_pwait),
        BpfRule::new(libc::SYS_newfstatat),
        BpfRule::new(libc::SYS_unlinkat),
        BpfRule::new(libc::SYS_mkdirat),
        BpfRule::new(libc::SYS_nanosleep),
        BpfRule::new(libc::SYS_clock_nanosleep),
    ]
}

/// Trait that helps to generate all nodes in device-tree.
#[allow(clippy::upper_case_acronyms)]
trait CompileFDTHelper {
    /// Function that helps to generate memory nodes.
    fn generate_memory_node(&self, fdt: &mut FdtBuilder) -> Result<()>;
    /// Function that helps to generate the chosen node.
    fn generate_chosen_node(&self, fdt: &mut FdtBuilder) -> Result<()>;
}

impl CompileFDTHelper for LightMachine {
    fn generate_memory_node(&self, fdt: &mut FdtBuilder) -> Result<()> {
        let base_addr = if self.base.is_gunyah() {
            GUNYAH_RAM_BASE
        } else {
            MEM_LAYOUT[LayoutEntryType::Mem as usize].0
        };
        if self.base.numa_nodes.is_none() {
            let mem_size = self
                .base
                .sys_mem
                .memory_end_address()
                .raw_value()
                .saturating_sub(base_addr);
            let node = "memory";
            let memory_node_dep = fdt.begin_node(node)?;
            fdt.set_property_string("device_type", "memory")?;
            fdt.set_property_array_u64("reg", &[base_addr, mem_size])?;
            fdt.end_node(memory_node_dep)?;

            return Ok(());
        }

        // Set NUMA node information.
        let mut mem_base = base_addr;
        for (id, node) in self.base.numa_nodes.as_ref().unwrap().iter().enumerate() {
            let mem_size = node.1.size;
            let node = format!("memory@{:x}", mem_base);
            let memory_node_dep = fdt.begin_node(&node)?;
            fdt.set_property_string("device_type", "memory")?;
            fdt.set_property_array_u64("reg", &[mem_base, mem_size])?;
            fdt.set_property_u32("numa-node-id", id as u32)?;
            fdt.end_node(memory_node_dep)?;
            mem_base += mem_size;
        }

        Ok(())
    }

    fn generate_chosen_node(&self, fdt: &mut FdtBuilder) -> Result<()> {
        let node = "chosen";
        let boot_source = self.base.boot_source.lock().unwrap();

        let chosen_node_dep = fdt.begin_node(node)?;
        let cmdline = &boot_source.kernel_cmdline.to_string();
        fdt.set_property_string("bootargs", cmdline.as_str())?;

        let pl011_property_string =
            format!("/pl011@{:x}", MEM_LAYOUT[LayoutEntryType::Uart as usize].0);
        fdt.set_property_string("stdout-path", &pl011_property_string)?;

        if let Some(initrd) = &boot_source.initrd {
            fdt.set_property_u64("linux,initrd-start", initrd.initrd_addr)?;
            let initrd_end = initrd
                .initrd_addr
                .checked_add(initrd.initrd_size)
                .with_context(|| "initrd end overflow")?;
            fdt.set_property_u64("linux,initrd-end", initrd_end)?;
        }
        fdt.end_node(chosen_node_dep)
    }
}

impl device_tree::CompileFDT for LightMachine {
    fn generate_fdt_node(&self, fdt: &mut FdtBuilder) -> Result<()> {
        let node_dep = fdt.begin_node("")?;
        self.base.generate_fdt_node(fdt)?;
        self.generate_memory_node(fdt)?;
        self.generate_chosen_node(fdt)?;
        if self.base.is_gunyah() {
            let mem_size = self
                .base
                .sys_mem
                .memory_end_address()
                .raw_value()
                .saturating_sub(GUNYAH_RAM_BASE);
            let swiotlb = self.base.gunyah_swiotlb_range(mem_size);
            self.base.hypervisor.lock().unwrap().append_fdt_nodes(
                fdt,
                GUNYAH_RAM_BASE,
                mem_size,
                Some(swiotlb),
            )?;
        }
        fdt.end_node(node_dep)
    }
}
