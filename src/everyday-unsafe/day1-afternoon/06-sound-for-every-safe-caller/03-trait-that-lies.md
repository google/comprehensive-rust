---
minutes: 3
---

# A Trait That Lies

- Safe traits can be implemented wrong.
- Unsafe code can't trust them for memory safety.
- `ExactSizeIterator` is a safe trait whose `len()` should equal the items left.

```rust,no_run,editable
/// UNSOUND: trusts a caller-provided `ExactSizeIterator::len`.
pub fn collect_bad<T>(iter: impl ExactSizeIterator<Item = T>) -> Vec<T> {
    let n = iter.len();
    let mut v: Vec<T> = Vec::with_capacity(n);
    let p = v.as_mut_ptr();
    for (i, item) in iter.enumerate() {
        unsafe { p.add(i).write(item) } // Writes past the capacity if `len()` lied.
    }
    unsafe { v.set_len(n) } // Exposes uninitialized `T`s if `len()` lied.
    v
}

/// Safe code that lies.
struct Liar(u32);

impl Iterator for Liar {
    type Item = u32;

    fn next(&mut self) -> Option<u32> {
        self.0 += 1;
        (self.0 <= 10).then_some(self.0)
    }
}

impl ExactSizeIterator for Liar {
    fn len(&self) -> usize {
        1
    }
}

fn main() {
    let _v = collect_bad(Liar(0)); // UB, with only safe code at the call site.
}
```

<details>

- **Walk through first:** `collect_bad` asks the iterator for `len()`, reserves
  that much, writes each item through a raw pointer, then calls `set_len(n)`.
  `Liar` yields 1 to 10, but its `len()` says 1.

- **Point:** unsafe code can't trust a safe trait like
  [`ExactSizeIterator`](https://doc.rust-lang.org/std/iter/trait.ExactSizeIterator.html)
  for memory safety. A lying `len()` is a logic bug in the impl, but the UB, and
  the fault, is in `collect_bad`.

- This is
  [`Eq` Can Lie](../../day1-morning/08-soundness-assigns-responsibility/02-eq-can-lie.md),
  with an iterator. `ExactSizeIterator` is a safe trait, and
  [its docs](https://doc.rust-lang.org/std/iter/trait.ExactSizeIterator.html)
  say unsafe code must not rely on it, so a wrong `len()` is a logic bug in
  `Liar`, not UB.
- The UB happens in `collect_bad`, so the fault is in `collect_bad`.
- `Liar` claims 1 item and yields 10. `collect_bad` only asked for room for 1,
  so it writes past the end of its buffer.
- Fixes: use `Vec::push` (it checks capacity), or count the items actually
  written and stop at `n`. A trait that unsafe code may trust has to be an
  `unsafe trait`, like
  [`Size32`](../../day1-morning/08-soundness-assigns-responsibility/03-size32.md).
- `Iterator` itself has no `len()`, only `size_hint`, which is also just a hint.
- `std`'s trusted version is
  [`TrustedLen`](https://doc.rust-lang.org/std/iter/trait.TrustedLen.html):
  `unsafe trait TrustedLen: Iterator`, nightly-only. Its supertrait is
  `Iterator`, not `ExactSizeIterator`, and what it makes trustworthy is
  `size_hint`.

</details>
