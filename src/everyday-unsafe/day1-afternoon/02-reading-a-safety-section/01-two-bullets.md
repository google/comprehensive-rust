---
minutes: 2
---

# `set_len`'s Two Bullets

- Read one bullet at a time.
- For each: who makes it true, and how?

```rust,ignore,editable
impl<T> Vec<T> {
    /// Forces the length of the vector to `new_len`.
    ///
    /// # Safety
    ///
    /// 1. `new_len` must be less than or equal to `capacity()`.
    /// 2. The elements at `old_len..new_len` must be initialized.
    pub unsafe fn set_len(&mut self, new_len: usize) {
        self.len = new_len;
    }
}
```

<details>

- **Walk through first:** This is `Vec::set_len` with its two `# Safety` bullets
  numbered: 1 is about capacity, 2 is about the newly counted elements. The body
  is one field write.

- **Point:** `set_len`'s contract is two separate preconditions, room (capacity)
  and contents (initialized). Read each one and ask who makes it true.

- These are the two bullets from the
  [`std` docs](https://doc.rust-lang.org/std/vec/struct.Vec.html#method.set_len),
  word for word. They're numbered here (the docs use `-`) so later slides can
  say "bullet 2".
- The body is one field write, as in
  [`set_len` Is Just a Field Write](../../day1-morning/07-operation-vs-interface/02-set-len.md).
  All of the danger is in what other code does with `len` afterward.
- Bullet 1 is about the buffer: there must be room.
- Bullet 2 is about the contents: every newly counted element must already hold
  a real `T`. Ask: "Which bullet would a C programmer skip?" Usually the second.
- Expected answers to "who makes it true": bullet 1 by whatever grew the
  capacity, like `push` or `reserve`; bullet 2 by whatever wrote the elements,
  like `resize_with` or `extend`. `Vec`'s `Drop` relies on bullet 2: it drops
  every element in `0..len`.
- If asked "Why doesn't `set_len` check bullet 1?": it does, in debug builds.
  The real body (the "Source" link on
  [`Vec::set_len`](https://doc.rust-lang.org/std/vec/struct.Vec.html#method.set_len))
  starts with `assert_unsafe_precondition!`, checking `new_len <= capacity`. A
  debug build aborts with "unsafe precondition(s) violated: Vec::set_len
  requires that new_len <= capacity()"; a release build skips the check. Bullet
  1 is checkable; bullet 2 (initialized) isn't, since nothing records whether
  memory was written. An `unsafe fn` may assume its preconditions; checking the
  checkable ones in debug builds is defense in depth.

</details>
