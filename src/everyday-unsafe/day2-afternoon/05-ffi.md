---
minutes: 2
---

# FFI

- The wrapper keeps its state in a `Pin<Box<State>>`.
- C stores a `void*` to it.
- C calls `on_record(user, rec)` for every record.
- `on_record` turns `user` back into `&mut State`.

<!-- mdbook-xgettext: skip -->

```bob
  Rust                                 C
.------------------------.          .-----------------------.
| Parser                 |          | "lp_parser"           |
|   raw   o--------------+--------->|   cb   "= on_record"  |
|   state o--.           |       .--+---o user              |
'------------+-----------'       |  '-----------------------'
             |                   |
             v                   |
.------------------.             |
| "State (pinned)" |<------------'
'------------------'
```

```rust
# use std::ffi::c_void;
# use std::marker::PhantomPinned;
# use std::pin::Pin;
# #[repr(C)]
# pub struct lp_parser {
#     _private: [u8; 0],
# }
# #[repr(C)]
# pub struct lp_record {
#     _private: [u8; 0],
# }
pub type lp_callback =
    unsafe extern "C" fn(user: *mut c_void, rec: *const lp_record);
unsafe extern "C" {
#     fn lp_new() -> *mut lp_parser;
    fn lp_set_callback(
        p: *mut lp_parser,
        cb: Option<lp_callback>,
        user: *mut c_void,
    );
#     fn lp_free(p: *mut lp_parser);
}

pub struct State {
    pub records: u64,
    _pin: PhantomPinned,
}

pub struct Parser {
    raw: *mut lp_parser,
    state: Pin<Box<State>>, // C's `user` pointer points here.
}

/// # Safety
///
/// `user` points to a live `State` that nothing else is using.
unsafe extern "C" fn on_record(user: *mut c_void, _rec: *const lp_record) {
    // SAFETY: By this function's precondition.
    let state = unsafe { &mut *user.cast::<State>() };
    state.records += 1;
}

impl Drop for Parser {
    fn drop(&mut self) {
        // SAFETY:
        // - `raw` is live: `new` made it, and only this `drop` frees it.
        // - So C won't call `on_record` after this, and `state` can go.
        unsafe { lp_free(self.raw) };
    } // `state`'s box is freed after this.
}

impl Parser {
    pub fn new() -> Parser {
        // SAFETY: `lp_new` has no preconditions.
        let raw = unsafe { lp_new() };
        assert!(!raw.is_null(), "lp_new failed");
        let mut state = Box::pin(State { records: 0, _pin: PhantomPinned });
        // SAFETY: The `State` doesn't move: we only take its address.
        let user: *mut State = unsafe { state.as_mut().get_unchecked_mut() };
        // SAFETY:
        // - `raw` is live: it isn't null, and only `Parser`'s `drop` frees it.
        // - `user` stays valid until `lp_free`: the `State` is pinned, and
        //   `drop` calls `lp_free` before its box is freed.
        // - So C may pass `user` to `on_record` until `lp_free`.
        unsafe { lp_set_callback(raw, Some(on_record), user.cast()) };
        Parser { raw, state }
    }
}
```

<details>

- **Goal:** students can review an FFI boundary for panics, reentrancy, and
  threads, and export Rust functions to C. **Arc:** the callback's `void*` to a
  pinned `State` → a panic → re-entry and a second `&mut` → another thread and
  `set_var` → exporting to C → questions for every boundary → exercise.

- Teach Pinning before this section. Where the `unsafe` Goes can be skipped: the
  code here shows everything this section needs.
- This is where the pieces meet: the bindings from [ABI](01-abi.md) and the
  pinned heap value from [Pinning on the Heap](04-pinning/05-heap.md).
- `Parser::new` calls `lp_new`, boxes and pins a `State`, and passes
  `lp_set_callback(raw, Some(on_record), user)`. C keeps `user` until `lp_free`.
- Until when? `State` must stay put until C can no longer call back, so
  `Parser`'s `Drop` calls `lp_free` before the box is freed. Fields are dropped
  after `drop` returns, so that order comes for free.
- Ask: "What can go wrong inside `on_record`?" Collect answers. The usual ones
  are [a panic](05-ffi/01-panics.md), [a second `&mut`](05-ffi/02-re-entry.md),
  and [another thread](05-ffi/03-other-thread.md).

</details>
