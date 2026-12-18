---
minutes: 2
---

# Compile Error > Panic > UB

- Fail as early as you can.
- A compile error beats a panic.
- A panic beats UB.

| Fails as      | You find out...          | `Image::new`                                     |
| ------------- | ------------------------ | ------------------------------------------------ |
| Compile error | When building            | `const _: () = assert!(usize::BITS >= 64);`      |
| Panic         | At the bad input         | `checked_mul`, then `.expect("image too big")`   |
| UB            | Maybe never, maybe later | `w * h * 4` wraps, then `red` reads past the end |

```rust
# pub struct Image {
#     w: u16,
#     h: u16,
#     // Safety invariant: `rgba.len() == w * h * 4`.
#     rgba: Vec<u8>,
# }
impl Image {
    // `red(x, y)` reads `rgba[(y * w + x) * 4]` with `get_unchecked`.
    pub fn new(w: u16, h: u16) -> Image {
        let len = w as usize * h as usize * 4; // Wraps on 32-bit targets.
        Image { w, h, rgba: vec![0; len] }
    }
}
```

<details>

- **Walk through first:** The table ranks three ways `Image::new` from
  Contextually Sound can fail, best to worst; the code below is that
  `Image::new`.

- **Point:** fail as early as you can: a compile error beats a panic, and a
  panic beats UB.

- The ladder the whole day has been climbing.
- The logger's
  [Fix 1: Stay Safe](../../day1-morning/06-fixing-an-unsound-logger/02-fix-1-stay-safe.md)
  (`Handler<'a>` holds a `&'a mut Logger`) turned UB into a compile error.
  `first_or_assert`'s `assert!(!x.is_empty())` before `get_unchecked(0)`, in
  [Soundly reading a slice](../../day1-morning/07-operation-vs-interface/05-soundly-reading-a-slice.md),
  turned UB into a panic. The ESP32 `cfg`
  (`#[cfg(all(target_arch = "xtensa", feature = "esp32"))]`) in
  [The Sibling Chip](02-sibling-chip.md) made the wrong build fail to compile.
- For `Image`, either the compile error or the panic is fine. Which one to pick
  depends on whether 32-bit targets matter to you.
- Close the section: the question for every `unsafe` review is "can any safe
  caller, on any target we support, cause UB?"
- **Bridge to next:** Who exactly do you have to be sound for?

</details>
