---
minutes: 1
---

# Panics, Leaks, and Drop Guarantees

- Every value is dropped exactly once.
- Safe Rust does that for you.
- `unsafe` code tracks it by hand.

<!-- mdbook-xgettext: skip -->

```bob
+--------+  write   +------+  drop   +---------+
| uninit +--------->| init +-------->| dropped |
+--------+          +------+         +----+----+
     ^                                    |
     |                                    |
     +------------------------------------+
              "storage reused"
```

<details>

- **Goal:** students keep `unsafe` code sound when the code it calls panics:
  leaks are safe and double drops aren't, so soundness can't depend on a
  destructor. **Arc:** every value dropped once → leaking is safe → callers can
  panic → the predicate that panics: who's at fault? → fix: leak → fix: a guard
  → don't count on a destructor → exercise.

- The other end of the lifecycle from [Initialization](04-initialization.md).
  There, `MaybeUninit` made you start the lifecycle by hand. Here, panics and
  leaks end it early or not at all.
- [`ptr::read`](https://doc.rust-lang.org/std/ptr/fn.read.html#ownership-of-the-returned-value)
  copies the bits out, and now two places think they own the value. Ownership in
  safe Rust prevents exactly that.
- Ask: "Which arrow can safe code skip?" Drop:
  [leaking is safe](05-panics-leaks-and-drop-guarantees/01-leaking-is-safe.md).
  Running drop twice never is.

</details>
