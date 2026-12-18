---
minutes: 2
---

# Answer Every Bullet

- One line per bullet of the callee's `# Safety`.
- Each line says where the evidence is.

{{#include ../../_shared/from-raw-parts-table.md}}

```rust,editable
/// # Safety
///
/// `ptr` must be non-null, aligned, and point to `len` initialized `u16`s in
/// one live allocation that nothing mutates for `'a`.
pub unsafe fn as_slice<'a>(ptr: *const u16, len: usize) -> &'a [u16] {
    // SAFETY: The requirements of `slice::from_raw_parts`:
    // 1. Non-null and aligned: required by this function's `# Safety`.
    // 2. Valid for reads of `len * 2` bytes in one allocation: per `# Safety`.
    // 3. Points to `len` initialized `u16`s: required by `# Safety`.
    // 4. Not mutated for `'a`: required by `# Safety`.
    // 5. `len * 2 <= isize::MAX`: follows from fitting in one allocation.
    unsafe { std::slice::from_raw_parts(ptr, len) }
}
```

<details>

- **Walk through first:** `as_slice` is an `unsafe fn` whose `# Safety` is one
  paragraph. Inside is one `from_raw_parts` call, with a `SAFETY:` comment
  numbered 1-5 to match the table rows.

- **Point:** a `SAFETY:` comment has one line per bullet of the callee's
  `# Safety`, so a reviewer can check each one. Inside an `unsafe fn`, "my
  caller promised it" is valid evidence.

- Lines 1-5 match rows 1-5 of the table above, from
  [A Long List](../02-reading-a-safety-section/06-a-long-list.md).
- Here every answer is "my caller promised it". That's fine: this function is
  `unsafe` too, so it passes the requirements up in its own `# Safety`.
- A reviewer can check each line against
  [the docs](https://doc.rust-lang.org/std/slice/fn.from_raw_parts.html#safety),
  one at a time. Nothing is hidden in "the pointer is valid".
- Ask: "Which line would you have forgotten?" Often the last one.

</details>
