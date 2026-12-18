| # | From the header               | If the caller gets it wrong         | Goes in    |
| - | ----------------------------- | ----------------------------------- | ---------- |
| 1 | `buf` is at least `len` bytes | C writes past the buffer: UB        | `# Safety` |
| 2 | Returns `-1` on error         | The error is ignored: a bug         | `# Errors` |
| 3 | Leaves `*out` unwritten       | Reading an uninitialized `*out`: UB | `# Safety` |
