---
minutes: 1
---

# A Lamp That Works

- A safe `fn` that takes a raw pointer.
- Every test passes, like a lamp that lights up.
- Is `read_and_double` OK?

```rust,editable
pub fn read_and_double(x: *mut u32) -> u32 {
    unsafe { *x * 2 }
}
```

<details>

- **Answer is on the next slide** ([Until Someone Touches It](03-touch.md)): no:
  safe `main` can pass null and cause UB, so `read_and_double` is unsound.

- **Question:** students decide whether `read_and_double` is OK even though
  every test passes (no: a safe caller can pass null). The answer is on
  [Until Someone Touches It](03-touch.md).

- An outlet with hot and neutral swapped (reversed polarity) still lights a
  lamp, and the lamp's switch still works. But the bulb socket's screw shell,
  meant to be on neutral, is now live, even with the lamp switched off. Nobody
  notices until someone changes a bulb and touches the shell
  ([why lamp plugs are polarized](https://www.boulderufixitclinic.org/lamp-repair)).
- Be precise if asked: it's the bulb socket's screw shell, not the lamp's metal
  body. A lamp's body is never wired to neutral.
- Ask: is `read_and_double` OK? Usual answer: "yes, if the tests pass". Expected
  answer: no, and [Until Someone Touches It](03-touch.md) shows why.
- Ask: what does the signature promise a caller? (It's safe, so: any `*mut u32`
  is fine to pass.)

</details>
