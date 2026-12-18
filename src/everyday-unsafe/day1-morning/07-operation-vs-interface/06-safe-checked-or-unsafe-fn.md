---
minutes: 2
---

# Safe, Checked, or `unsafe fn`

- [Soundly reading a slice](05-soundly-reading-a-slice.md): only
  `first_unchecked_safe` is unsound.
- When there's no good way to handle out-of-bounds, just use `slice[index]`.
- Better than all four: return an `Option` or `Result`.
  [`x.get(0)`](https://doc.rust-lang.org/std/primitive.slice.html#method.get)
  returns `None` for an empty slice, so the caller must handle it. Whether to
  panic or UB if non-empty is up to the caller.
- `unsafe fn` only when callers must prove something.
- Don't cry wolf: use `unsafe` only when needed and only for memory safety.

| How was `x[0]` read?            | How                                            | Sound? |
| ------------------------------- | ---------------------------------------------- | ------ |
| `pub fn first_index`            | `x[0]`                                         | Yes    |
| `pub fn first_or_assert`        | `assert!(!x.is_empty())`, then `get_unchecked` | Yes    |
| `pub fn first_unchecked_safe`   | `get_unchecked`; doc comment says "non-empty"  | **No** |
| `pub unsafe fn first_unchecked` | `get_unchecked`; `# Safety` says "non-empty"   | Yes    |

| # | Where the `unsafe` goes        | Examples                                                                                                                             | Caller writes `unsafe`? |
| - | ------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------ | ----------------------- |
| 1 | Safe code only                 | `first_index`, the logger's `Handler<'a>` holding a `&'a mut Logger` ([Fix 1](../06-fixing-an-unsound-logger/02-fix-1-stay-safe.md)) | No                      |
| 2 | `unsafe` inside, fully checked | `Vec::push`, `first_or_assert`                                                                                                       | No                      |
| 3 | `unsafe fn` with `# Safety`    | `Vec::set_len`, `first_unchecked`                                                                                                    | Yes                     |

<details>

- **Answer:** only `first_unchecked_safe` is unsound, because a doc comment on a
  safe `fn` binds nobody, then prefer safe interfaces, and use `unsafe fn` only
  when callers must prove something.

- Answer to the question on
  [Soundly reading a slice](05-soundly-reading-a-slice.md): `first_index`,
  `first_or_assert`, and `first_unchecked` are sound. `first_unchecked_safe` is
  unsound: a doc comment on a safe `fn` binds nobody. Only `first_unchecked` is
  `unsafe` to call.
- Rows 1 and 2 are both safe interfaces. Callers can't tell them apart, and
  shouldn't need to.
- An `unsafe fn` is right when the caller knows something the callee can't
  check, or can't afford to check.
- Crying wolf: an `unsafe fn` with no real requirement. Callers write `unsafe`
  and a `SAFETY:` comment for nothing, and reviewers learn to skim them.
- Ask: which row is the logger's
  [Fix 2](../06-fixing-an-unsound-logger/03-fix-2-make-handler-new-unsafe.md),
  `unsafe fn new(logger: *mut Logger)` with a two-bullet `# Safety`? (Row 3.)
  And [`read_and_double`](../05-unsafe-vs-unsound/02-lamp.md), a safe
  `pub fn read_and_double(x: *mut u32)` that dereferences `x`? (None: it's
  unsound.)

</details>
