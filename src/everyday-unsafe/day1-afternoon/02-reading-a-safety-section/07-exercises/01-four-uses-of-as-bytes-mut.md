---
minutes: 14
---

# Exercise: Four Uses of `as_bytes_mut`

- Each function calls `str::as_bytes_mut`.
- Which ones break its contract?
- For each one that does: give an input, and say when it breaks.

```rust,editable
#![allow(dead_code)]

// 1. Replace spaces with underscores.
fn underscores(s: &mut str) {
    let bytes = unsafe { s.as_bytes_mut() };
    for b in bytes {
        if *b == b' ' {
            *b = b'_';
        }
    }
}

// 2. Ported from C: uppercase the Latin-1 letters `à` to `þ`.
fn upcase_latin1(s: &mut str) {
    let bytes = unsafe { s.as_bytes_mut() };
    for b in bytes {
        if (0xE0..=0xFE).contains(b) && *b != 0xF7 {
            *b -= 0x20;
        }
    }
}

// 3. Reverse the characters: reverse all bytes, then fix up each character.
fn reverse(s: &mut str) {
    let b = unsafe { s.as_bytes_mut() };
    b.reverse();
    let mut i = 0;
    while i < b.len() {
        let mut j = i;
        while b[j] & 0xC0 == 0x80 {
            j += 1; // Skip continuation bytes, which now come first.
        }
        b[i..=j].reverse();
        i = j + 1;
    }
}

// 4. Hide the first `n` bytes of a password.
fn mask_prefix(s: &mut str, n: usize) {
    let bytes = unsafe { s.as_bytes_mut() };
    for b in bytes.iter_mut().take(n) {
        *b = b'*';
    }
}

fn main() {
    let input = "a é"; // Try your own inputs.
    check("underscores", input, underscores);
    check("upcase_latin1", input, upcase_latin1);
    check("reverse", input, reverse);
    check("mask_prefix", input, |s| mask_prefix(s, 2)); // Try other `n`.
}

// Runs `f` on a copy of `input`, then checks the bytes it left behind.
fn check(name: &str, input: &str, f: impl FnOnce(&mut str)) {
    let mut s = String::from(input);
    f(&mut s);
    let bytes = s.into_bytes();
    match std::str::from_utf8(&bytes) {
        Ok(s) => println!("{name}: {s:?}"),
        Err(_) => println!("{name}: not UTF-8: {bytes:02X?}"),
    }
}
```

<details>

- **Skip if behind.** [A Bullet with a Clock](../05-a-bullet-with-a-clock.md)
  already taught the idea and the Line Reader practices it; instead say "every
  bullet has a when", and ask the bridge on its solution page.
- **Walk through first:** Four functions, each takes `as_bytes_mut` and edits
  bytes: 1 turns spaces into underscores, 2 subtracts `0x20` from bytes
  `0xE0..=0xFE`, 3 reverses all bytes and then each character's bytes, 4
  overwrites the first `n` bytes with `*`.

- **Goal:** applying "valid UTF-8 when the borrow ends" to real code, and
  finding the input that breaks it.

- Hints:
  - Hint: try characters of each UTF-8 length: `a`, `é`, `€`, and `😀`. Which
    bytes does each function change?
  - Hint: tests in English or French only use 1- and 2-byte characters.
  - If they say "invalid at any point is UB": reread the
    [`# Safety` section](https://doc.rust-lang.org/std/primitive.str.html#method.as_bytes_mut).
    _When_ must the bytes be valid UTF-8?
  - If they say "Only some inputs break it, so it's fine": who picks the input
    to a safe `fn`?
  - If they suggest `str::from_utf8(bytes).unwrap()` after the loop: what state
    are the bytes in when the panic ends the borrow?

- `main` runs each function on `"a é"` and prints the result, or the raw bytes
  if they aren't UTF-8. All four pass on it, like tests written in French: the
  hint's `€` and `😀`, and other `n` for `mask_prefix`, are where it breaks.
  Finding those inputs is the exercise. `check` takes the bytes back with
  `into_bytes`, so it never reads a broken `str`.
- Miri won't flag a function that leaves invalid UTF-8: a non-UTF-8 `str` is
  library UB, not language UB (the
  [`str` invariant](https://doc.rust-lang.org/std/primitive.str.html#invariant)).
  Running `main` is the check.
- UTF-8 bytes, for the debrief:

  | Byte       | Meaning                                                    |
  | ---------- | ---------------------------------------------------------- |
  | `0xxxxxxx` | ASCII: a whole 1-byte character                            |
  | `11xxxxxx` | Lead byte: its leading `1`s give the length (`110` is two) |
  | `10xxxxxx` | Continuation byte: the rest of that character              |

- Every byte of a multi-byte character has its top bit set, the lead byte
  included. Only ASCII has it clear. `é` is `C3 A9`, `€` is `E2 82 AC`, and `😀`
  is `F0 9F 98 80`.

</details>
