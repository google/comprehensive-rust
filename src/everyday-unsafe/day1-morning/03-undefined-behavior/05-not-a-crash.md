---
minutes: 2
---

# UB Isn't a Crash

- Wrong values, leaked data, or "works".
- Fine at `opt-level=0`, broken at `opt-level=3`.
- Passing tests prove nothing.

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

| It printed... | Because                                   |
| ------------- | ----------------------------------------- |
| `false`       | The freed memory wasn't reused. Still UB. |
| `true`        | The attacker's bytes reused the memory.   |
| Nothing       | It crashed: one of the luckier outcomes.  |

<details>

- **Walk through first:** "The same program as the last slide. The table below
  it lists what it can print."

- **Answer:** no, `false` isn't fine: a use after free is UB, and it may print
  `false`, print `true`, or crash, then passing tests prove nothing, since tests
  mostly run unoptimized.

- Answer to the question on [What Can This Print?](04-not-a-crash.md): no,
  `false` isn't fine. Reading `session` after `drop` is a use after free: UB.
  The program may print `false`, print `true`, or do something else entirely.
- `true` here is the exploit: the attacker's byte now decides who's an admin.
- `cargo test` builds without optimizations by default, so tests mostly see the
  unoptimized program. The optimizer's assumptions show up in release.

</details>
