---
minutes: 1
---

# Non-Null, Even for Zero

- Bullet 1: non-null, even for `len == 0`.
- `(NULL, 0)` breaks it.
- Answering each bullet finds the bug.

{{#include ../../_shared/from-raw-parts-table.md}}

```rust,editable
use std::slice;

/// # Safety
///
/// If `ptr` is non-null, it must be aligned and point to `len` initialized
/// `u16`s in one live allocation that nothing mutates for `'a`.
pub unsafe fn items<'a>(ptr: *const u16, len: usize) -> &'a [u16] {
    if ptr.is_null() {
        return &[]; // The C library's "no items".
    }
    // SAFETY: The requirements of `slice::from_raw_parts`:
    // 1. Non-null: checked above. Aligned: required by `# Safety`.
    // 2. Valid for reads of `len * 2` bytes in one allocation: per `# Safety`.
    // 3. Points to `len` initialized `u16`s: required by `# Safety`.
    // 4. Not mutated for `'a`: required by `# Safety`.
    // 5. `len * 2 <= isize::MAX`: follows from fitting in one allocation.
    unsafe { slice::from_raw_parts(ptr, len) }
}
```

<details>

- **Walk through first:** `items` is `as_slice` with one change: it returns
  `&[]` when `ptr` is null. Line 1 of the `SAFETY:` comment now says "checked
  above".

- **Answer:** `(NULL, 0)` breaks non-null, which applies even for `len == 0`,
  then the takeaway: answering each bullet on its own line is what finds the
  bug.

- Answer to the question on [The Empty Array from C](02-empty-array-from-c.md):
  `(NULL, 0)` breaks bullet 1.
- [The docs](https://doc.rust-lang.org/std/slice/fn.from_raw_parts.html#safety)
  say non-null and aligned even for length 0.
- Why: a `&[T]` is never null, and `Option<&[T]>` uses null to mean `None`.
- The fix: `as_slice` from [Answer Every Bullet](01-answer-every-bullet.md) (a
  bare `from_raw_parts` call) with one change. The C library may return null
  when there are no items, so check for it and return `&[]`.
- Writing "Non-null: ..." on its own line is what makes you ask the question. A
  one-line "the pointer is valid" would have hidden it.
- [`NonNull::dangling()`](https://doc.rust-lang.org/std/ptr/struct.NonNull.html#method.dangling)
  with length 0 is the other fix the docs suggest.

</details>
