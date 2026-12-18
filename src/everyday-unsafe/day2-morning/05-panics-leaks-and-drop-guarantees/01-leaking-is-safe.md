---
minutes: 2
---

# Leaking Is Safe

- [`mem::forget`](https://doc.rust-lang.org/std/mem/fn.forget.html) is a safe
  function.
- `Rc` cycles leak, in safe code.
- A leak wastes memory. It isn't UB.

```rust,editable
use std::mem;

struct Loud(&'static str);

impl Drop for Loud {
    fn drop(&mut self) {
        println!("dropping {}", self.0);
    }
}

fn main() {
    let _a = Loud("a"); // Prints at the end of `main`.
    mem::forget(Loud("forgotten")); // Safe. Never prints.
    let _b: &'static mut Loud = Box::leak(Box::new(Loud("leaked"))); // Also safe.
}
// Output: "dropping a". Two values leaked, and no `unsafe` anywhere.
```

<details>

- **Point:** leaking is safe (`mem::forget`, `Rc` cycles), so `unsafe` code
  can't assume a destructor runs.

- `Loud` again, from [Write It Twice](../04-initialization/04-write-twice.md).
- C++ developers often treat a leak as a memory-safety bug. In Rust, it's a
  resource bug: wasteful, but not UB.
- Two `Rc`s that point at each other never reach a count of zero, so neither is
  dropped. No `unsafe` needed.
- The consequence: `unsafe` code can't assume a destructor will run.
  [Don't Count on a Destructor](06-no-destructor.md) shows what breaks if it
  does.

</details>
