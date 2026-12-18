---
minutes: 4
---

# A Long List

- [`slice::from_raw_parts`](https://doc.rust-lang.org/std/slice/fn.from_raw_parts.html#safety)
  has five requirements.
- Don't memorize them. Answer them one by one.

{{#include ../../_shared/from-raw-parts-table.md}}

<details>

- **Point:** `from_raw_parts` has five preconditions. Don't memorize them;
  answer them one by one (non-null applies even for `len == 0`).

- This is a summary of the `std` docs. Open
  [the real page](https://doc.rust-lang.org/std/slice/fn.from_raw_parts.html#safety)
  and compare: it groups them as four bullets, some with sub-bullets.
- Bullet 1 surprises C programmers: a null pointer is not OK even for an empty
  slice. Keep that in mind for
  [Writing `SAFETY:` Comments](../03-writing-safety-comments.md).
- If asked why the slice must be one allocation, even when two allocations
  happen to sit side by side: indexing compiles to LLVM's
  `getelementptr inbounds`, which lets the optimizer assume the result stays
  inside the same allocation. Day 2's
  [Provenance](../../day2-morning/07-the-raw-pointer-checklist/04-in-bounds/04-provenance.md)
  covers this.
- Bullet 4 has a clock again: "for `'a`", the lifetime the caller picks.
- [Answer Every Bullet](../03-writing-safety-comments/01-answer-every-bullet.md)
  writes a `SAFETY:` comment that answers each row.

</details>
