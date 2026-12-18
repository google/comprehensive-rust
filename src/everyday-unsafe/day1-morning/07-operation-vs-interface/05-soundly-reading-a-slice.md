---
minutes: 3
---

# Soundly reading a slice

- The same operation each time: get the first element.
- Which are sound?
- Which are `unsafe` to call?

```rust,editable
pub fn first_index(x: &[i8]) -> i8 {
    x[0]
}

pub fn first_or_assert(x: &[i8]) -> i8 {
    assert!(!x.is_empty());
    // SAFETY: The `assert!` above guarantees `0 < x.len()`.
    unsafe { *x.get_unchecked(0) }
}

/// The caller must pass a non-empty slice.
pub fn first_unchecked_safe(x: &[i8]) -> i8 {
    // SAFETY: The docs say `x` must be non-empty.
    unsafe { *x.get_unchecked(0) }
}

/// # Safety
///
/// The caller must ensure that `x` is non-empty.
pub unsafe fn first_unchecked(x: &[i8]) -> i8 {
    // SAFETY: The caller guarantees `0 < x.len()`.
    unsafe { *x.get_unchecked(0) }
}
```

<details>

- **Walk through first:** "Four functions. `first_index` indexes `x[0]`.
  `first_or_assert` asserts `x` isn't empty, then calls `get_unchecked(0)`.
  `first_unchecked_safe` has a doc comment saying non-empty, and calls
  `get_unchecked(0)`. `first_unchecked` is an `unsafe fn` whose `# Safety` says
  non-empty."
- **Answer is on the next slide**
  ([Safe, Checked, or `unsafe fn`](06-safe-checked-or-unsafe-fn.md)): only
  `first_unchecked_safe` is unsound (a doc comment on a safe `fn` binds nobody);
  only `first_unchecked` is `unsafe` to call.

- **Question:** students place four reads of `x[0]` in the safe/`unsafe` ×
  sound/unsound grid (only `first_unchecked_safe` is unsound). The answer is on
  [Safe, Checked, or `unsafe fn`](06-safe-checked-or-unsafe-fn.md).

- Place each function in the grid:

  | Interface | Sound                            | Unsound                |
  | --------- | -------------------------------- | ---------------------- |
  | Safe      | `first_index`, `first_or_assert` | `first_unchecked_safe` |
  | `unsafe`  | `first_unchecked`                |                        |

- `first_index` and `first_or_assert` both panic on an empty slice. A panic is a
  bug, not UB.
- Usual wrong answer: "`first_unchecked_safe` is sound, its docs say non-empty".
  `first_unchecked_safe(&[])` is safe to call, and reads out of bounds. Its doc
  comment isn't a `# Safety` section on an `unsafe fn`, so the compiler can't
  make callers read it.
- [Safe, Checked, or `unsafe fn`](06-safe-checked-or-unsafe-fn.md) opens with
  the answer.
- Usual question: "can an `unsafe fn` be unsound?" Yes, if its `# Safety`
  section misses a requirement. That's the empty cell.

</details>
