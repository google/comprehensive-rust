---
minutes: 7
---

# A Closure That Panics

- The caller's closure can panic.
- Unwinding leaves your state half-done.

```rust,no_run,editable
/// Replaces each element `x` with `f(x)`.
pub fn map_in_place<T>(v: &mut [T], mut f: impl FnMut(T) -> T) {
    for x in v.iter_mut() {
        let p: *mut T = x;
        // SAFETY: `p` comes from a `&mut T`, so it's valid for reads and writes.
        // `p.read()` copies: until `p.write`, two owners.
        unsafe { p.write(f(p.read())) }
    }
}

fn main() {
    let mut v = vec![String::from("a")];
    // `f` owns the `String` and drops it while unwinding. Then `v` drops the
    // same `String` again: a double free, from safe code.
    map_in_place(&mut v, |_| panic!("oops"));
}
```

<details>

- **Walk through first:** `map_in_place` loops over `v`, reads each element out
  through a raw pointer, passes it to `f`, and writes the result back. `main`
  passes a closure that panics.

- **Point:** the caller's closure can panic mid-function. Unwinding then drops a
  bitwise-copied `String` twice, so a true `SAFETY:` comment still leaves the
  function unsound.

- `p.read()` makes a bitwise copy. Until `p.write` runs, two places think they
  own the same `String`.
- If `f` returns, `p.write` overwrites the old copy without dropping it, and all
  is well. If `f` panics, `p.write` never runs.
- The `SAFETY:` comment is true, and the function is still unsound. The proof
  forgot that `f` might not return.
- Fixes need Day 2's
  [Panics, Leaks, and Drop Guarantees](../../day2-morning/05-panics-leaks-and-drop-guarantees.md):
  for example, abort on panic, require `T: Default` and use `mem::take`, or
  require `T: Copy` (a `Copy` type has no `Drop`, so two copies are harmless).

</details>
