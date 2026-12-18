---
minutes: 2
---

# Who Has the "Homework" to prove it's correct?

| Where                                  | Requires or keeps                             | `# Safety` homework                                                            | `// SAFETY:` homework                               |
| -------------------------------------- | --------------------------------------------- | ------------------------------------------------------------------------------ | --------------------------------------------------- |
| `unsafe trait Buffer`                  | Requires `len() == as_slice().len()`          | The trait's author: declare everything `last` (and any `T: Buffer` code) needs | Every implementor, on their `unsafe impl`           |
| `unsafe fn get_unchecked` in the trait | Requires `i < self.len()`                     | The trait's author: declare everything implementations need                    | Every caller, on their `unsafe {}`                  |
| `unsafe impl Buffer for Packet`        | Keeps `Buffer`'s requirement                  | None                                                                           | `Packet`'s author                                   |
| `unsafe {}` in `last`                  | Keeps the slice `get_unchecked`'s requirement | None                                                                           | The trait's author, using the implementor's promise |
| `unsafe {}` in `Packet::get_unchecked` | Keeps the slice `get_unchecked`'s requirement | None                                                                           | `Packet`'s author, using the caller's promise       |

```rust,no_run
/// # Safety
///
/// `len` must return `as_slice().len()`.
pub unsafe trait Buffer {
    fn as_slice(&self) -> &[u8];
    fn len(&self) -> usize;
    /// # Safety
    ///
    /// `i` must be less than `self.len()`.
    unsafe fn get_unchecked(&self, i: usize) -> u8;

    fn last(&self) -> Option<u8> {
        // ...
        let n = self.len();
        if n == 0 {
            return None;
        }
        // SAFETY: `n - 1 < n`, and implementors promise `n == as_slice().len()`.
        Some(unsafe { *self.as_slice().get_unchecked(n - 1) })
    }
}

pub struct Packet {
    data: Vec<u8>,
}

// SAFETY: `len` returns `self.data.len()`, the length of `as_slice()`.
unsafe impl Buffer for Packet {
    fn as_slice(&self) -> &[u8] {
        &self.data
    }

    fn len(&self) -> usize {
        self.data.len()
    }

    unsafe fn get_unchecked(&self, i: usize) -> u8 {
        // SAFETY: The caller promised `i < self.len()`, which is
        // `self.data.len()`.
        unsafe { *self.data.get_unchecked(i) }
    }
}
```

<details>

- **Skip if behind.** It's the answer to the skippable
  [`unsafe` in a Trait](04-trait-positions.md); if skipping, say: `unsafe` on a
  trait is homework for implementors, on a method for callers.
- **Walk through first:** "This is the same `Buffer` code with the blanks filled
  in: a `SAFETY:` comment in `last`, one on the `unsafe impl`, and one in
  `Packet::get_unchecked`. Read each against its row in the table."

- **Answer:** `unsafe` on a trait is homework for implementors, on a method for
  callers, and an `unsafe {}` block for whoever wrote that body, then the
  compiler enforces that shape.

- Answer to the question on [`unsafe` in a Trait](04-trait-positions.md).
- `unsafe` on a trait is homework for implementors. `unsafe` on a method is
  homework for callers. An `unsafe {}` block, in any body, is homework for
  whoever wrote that body.
- The compiler enforces the shape:
  - A plain `impl` of an `unsafe trait` is an error
    ([E0200](https://doc.rust-lang.org/error_codes/E0200.html)).
  - `unsafe impl` of a safe trait is an error too
    ([E0199](https://doc.rust-lang.org/error_codes/E0199.html)).
  - An impl can't make `get_unchecked` safe. It must stay `unsafe fn`
    ([E0053](https://doc.rust-lang.org/error_codes/E0053.html)).
- Since the
  [2024 edition](https://doc.rust-lang.org/edition-guide/rust-2024/unsafe-op-in-unsafe-fn.html),
  the body of an `unsafe fn` isn't an `unsafe` block. `Packet::get_unchecked`
  needs its own block and its own `SAFETY:` comment.
- A safe method in a safe trait gets no promises from anyone. Any `unsafe {}`
  inside it must hold for every safe caller.

</details>
