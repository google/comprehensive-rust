---
minutes: 2
---

# A Precondition Nobody Can Check

- The LZO function from
  [Writing the Contract Down](../../day1-morning/04-contracts-between-engineers/08-writing-it-down.md).
- Like C's `lzo1x_decompress`, it never learns how big `dst` is: the caller must
  already have allocated enough.
- Its `# Safety` is precise: who, what, until when. `load` still can't write a
  checkable `SAFETY:` comment: it can't know the decompressed size.
- That's a design problem, not a docs problem. Move the precondition into the
  types.

```rust,editable
/// # Safety
///
/// The caller must ensure that `dst` is valid for writes of at least as many
/// bytes as `src` decompresses to.
pub unsafe fn decompress_unchecked(src: &[u8], dst: *mut u8) -> usize {
    todo!()
}

pub fn load(src: &[u8]) -> Vec<u8> {
    let mut dst = vec![0; 4096];
    // SAFETY: ?
    let n = unsafe { decompress_unchecked(src, dst.as_mut_ptr()) };
    dst.truncate(n);
    dst
}

/// The same job, with the precondition moved into the types.
pub fn decompress(src: &[u8], dst: &mut [u8]) -> Result<usize, DecompressError> {
    todo!()
}

pub struct DecompressError;
```

<details>

- **Walk through first:** `decompress_unchecked` is the LZO function with its
  precise `# Safety`. `load` makes a 4096-byte `dst`, calls it under
  `SAFETY: ?`, then truncates to `n`. `decompress` at the bottom is the fix.
- **Point:** a precondition the caller can't check is a design problem; move it
  into the types.

- **Timing:** ask this about `load`'s `SAFETY: ?` before the last two bullets.
- Ask: "What evidence would your `SAFETY:` comment point at?" Give the class a
  minute to try.
- Expected answer: nothing in `load` can show it. The caller would need the
  decompressed size, and nothing in the arguments tells them.
- A `SAFETY:` comment in `load` could only cite something outside the function,
  like a stored size. Teams stored it next to the compressed data.
- Usual wrong answers: "4096 is enough for our data." That's a guess, not
  evidence. "The data comes from us." A file is input, not a contract.
- The `# Safety` section is precise: who, what, and until when (the call). It's
  still a bad contract.
- The fix is `decompress`, like the `fill` wrapper in
  [Move It into a Type](05-move-it-into-a-type.md): a slice and a `Result`. Day
  2's
  [Designing Sound Interfaces](../../day2-afternoon/02-designing-sound-interfaces.md)
  returns to designing interfaces like this.

</details>
