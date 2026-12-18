---
minutes: 30
---

<!--
Copyright 2023 Google LLC
SPDX-License-Identifier: CC-BY-4.0
-->

# Exercise: Iterator Method Chaining

In this exercise, you will need to find and use some of the provided methods in
the [`Iterator`][1] trait to implement a complex calculation.

Copy the following code into a local Cargo project (see
[Running the exercises](../cargo.md#running-the-exercises)) and make the tests
pass. Use an iterator expression and `collect` the result to construct the
return value.

```rust,editable
# // Copyright 2023 Google LLC
# // SPDX-License-Identifier: Apache-2.0
#
{{#include exercise.rs:offset_differences}}
    todo!()
}

{{#include exercise.rs:unit-tests}}
```

[1]: https://doc.rust-lang.org/std/iter/trait.Iterator.html
