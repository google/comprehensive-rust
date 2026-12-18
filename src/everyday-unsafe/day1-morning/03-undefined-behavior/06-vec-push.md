---
minutes: 2
---

# Why UB Exists: `Vec::push`

- `push` writes through `ptr`, unchecked.
- Java checks for null on every store.
- Rust doesn't: it's UB, not an exception.

```rust,ignore,editable
pub fn push(&mut self, value: T) {
    if self.len == self.cap {
        self.grow(); // Afterward, `len < cap`.
    }
    // SAFETY: `len < cap`, so slot `len` is inside the allocation.
    unsafe { self.ptr.as_ptr().add(self.len).write(value) };
    self.len += 1;
}
```

<details>

- **Walk through first:** "`push` grows the buffer when `len == cap`. Then, in
  an `unsafe` block, it writes `value` at slot `len` through `ptr`, and bumps
  `len`."

- **Point:** UB is what lets Rust skip checks: `push` writes through its pointer
  with no null check, where Java has to check every store.

- Introduce `Vec` as the running example. We'll open it up in
  [Operation vs Interface](../07-operation-vs-interface.md).
- Java defines what happens on a null or out-of-bounds store: an exception. So
  the runtime has to check, every time.
- Rust says those cases are UB, so it doesn't have to check. `push` keeps
  `len < cap` itself, and pays for nothing else.
- If asked:
  [`ptr.add`](https://doc.rust-lang.org/std/primitive.pointer.html#method.add)
  is itself `unsafe`, not just the `write`. The result must stay in bounds of
  the same allocation, and the offset can't wrap around.
  [`wrapping_add`](https://doc.rust-lang.org/std/primitive.pointer.html#method.wrapping_add)
  is the safe version: computing the pointer is always safe, but using it
  outside its allocation is still UB.
- The rules behind UB are what pay for zero-cost code like this.

</details>
