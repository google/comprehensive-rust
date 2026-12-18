---
minutes: 1
---

# Where Each Line Goes

- Two rows are UB: `# Safety`.
- One is a bug: `# Errors`.

{{#include ../../_shared/lib-fill-safety-table.md}}

<details>

- **Answer:** the buffer size and the unwritten `*out` are UB and go in
  `# Safety`, while `-1` goes in `# Errors`, then the takeaway: only UB belongs
  in `# Safety`.

- Answer to the question on [UB or Just a Bug?](03-ub-or-bug.md).
- Ignoring `-1` on its own is a logic bug. It only becomes UB through row 3:
  reading `*out` when nothing wrote it.
- If the caller initialized `out` first, row 3 is just a wrong number, not UB.
  Being precise about the cause keeps `# Safety` short.
- Panics are never UB. A wrapper that can panic says so under `# Panics`.

</details>
