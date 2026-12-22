---
minutes: 20
---

<!--
Copyright 2026 Google LLC
SPDX-License-Identifier: CC-BY-4.0
-->

# Interrupts

```rust,ignore
#[pin_data]
struct TestDrmData<'drm> {
    #[pin]
    _irq: irq::Registration<'vectors, TestIrqHandler<'bar, 'drm>>,
    vectors: pci::IrqVectorRegistration<'drm>,
    bar: pci::Bar<'drm, { regs::END }>,
}

#[pin_data]
struct TestIrqHandler<'bar, 'bound> {
    pdev: &'bound pci::Device<Bound>,
    bar: &'bar pci::Bar<'bound, { regs::END }>,
}

impl irq::Handler for TestIrqHandler<'_, '_> {
    fn handle(&self) -> irq::IrqReturn {
        dev_info!(self.pdev, "IRQ handled!\n");
        irq::IrqReturn::Handled
    }
}
```

In `pci::Driver::probe`:

```rust,ignore
let reg_data = try_pin_init!(TestDrmData {
    bar,
    vectors: pdev.alloc_irq_vectors(1, 1, pci::IrqTypes::all())?,
    // SAFETY: `_irq` is stored in `TestDrmData` and dropped before PCI unbind.
    _irq <- unsafe {
        irq::Registration::new(
            vectors.index(0)?.into(),
            irq::Flags::SHARED,
            c"pci_testdev_drm",
            try_pin_init!(TestIrqHandler { pdev, bar }),
        )
    },
});
```

## Writing an Interrupt Handler

`Handler::handle(&self)` runs in **hardirq (atomic) context** and returns an `irq::IrqReturn`:

- **`IrqReturn::None`** (`IRQ_NONE`): This device did not raise the interrupt (essential when sharing an IRQ line via `irq::Flags::SHARED`).
- **`IrqReturn::Handled`** (`IRQ_HANDLED`): This device raised the interrupt and we handled it.

What to put in `handle(&self)`:
- Read the device's interrupt status register; if no bits are set, return `IrqReturn::None`.
- Acknowledge/clear the interrupt in hardware so it stops firing, and wake/notify any waiters or record minimal state.
- **Never sleep** (no `Mutex`, no `GFP_KERNEL`, no blocking I/O). Share mutable state with process context using `SpinLockIrq` or atomics, and defer heavy or sleeping work to a `ThreadedRegistration` or workqueue.

<details>

- **Self-referential `#[pin_data]` field lifetimes (`'vectors`, `'bar`):**
  - `#[pin_data]` synthesizes a field lifetime for each field (named `'vectors` and `'bar` after the `vectors` and `bar` fields—which is why they don't appear in `TestDrmData<'drm>`'s generic parameter list).
  - `_irq` borrows `vectors` (via `'vectors`) and `bar` (via `'bar`) inside the same pinned `TestDrmData` struct.
  - Because Rust drops struct fields in declaration order, `_irq` is declared **before** `vectors` and `bar` so the IRQ handler is unregistered (`free_irq`) before the vectors are freed or the BAR is unmapped.
  - Inside `try_pin_init!`, fields can be initialized in dependency order (`bar` and `vectors` first, then `_irq` borrowing them).
- **Interrupt Context Rules (`handle(&self)`):**
  - Runs in **atomic / hardirq context**: never sleep, never lock a `Mutex`, never allocate with `GFP_KERNEL`. Use `SpinLockIrq` or atomics if you need to mutate state shared with process context (a plain `SpinLock` deadlocks if the interrupt arrives while process context holds it).
  - Return `IrqReturn::Handled` if our device raised the interrupt, or `IrqReturn::None` if the interrupt line is shared and our device's status register is `0`.
- **Why `irq::Registration::new` is `unsafe`:** If the caller leaked (`mem::forget`) the `irq::Registration` instead of dropping it before PCI `unbind`, the kernel would keep a dangling pointer to `TestIrqHandler` past `'bound`. When dropped normally, `irq::Registration` calls `free_irq()`, which waits for any running ISR to finish before returning.
- **Common `try_pin_init!` pitfalls in the exercise:** Struct declaration order is drop order (`_irq` first), while `try_pin_init!` initializes in dependency order (`bar` and `vectors` first); use `<-` for pin-initializers and `:` for values; avoid shadowing field names with outer local variables. Note also that `#[pin_data]` field lifetimes (`'vectors`, `'bar`) are an upstream feature not yet available in 6.12/6.18 LTS kernels (which use `Arc` instead).

</details>
