---
minutes: 1
---

# The Unwritten Contract

- Production isn't full of heap overflows.
- Every team stored the decompressed size.
- The contract lived in people's heads.

```c
struct blob {
    lzo_uint decompressed_len;  // Written by whoever compressed the data.
    lzo_uint compressed_len;
    unsigned char data[];
};

unsigned char *dst = malloc(b->decompressed_len);
lzo_uint dst_len;
lzo1x_decompress(b->data, b->compressed_len, dst, &dst_len, NULL);
```

<details>

- **Skip if behind.** Part of the LZO chain, which returns in the afternoon's "A
  Precondition Nobody Can Check"; if skipping, say: a contract that lives only
  in people's heads can't be reviewed.
- **Walk through first:** "A `blob` struct stores `decompressed_len` and
  `compressed_len` before the data. The caller `malloc`s `decompressed_len`
  bytes and passes that buffer to the trusting `lzo1x_decompress`."
- **Answer is on the next slide**
  ([Writing the Contract Down](08-writing-it-down.md)): a new format without the
  size, or an untrusted `decompressed_len`: `dst` is too small, a heap overflow
  with no compiler warning.

- **Question:** students work out what breaks the unwritten "store the size next
  to the data" contract: a new format without the size, or a size from an
  untrusted file. The answer is on
  [Writing the Contract Down](08-writing-it-down.md).

- The header never says "store the size next to the data". Teams found that out,
  and passed it on by word of mouth.
- Ask: what goes wrong? A new teammate writes a new file format without the
  size. Or `decompressed_len` comes from an untrusted file.
- Either way, the result is a heap overflow, with no warning from the compiler.
  [Writing the Contract Down](08-writing-it-down.md) opens with that.
- A contract existed. It just wasn't written anywhere a reviewer could check.

</details>
