---
minutes: 2
---

# Fix: A Guard

- [`DropGuard`](https://doc.rust-lang.org/std/mem/struct.DropGuard.html) runs a
  closure on return _and_ during unwinding. Requires Rust 1.100.
- Its closure sets the length right.
- C++: RAII for exception safety.

```rust,editable
use std::mem::DropGuard;

pub fn retain_in_place<T>(v: &mut Vec<T>, mut keep: impl FnMut(&T) -> bool) {
    let len = v.len();
    // SAFETY: `0 <= capacity`, and there are no elements in `0..0`. If the
    // guard never ran, we'd leak.
    unsafe { v.set_len(0) };
    // `g.0` is the `Vec`, and `g.1` is `kept`: slots `0..kept` hold the kept
    // elements.
    let mut g = DropGuard::new((v, 0), |(v, kept)| {
        // SAFETY: Slots `0..kept` are initialized, and `kept <= capacity`.
        unsafe { v.set_len(kept) }
    });
    let p = g.0.as_mut_ptr();
    for i in 0..len {
        // SAFETY: `i < len`, and slot `i` hasn't been read yet.
        let item = unsafe { p.add(i).read() };
        if keep(&item) {
            // SAFETY: `g.1 <= i`, and slot `g.1` was already moved out.
            unsafe { p.add(g.1).write(item) };
            g.1 += 1;
        }
    }
} // `g` is dropped here, or during unwinding, and sets the length.
```

<details>

- **Point:** a guard's closure sets the length right even during unwinding, but
  the `set_len(0)` fallback is what keeps it sound.

- One change from [Fix: Leak Instead](04-leak-instead.md): the final `set_len`
  moved into a `DropGuard`'s closure, so it also runs when `keep` panics.
- `DropGuard::new(value, closure)` derefs to `value`, so the loop uses `g.0` and
  `g.1` directly. When `g` drops, the closure gets `value` back.
- On a panic, the kept elements stay in the `Vec`. Only the unread tail leaks.
- `set_len(0)` stays as the fallback: the guard makes the result better, but
  soundness doesn't depend on it running. That's the point of
  [Don't Count on a Destructor](06-no-destructor.md).
- It runs on a `?` early return too.
  [`DropGuard::dismiss`](https://doc.rust-lang.org/std/mem/struct.DropGuard.html)
  returns the value without running the closure, for all-or-nothing updates: the
  [Rust 1.100 announcement](https://blog.rust-lang.org/2026/11/12/Rust-1.100.0/)
  rolls back a `Vec` if any parse fails, and dismisses the guard on success.
- Before Rust 1.100, write the guard by hand: a small struct holding `&mut Vec`
  and `kept`, whose `Drop` calls `set_len`. Or use the `scopeguard` crate.
- `std`'s `retain` works this way. Its guard also moves the unread tail down, so
  nothing leaks at all.

</details>
