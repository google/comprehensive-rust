---
minutes: 1
---

# A Dangerous `connect`

- Calling `connect` twice is a serious bug.
- So it's an `unsafe fn`.
- Is that a good use of `unsafe`?

```rust,editable
pub struct Connection;

/// Opens a connection to the database.
///
/// # Safety
///
/// Call this at most once per program.
pub unsafe fn connect() -> Connection {
    Connection
}
```

<details>

- **Skip if behind.** The next slide states the rule without the quiz; if
  skipping, still say: `unsafe` is only for memory safety, not for application
  rules.
- **Walk through first:** "`connect` is an `unsafe fn` that just returns a
  `Connection`. Its `# Safety` section says: call this at most once per
  program."
- **Answer is on the next slide**
  ([`unsafe` Is Only for Memory Safety](05-memory-safety-only.md)): no: a second
  call breaks an application rule, not a language rule; use `Result`, `panic!`,
  or a type.

- **Question:** students decide whether "call at most once" justifies an
  `unsafe fn` (no: a second call is a bug, but not UB). The answer is on
  [`unsafe` Is Only for Memory Safety](05-memory-safety-only.md).

- Ask: is this a good use of `unsafe`? Usual answer: "yes, it's dangerous".
- Expected answer: no. A second connection is a bug, but not UB.
- Hint if needed: what rule of the language does a second call break?
- [`unsafe` Is Only for Memory Safety](05-memory-safety-only.md) has the answer.

</details>
