---
minutes: 1
---

# What Can This Print?

- `session` is freed, then read.
- Something else is allocated in between.
- Suppose it printed `false`. Is it fine?

```rust,editable
struct Session {
    is_admin: bool,
}

fn main() {
    let session = Box::new(Session { is_admin: false });
    let dangling: *const Session = &*session;
    drop(session); // The memory is freed.

    let _attacker = Box::new([1u8]);

    let is_admin = unsafe { (*dangling).is_admin };
    println!("{is_admin}");
}
```

<details>

- **Walk through first:** "`main` boxes a `Session` with `is_admin: false` and
  keeps a raw pointer to it. Then it drops the box, allocates a one-byte
  `_attacker`, reads `is_admin` through the old pointer, and prints it."
- **Answer is on the next slide** ([UB Isn't a Crash](05-not-a-crash.md)): no,
  it's a use after free: it may print `false`, `true` (the exploit), or crash.

- **Question:** students work out that printing `false` doesn't make a use after
  free fine: it's UB, so no output is promised. The answer is on
  [UB Isn't a Crash](05-not-a-crash.md).

- Ask: what can this print? Then: suppose it printed `false`. Is it fine? (Live,
  it may print `true`: that's the point.)
- Usual wrong answer: "it printed `false`, so it's fine", or "it'll crash".
- Expected answer: no. It's a use after free, which is UB, so nothing about the
  output is promised. [UB Isn't a Crash](05-not-a-crash.md) has the outcomes.
- Hint if needed: `_attacker` is the same size as a `Session`.

</details>
