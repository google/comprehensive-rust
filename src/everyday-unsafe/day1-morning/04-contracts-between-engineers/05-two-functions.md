---
minutes: 1
---

# Two Functions, One Signature

- Your team is porting LZO, a compression library.
- Two decompress functions, same arguments.
- What's the difference?

```c
int lzo1x_decompress(const unsigned char *src, lzo_uint src_len,
                     unsigned char *dst, lzo_uint *dst_len, void *wrkmem);

int lzo1x_decompress_safe(const unsigned char *src, lzo_uint src_len,
                          unsigned char *dst, lzo_uint *dst_len, void *wrkmem);
```

<details>

- **Skip if behind.** The LZO chain (this slide through
  [Writing the Contract Down](08-writing-it-down.md)) returns in the afternoon's
  [A Precondition Nobody Can Check](../../day1-afternoon/04-writing-a-safety-section/06-nobody-can-check.md);
  if skipping, say: a contract nobody wrote down can't be reviewed, and
  `unsafe fn` plus `# Safety` writes it down. The bridge question is at the
  bottom of Writing the Contract Down.
- **Answer is on the next slide**
  ([`lzo1x_decompress` Trusts the Caller](06-trusting-one.md)):
  `lzo1x_decompress` never reads `*dst_len` and trusts `dst` is big enough;
  `_safe` reads it as the capacity.

- **Question:** students guess how two LZO decompress functions with the same
  signature can differ. The answer is on
  [`lzo1x_decompress` Trusts the Caller](06-trusting-one.md).

- Let the class guess before showing
  [`lzo1x_decompress` Trusts the Caller](06-trusting-one.md).
- Hint if needed: `dst_len` is a pointer. Is it an input, an output, or both?
- The name `_safe` is a clue that the other one isn't.

</details>
