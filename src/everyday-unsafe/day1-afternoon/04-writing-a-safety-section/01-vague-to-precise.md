---
minutes: 2
---

# From Vague to Precise

- "Valid" names no property.
- List each property, and how long.

```rust,editable
/// Version 1, vague:
///
/// # Safety
///
/// `ptr` must be valid.
pub unsafe fn sum_v1(ptr: *const u32, len: usize) -> u32 {
    todo!()
}

/// Version 2, precise:
///
/// # Safety
///
/// The caller must ensure that, for the duration of the call:
///
/// - `ptr` is non-null and aligned for `u32`;
/// - `ptr` points to `len` consecutive initialized `u32`s in one allocation;
/// - nothing writes to those `u32`s.
pub unsafe fn sum_v2(ptr: *const u32, len: usize) -> u32 {
    // SAFETY: Each requirement of `slice::from_raw_parts` is a bullet in this
    // function's `# Safety` section. `len * 4 <= isize::MAX` follows from the
    // `u32`s being in one allocation.
    unsafe { std::slice::from_raw_parts(ptr, len) }.iter().sum()
}
```

<details>

- **Walk through first:** Two copies of the same `unsafe fn`: `sum_v1` has a
  one-line `# Safety`, "`ptr` must be valid"; `sum_v2` has three bullets and a
  body that builds a slice and sums it.

- **Point:** "valid" names no property. A precise `# Safety` section lists each
  property and how long it must hold.

- Ask: "Is a dangling pointer 'valid' if `len` is 0? Is a pointer to
  uninitialized memory 'valid'?" Version 1 can't answer either.
- If asked: "For memory accesses of size zero, _every_ non-null pointer is valid
  for reads/writes"
  ([`std::ptr` Safety](https://doc.rust-lang.org/std/ptr/index.html#safety)). So
  a dangling non-null pointer is valid for `len == 0`, but `from_raw_parts`
  still requires it to be non-null and aligned.
- Version 2 answers who ("the caller"), what (three properties), and until when
  ("for the duration of the call").
- A good test: the callee's `SAFETY:` comment becomes "each requirement is a
  bullet in my `# Safety`".
- Day 2's
  [The Raw Pointer Checklist](../../day2-morning/07-the-raw-pointer-checklist.md)
  gives the full list that "valid" stands for. Today's list is enough for
  [`from_raw_parts`](https://doc.rust-lang.org/std/slice/fn.from_raw_parts.html#safety).

</details>
