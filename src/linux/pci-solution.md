---
minutes: 15
---

<!--
Copyright 2026 Google LLC
SPDX-License-Identifier: CC-BY-4.0
-->

# Solution: Interrupts

You can find the full solution code below. This code can also be found in [`samples/rust/rust_driver_pci_edu.rs`](https://github.com/Darksonn/linux/blob/rfl-course-edu/samples/rust/rust_driver_pci_edu.rs).

```rust,ignore
// SPDX-License-Identifier: GPL-2.0
#![allow(unused_variables, unused_imports, dead_code)]
//! Rust PCI EDU driver exercise with a DRM class device interface.

use kernel::{
    device::{Bound, Core, DeviceContext},
    drm,
    drm::ioctl,
    drm::Registered,
    io::{poll, register, Io},
    irq, pci,
    prelude::*,
    sync::aref::ARef,
    time, uapi,
};

mod regs {
    use super::*;

    register! {
        base: kernel::io::Region<END>;

        pub(super) ID: u32 @ 0x00;
        pub(super) LIVENESS: u32 @ 0x04;
        pub(super) FACTORIAL: u32 @ 0x08;
        pub(super) STATUS(u32) @ 0x20 {
            0:0 computing;
            7:7 irq;
        }
        pub(super) IRQ_STATUS: u32 @ 0x24;
        pub(super) IRQ_RAISE: u32 @ 0x60;
        pub(super) IRQ_ACKNOWLEDGE: u32 @ 0x64;
    }

    pub(super) const END: usize = 0x80;
}

struct EduDriver;

#[pin_data(PinnedDrop)]
struct EduPciData<'bound> {
    pdev: ARef<pci::Device>,
    #[pin]
    _reg: drm::Registration<'bound, EduDriver>,
}

#[pin_data]
struct EduDrmData<'drm> {
    #[pin]
    _irq: irq::Registration<'vectors, EduIrqHandler<'bar, 'drm>>,
    vectors: pci::IrqVectorRegistration<'drm>,
    bar: pci::Bar<'drm, { regs::END }>,
}

#[pin_data]
struct EduIrqHandler<'bar, 'bound> {
    pdev: &'bound pci::Device<Bound>,
    bar: &'bar pci::Bar<'bound, { regs::END }>,
}

struct EduFile;

#[pin_data]
struct EduObject {}

impl irq::Handler for EduIrqHandler<'_, '_> {
    fn handle(&self) -> irq::IrqReturn {
        let status = self.bar.read(regs::IRQ_STATUS);
        if status == 0 {
            return irq::IrqReturn::None;
        }

        dev_info!(
            self.pdev,
            "QEMU EDU DRM IRQ handled! status=0x{:x}\n",
            status
        );
        self.bar.write(regs::IRQ_ACKNOWLEDGE, status);

        irq::IrqReturn::Handled
    }
}

impl drm::file::DriverFile for EduFile {
    type Driver = EduDriver;

    fn open(_dev: &drm::Device<EduDriver>) -> Result<Pin<KBox<Self>>> {
        Ok(KBox::new(Self, GFP_KERNEL)?.into())
    }
}

impl EduFile {
    fn get_id(
        _dev: &drm::Device<EduDriver, Registered>,
        reg_data: &EduDrmData<'_>,
        arg: &mut uapi::drm_edu_get_id,
        _file: &drm::File<Self>,
    ) -> Result<u32> {
        arg.id = reg_data.bar.read(regs::ID);
        Ok(0)
    }

    fn test_liveness(
        _dev: &drm::Device<EduDriver, Registered>,
        reg_data: &EduDrmData<'_>,
        arg: &mut uapi::drm_edu_test_liveness,
        _file: &drm::File<Self>,
    ) -> Result<u32> {
        reg_data.bar.write(regs::LIVENESS, arg.val);
        arg.inv = reg_data.bar.read(regs::LIVENESS);
        Ok(0)
    }

    fn compute_factorial(
        _dev: &drm::Device<EduDriver, Registered>,
        reg_data: &EduDrmData<'_>,
        arg: &mut uapi::drm_edu_compute_factorial,
        _file: &drm::File<Self>,
    ) -> Result<u32> {
        let bar = &reg_data.bar;
        bar.write(regs::FACTORIAL, arg.val);

        poll::read_poll_timeout(
            || Ok(bar.read(regs::STATUS)),
            |status: &regs::STATUS| status.computing().get() == 0,
            time::Delta::from_millis(1),
            time::Delta::from_millis(100),
        )?;

        arg.res = bar.read(regs::FACTORIAL);
        Ok(0)
    }

    fn test_irq(
        _dev: &drm::Device<EduDriver, Registered>,
        reg_data: &EduDrmData<'_>,
        arg: &mut uapi::drm_edu_test_irq,
        _file: &drm::File<Self>,
    ) -> Result<u32> {
        reg_data.bar.write(regs::IRQ_RAISE, arg.val);
        Ok(0)
    }
}

impl drm::gem::DriverObject for EduObject {
    type Driver = EduDriver;
    type Args = ();

    fn new(
        _dev: &drm::Device<EduDriver>,
        _size: usize,
        _args: Self::Args,
    ) -> impl PinInit<Self, Error> {
        try_pin_init!(EduObject {})
    }
}

#[vtable]
impl drm::Driver for EduDriver {
    type Data = ();
    type RegistrationData<'drm> = EduDrmData<'drm>;
    type File = EduFile;
    type Object = drm::gem::Object<EduObject>;
    type ParentDevice<Ctx: DeviceContext> = pci::Device<Ctx>;

    const INFO: drm::DriverInfo = drm::DriverInfo {
        major: 1,
        minor: 0,
        patchlevel: 0,
        name: c"qemu-edu-drm",
        desc: c"QEMU PCI EDU DRM Driver",
    };

    const FEAT_RENDER: bool = true;

    kernel::declare_drm_ioctls! {
        (EDU_GET_ID, drm_edu_get_id, ioctl::RENDER_ALLOW, EduFile::get_id),
        (EDU_TEST_LIVENESS, drm_edu_test_liveness, ioctl::RENDER_ALLOW, EduFile::test_liveness),
        (EDU_COMPUTE_FACTORIAL, drm_edu_compute_factorial, ioctl::RENDER_ALLOW, EduFile::compute_factorial),
        (EDU_TEST_IRQ, drm_edu_test_irq, ioctl::RENDER_ALLOW, EduFile::test_irq),
    }
}

impl pci::Driver for EduDriver {
    type IdInfo = ();
    type Data<'bound> = EduPciData<'bound>;

    const ID_TABLE: pci::IdTable<Self::IdInfo> = &PCI_TABLE;

    fn probe<'bound>(
        pdev: &'bound pci::Device<Core<'_>>,
        _info: Option<&'bound Self::IdInfo>,
    ) -> impl PinInit<Self::Data<'bound>, Error> + 'bound {
        pin_init::pin_init_scope(move || {
            dev_info!(
                pdev,
                "Probe QEMU EDU PCI DRM driver (PCI ID: {}, 0x{:x}).\n",
                pdev.vendor_id(),
                pdev.device_id()
            );

            pdev.enable_device_mem()?;
            pdev.set_master();

            let bar = pdev.iomap_region_sized::<{ regs::END }>(0, c"qemu_edu_drm")?;
            let unreg_dev = drm::UnregisteredDevice::<EduDriver>::new(pdev, Ok(()))?;

            let reg_data = try_pin_init!(EduDrmData {
                bar,
                vectors: pdev.alloc_irq_vectors(1, 1, pci::IrqTypes::all())?,
                // SAFETY: `_irq` is stored in `EduDrmData` (inside `_reg`) and dropped when the
                // DRM device is unbound; it is never forgotten.
                _irq <- unsafe {
                    irq::Registration::new(
                        vectors.index(0)?.into(),
                        irq::Flags::SHARED,
                        c"qemu_edu_drm",
                        try_pin_init!(EduIrqHandler {
                            pdev,
                            bar,
                        }),
                    )
                },
            });

            // SAFETY: `_reg` is stored in `EduPciData` and dropped when the PCI driver is
            // unbound; it is never forgotten.
            let _reg = unsafe { drm::Registration::new(pdev.as_ref(), unreg_dev, reg_data) };

            Ok(try_pin_init!(EduPciData {
                pdev: pdev.into(),
                _reg <- _reg,
            }))
        })
    }
}

#[pinned_drop]
impl PinnedDrop for EduPciData<'_> {
    fn drop(self: Pin<&mut Self>) {
        dev_info!(self.pdev, "Remove QEMU EDU PCI DRM driver.\n");
    }
}

kernel::pci_device_table!(
    PCI_TABLE,
    <EduDriver as pci::Driver>::IdInfo,
    [(pci::DeviceId::from_id(pci::Vendor::QEMU, 0x11e8), ())]
);

kernel::module_pci_driver! {
    type: EduDriver,
    name: "rust_driver_pci_edu_drm",
    authors: ["Your Name"],
    description: "QEMU PCI EDU driver with DRM class device interface",
    license: "GPL v2",
}
```
