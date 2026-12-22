---
minutes: 15
---

<!--
Copyright 2026 Google LLC
SPDX-License-Identifier: CC-BY-4.0
-->

# Solution: Factorial

You can find the solution code below. This code builds on top of the **Device ID and Liveness** solution, adding register definitions and the `compute_factorial` callback using `read_poll_timeout` to sleep-poll the hardware status register.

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
        }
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
    bar: pci::Bar<'drm, { regs::END }>,
}

struct EduFile;

#[pin_data]
struct EduObject {}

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
            let reg_data = try_pin_init!(EduDrmData { bar });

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

## Stretch Goal: Synchronizing Access with `Mutex`

To serialize concurrent `compute_factorial` calls, add a pinned `Mutex<()>` to `EduDrmData` and hold its guard across the register write, poll, and read:

```diff
-    sync::aref::ARef,
+    sync::{aref::ARef, new_mutex, Mutex},
@@
 #[pin_data]
 struct EduDrmData<'drm> {
     bar: pci::Bar<'drm, { regs::END }>,
+    #[pin]
+    fact_lock: Mutex<()>,
 }
@@
     fn compute_factorial(
         _dev: &drm::Device<EduDriver, Registered>,
         reg_data: &EduDrmData<'_>,
         arg: &mut uapi::drm_edu_compute_factorial,
         _file: &drm::File<Self>,
     ) -> Result<u32> {
+        let _guard = reg_data.fact_lock.lock();
         let bar = &reg_data.bar;
         bar.write(regs::FACTORIAL, arg.val);
@@
-            let reg_data = try_pin_init!(EduDrmData { bar });
+            let reg_data = try_pin_init!(EduDrmData {
+                bar,
+                fact_lock <- new_mutex!(()),
+            });
```

<details>

- Point out `let _guard = reg_data.fact_lock.lock();` (not `let _ = ...`, which drops the guard immediately!).
- Since `read_poll_timeout` sleeps, using a `Mutex` (a sleeping lock) rather than a `SpinLock` is essential here.

</details>
