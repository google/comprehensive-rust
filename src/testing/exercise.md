---
minutes: 30
---

<!--
Copyright 2023 Google LLC
SPDX-License-Identifier: CC-BY-4.0
-->

# Exercise: Luhn Algorithm

The [Luhn algorithm](https://en.wikipedia.org/wiki/Luhn_algorithm) is used to
validate credit card numbers. The algorithm takes a string as input and does the
following to validate the credit card number:

- Ignore all spaces. Reject numbers with fewer than two digits. Reject letters
  and other non-digit characters.

- Moving from **right to left**, double every second digit: for the number
  `1234`, we double `3` and `1`. For the number `98765`, we double `6` and `8`.

- After doubling a digit, sum the digits if the result is greater than 9. So
  doubling `7` becomes `14` which becomes `1 + 4 = 5`.

- Sum all the undoubled and doubled digits.

- The credit card number is valid if the sum ends with `0`.

The provided code provides a buggy implementation of the Luhn algorithm, along
with two basic unit tests that confirm that most of the algorithm is implemented
correctly.

Copy the code below into a local Cargo project (see
[Running the exercises](../cargo.md#running-the-exercises)) and write additional
tests to uncover bugs in the provided implementation, fixing any bugs you find.

```rust,editable
# // Copyright 2023 Google LLC
# // SPDX-License-Identifier: Apache-2.0
#
{{#include exercise.rs:luhn}}

{{#include exercise.rs:unit-tests}}
}
```
