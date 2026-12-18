---
minutes: 2
---

# Safe/Sound Operation vs Interface

- Three fields: `ptr`, `cap`, `len`.
- Each has a safety invariant.
- `Vec`'s `unsafe` code trusts them.

```rust,editable
use std::ptr::NonNull;

/// Roughly how `std::vec::Vec` is laid out (the real one adds an allocator
/// parameter and a `RawVec` layer).
pub struct Vec<T> {
    // Safety invariant: aligned for `T`. If `cap > 0` and `T` isn't zero-sized,
    // `ptr` points to an allocation for `cap` values of `T` from the global
    // allocator.
    ptr: NonNull<T>,
    // Safety invariant: the number of `T`s the allocation has room for.
    cap: usize,
    // Safety invariant: `len <= cap`, and the first `len` values are
    // initialized.
    len: usize,
}
```

<details>

- **Opens with:** What if the promise is about a type's fields? `Vec` is the
  example: its `unsafe` code trusts its own fields.
- **Walk through first:** "A simplified `Vec<T>`: three private fields, `ptr`,
  `cap`, and `len`, each with a comment giving its safety invariant."

- **Goal:** students see that unsafe and unsound describe interfaces, not
  operations: the same field write is sound behind one interface and unsound
  behind another. **Arc:** what's inside a `Vec` → `push`: safe, with `unsafe`
  inside → `set_len` → `truncate` → delete half of `truncate` → four ways to
  read `x[0]` → three shapes of sound code → exercise.

- The running example, opened up. The real
  [`Vec`](https://doc.rust-lang.org/std/vec/struct.Vec.html#guarantees) adds
  `RawVec` and an allocator parameter, but the invariants are the same.
- The fields are private, so only `Vec`'s own module can break these invariants.
  Every `unsafe` block in `Vec` relies on them.
- When `cap` is 0, `ptr` is `NonNull::dangling()`: non-null and aligned, but
  pointing at nothing.
  [Null Checks Don't Make It Sound](06-fixing-an-unsound-logger/01-null-checks-dont-make-it-sound.md)
  showed that's not "valid".
- Ask: which field would you least want a caller to write? (Hold the answer for
  [`set_len`](07-operation-vs-interface/02-set-len.md).)

</details>
