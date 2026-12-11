---
minutes: 2
---

<!--
Copyright 2025 Google LLC
SPDX-License-Identifier: CC-BY-4.0
-->

# `into`

Prefix for methods that convert `self` into another type. Consumes `self`,
returns an owned value.

```rust,compile_fail,editable
# // Copyright 2025 Google LLC
# // SPDX-License-Identifier: Apache-2.0
#
pub trait IntoIterator {
    fn into_iter(self) -> Self::IntoIter;
}

impl str {
    fn into_string(self: Box<str>) -> String;
}

impl<T> Mutex<T> {
    // Consumes the wrapper, returns the wrapped value.
    fn into_inner(self) -> LockResult<T>;
}
```

<details>

- Prefix for a function that consumes an owned value and transforms it into a
  value of another type.

- Not reinterpret cast! The data can be rearranged, reallocated, changed in any
  way, including losing information.

- `into_iter` consumes a collection (like a vec, or a btreeset, or a hashmap)
  and produces an iterator over owned values, unlike `iter` and `iter_mut` which
  produce iterators over reference values.

- `into_inner` consumes a wrapper and returns the value it held. The borrowing
  counterparts are usually `get_ref` and `get_mut` (`BufReader`, `Cursor`).

- When the wrapper implements `Deref`, `into_inner` is an associated function,
  called as `ScopeGuard::into_inner(guard)` or `Rc::into_inner(rc)`, so that it
  cannot shadow a method of the wrapped type. Compare `Box::into_raw`.

</details>
