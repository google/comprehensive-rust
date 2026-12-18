---
minutes: 1
---

# What `unsafe` Doesn't Do

- The borrow checker still runs.
- Types are still checked.
- It unlocks a few extra operations.

```rust,compile_fail,editable
fn main() {
    let mut v = vec![1, 2, 3];
    unsafe {
        let first = &v[0];
        v.push(4); // Still an error: `unsafe` doesn't turn off borrowck.
        println!("{first}");
    }
}
```

<details>

- **Walk through first:** "This is the borrow-checker example from the start of
  the section: take `&v[0]`, `push`, then print `first`. The only change is that
  the body is now inside an `unsafe` block."

- **Point:** `unsafe` turns off no checks: the borrow checker and type checks
  still run, and it only unlocks a few extra operations.

- The same code as [Purpose of `unsafe`](../01-purpose-of-unsafe.md), inside
  `unsafe`. Same error.
- [The extra operations](https://doc.rust-lang.org/reference/unsafety.html):
  dereference a raw pointer, call an `unsafe fn`, access a `static mut`, read a
  `union` field, and `unsafe impl` a trait. There are a few more, such as
  `unsafe extern` blocks.
- Usual wrong answer: "`unsafe` turns off Rust's checks." It turns off none of
  them. It only permits these operations.
- **Bridge to next:** What happens when the human is wrong?

</details>
