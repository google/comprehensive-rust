---
minutes: 1
---

# `truncate` Writes the Same Field

- A safe `set_len` lets safe code break `get`, which trusts `len`.
- `truncate` also writes `len`, and it's safe.
- What's the difference from `set_len`?

```rust
# use std::ptr::NonNull;
# pub struct Vec<T> {
#     ptr: NonNull<T>,
#     cap: usize,
#     len: usize,
# }
impl<T> Vec<T> {
    // The safe `set_len` from the last slide: unsound.
    pub fn set_len(&mut self, new_len: usize) {
        self.len = new_len;
    }

    pub fn truncate(&mut self, len: usize) {
        if len >= self.len {
            return;
        }
        let old_len = self.len;
        self.len = len; // The same field write as `set_len`.
        for i in len..old_len {
            // SAFETY: `i < old_len`, so the value is initialized, and it's no
            // longer counted by `len`, so nothing else will drop it.
            unsafe { self.ptr.as_ptr().add(i).drop_in_place() };
        }
    }
}
```

<details>

- **Walk through first:** "The safe `set_len` from the last slide, then
  `truncate`: it returns early unless `len` is shrinking, sets `self.len`, then
  drops each removed value with `drop_in_place`."
- **Answer is on the next slide**
  ([Delete Half of `truncate`](04-delete-half.md)): not the operation, the
  interface: `truncate` only shrinks, so no caller can break `len`.

- **Answer:** a safe `set_len` lets `v.set_len(100)` break `get`. **Question:**
  `truncate` writes the same field and is safe: what's different? The answer is
  on [Delete Half of `truncate`](04-delete-half.md).

- Answer to the question on [`set_len` Is Just a Field Write](02-set-len.md):
  `set_len` is `unsafe` because a safe one lets `v.set_len(100)` break `get`,
  with no `unsafe` in the caller.
- Shrinking can't break the `len` invariant: the first `len` values were already
  initialized.
- Dropping the removed values keeps their destructors running, and `len` stops
  covering them, so each is dropped exactly once.
- `len` is updated before the drops, like in the standard library. Why that
  order matters comes on Day 2, with panics, in
  [Fix: Leak Instead](../../day2-morning/05-panics-leaks-and-drop-guarantees/04-leak-instead.md).
- Ask: what's the difference between `set_len` and `truncate`? Usual wrong
  answer: "`truncate` does something safer". Expected answer: not the operation.
  The interface. [Delete Half of `truncate`](04-delete-half.md) opens with that.

</details>
