---
minutes: 10
---

<!--
Copyright 2023 Google LLC
SPDX-License-Identifier: CC-BY-4.0
-->

# What is Rust?

Rust is a new programming language that had its [1.0 release in 2015][1]:

- Rust is a statically compiled language in a similar role as C++
  - `rustc` uses LLVM as its backend.
- Rust supports many
  [platforms and architectures](https://doc.rust-lang.org/nightly/rustc/platform-support.html):
  - x86, ARM, WebAssembly, ...
  - Linux, Mac, Windows, ...
- Rust is used for a wide range of devices:
  - firmware and boot loaders,
  - smart displays,
  - mobile phones,
  - desktops,
  - servers.

<details>

Rust fits in the same area as C++:

- High flexibility.
- High level of control.
- Can be scaled down to very constrained devices such as microcontrollers.
- Has no runtime or garbage collection.
- Focuses on reliability and safety without sacrificing performance.

Most of Rust's ideas are not new. Rust combines ideas proven over decades in
other languages, as listed in the Rust Reference's [influences page][2]:

- C++: RAII, smart pointers, move semantics, and monomorphization of generics.
- SML and OCaml: enums carrying data (algebraic data types), pattern matching,
  and type inference.
- Haskell: type classes, which became Rust's traits.
- ML Kit and Cyclone: region-based memory management, the idea behind lifetimes.
- Erlang, Newsqueak, and Limbo: message passing and channels for concurrency.

What is new is the combination: the borrow checker enforces these rules at
compile time, so a systems language gets memory safety without a garbage
collector. Students who know some of these languages will recognize the features
when they appear later in the course.

</details>

[1]: https://blog.rust-lang.org/2015/05/15/Rust-1.0.html
[2]: https://doc.rust-lang.org/reference/influences.html
