---
minutes: 2
---

# Non-Null and Live

- Null is never valid.
- Non-null isn't enough: the memory must be live.
- Freed or out of scope means dangling.

```rust,editable
fn main() {
    let p: *const String;
    {
        let s = String::from("hi");
        p = &raw const s; // Safe: creating a raw pointer.
    } // `s` is dropped here, and `p` now dangles.
    assert!(!p.is_null()); // Passes, and proves nothing.
    // println!("{}", unsafe { (&*p).len() }); // UB: use after free.
}
```

<details>

- **Point:** a non-null pointer can still dangle, and no runtime check tells
  live from dangling.

- [What Can This Print?](../../day1-morning/03-undefined-behavior/04-not-a-crash.md)
  already showed use-after-free. This is the same rule, with a name.
- The UB: `&*p` makes a `&String` to `s`'s slot, which is dead after the block.
  Miri: "constructing invalid value of type &std::string::String: encountered a
  dangling reference (use-after-free)". Plain Run may just print `2`.
- Why `(&*p)` and not `(*p).len()`: the method call would make that reference
  implicitly, and rustc's deny-by-default
  [`dangerous_implicit_autorefs`](https://doc.rust-lang.org/rustc/lints/listing/deny-by-default.html#dangerous-implicit-autorefs)
  lint rejects it before Miri runs.
- "Live" has an end: when the value goes out of scope, is dropped, or its
  allocation is freed. Thread: _until when?_
- C++ parallel: returning the address of a local.
- No runtime check can tell live from dangling. That's why "valid" goes in a
  `# Safety` section instead of an `assert!`.

</details>
