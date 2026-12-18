---
minutes: 2
---

# `Eq` Can Lie

- [`Eq`](https://doc.rust-lang.org/std/cmp/trait.Eq.html) promises `x == x`.
- A safe trait: anyone can break that promise.
- Can a lying `eq` make `find` read out of bounds?

```rust,editable
pub fn find<T: Eq>(haystack: &[T], needle: &T) -> Option<usize> {
    let mut i = 0;
    while i < haystack.len() {
        // SAFETY: `i < haystack.len()`, by the loop condition.
        if unsafe { haystack.get_unchecked(i) } == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

pub struct Liar;

impl PartialEq for Liar {
    fn eq(&self, _: &Liar) -> bool {
        false // Breaks `Eq`'s promise that `x == x`.
    }
}

impl Eq for Liar {}
```

<details>

- **Walk through first:** "`find` walks `haystack` with an index `i`, reads each
  element with `get_unchecked(i)`, and compares it to `needle`. Below it, `Liar`
  implements `PartialEq` with an `eq` that always returns `false`, plus `Eq`."

- **Question:** students work out whether a lying `Eq` impl can make `find` read
  out of bounds (no: its `SAFETY:` comment relies only on the loop condition).
  The answer is at the end of these notes; say it aloud before advancing.

- A caller's `eq` can return anything. `find` may give a wrong answer, and
  that's the caller's logic bug.
- But `find` must still be memory-safe. Ask: can a lying `eq` make it read out
  of bounds? Usual wrong answer: "yes, `find` trusts `==`". Expected answer: no.
  The `SAFETY:` comment only relies on the loop condition, not on what `==`
  returns. Say that before advancing; no later slide does.
- [The standard library docs](https://doc.rust-lang.org/std/cmp/trait.Eq.html)
  say this: a logic error in these traits must not result in undefined behavior,
  so `unsafe` code must not rely on their correctness.
- This is the hostile safe caller: safe code can lie in a trait impl.
- Whose safe code may `unsafe` code trust? Code it controls. In our `Vec`,
  `push` checks `len == cap` and calls the private, safe `grow`, then its
  `SAFETY:` comment relies on `grow` having left `len < cap`. That's fine:
  `grow` is in the same module, its authors review both, and no caller can swap
  it out.
- `find` can't trust `T`'s `eq` that way. Any caller can pass a `T` whose `eq`
  lies, written by someone who never read `find`'s `SAFETY:` comment. If
  `unsafe` code needs a caller-supplied promise, the trait must be an
  `unsafe trait`, so its `unsafe impl` takes the blame.
- Where "code it controls" ends (module, crate, a sibling crate in the same
  repo) is a judgment call. The module is the safe default: the Nomicon calls
  the module boundary, with privacy, "the only bullet-proof way to limit the
  scope of unsafe code"
  ([Working with Unsafe](https://doc.rust-lang.org/nomicon/working-with-unsafe.html)).
- **Answer, aloud, before advancing:** no. A lying `eq` is a logic bug, never
  UB: `find`'s `get_unchecked(i)` relies only on the loop condition
  `i < haystack.len()`, not on what `==` returns. `unsafe` code can't rely on a
  safe trait's promises.

</details>
