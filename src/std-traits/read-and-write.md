---
minutes: 5
---

<!--
Copyright 2023 Google LLC
SPDX-License-Identifier: CC-BY-4.0
-->

# `Read` and `Write`

Using [`Read`][1] and [`BufRead`][2], you can abstract over `u8` sources:

```rust,editable
# // Copyright 2023 Google LLC
# // SPDX-License-Identifier: Apache-2.0
#
use std::io::{BufRead, BufReader, Read, Result};

fn count_lines<R: Read>(reader: R) -> usize {
    let buf_reader = BufReader::new(reader);
    buf_reader.lines().count()
}

fn main() -> Result<()> {
    let slice: &[u8] = b"foo\nbar\nbaz\n";
    println!("lines in slice: {}", count_lines(slice));

    let file = std::fs::File::open(std::env::current_exe()?)?;
    println!("lines in file: {}", count_lines(file));
    Ok(())
}
```

Similarly, [`Write`][3] lets you abstract over `u8` sinks:

```rust,editable
# // Copyright 2023 Google LLC
# // SPDX-License-Identifier: Apache-2.0
#
use std::io::{Result, Write};

fn log<W: Write>(writer: &mut W, msg: &str) -> Result<()> {
    writer.write_all(msg.as_bytes())?;
    writer.write_all("\n".as_bytes())
}

fn main() -> Result<()> {
    let mut buffer = Vec::new();
    log(&mut buffer, "Hello")?;
    log(&mut buffer, "World")?;
    println!("Logged: {buffer:?}");
    Ok(())
}
```

<details>

- `std::io::Result<T>` is a type alias for `Result<T, std::io::Error>`. The `?`
  operator unwraps an `Ok` value and returns an `Err` to the caller. We will
  cover it on Day 4.

- `count_lines` accepts any type that implements `Read`, here bytes in memory
  and an open file. This is handy in tests: pass a `&[u8]` instead of a file,
  like the tests in the exercise at the end of this section. `Vec<u8>` does the
  same job for `Write`.

- Ask: Why do we need the `BufReader`? `lines()` is a method of `BufRead`.
  `BufReader` wraps any `Read`, adds a buffer, and implements `BufRead`.

  - Demo: Delete the `let buf_reader` line and call `reader.lines()` to show the
    compiler error. `&[u8]` implements `BufRead` itself, but the bound only
    promises `Read`. With `R: BufRead` the function would no longer accept a
    `File`.

- Ask: The second call reads the compiled program itself, which is not valid
  UTF-8. Why is there no error? `lines()` produces a `Result<String>` for each
  line, and `count()` counts the `Err` values too.

- `write` may write only some of the bytes and returns how many it wrote.
  `write_all` keeps going until everything is written or an error occurs.

- Demo: Replace the body of `log` with `writeln!(writer, "{msg}")`. It works
  with any `Write` type and returns a `Result`, unlike `println!`, which panics
  if it cannot write.

</details>

[1]: https://doc.rust-lang.org/std/io/trait.Read.html
[2]: https://doc.rust-lang.org/std/io/trait.BufRead.html
[3]: https://doc.rust-lang.org/std/io/trait.Write.html
