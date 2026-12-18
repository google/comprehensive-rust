# Solution

- 1 (`underscores`) and 3 (`reverse`) are fine.
- 2 (`upcase_latin1`) breaks for `"€"`, and 4 (`mask_prefix`) for
  `mask_prefix("é", 1)`.
- Both break when the borrow ends: the bytes aren't UTF-8 then.

```rust,editable
#![allow(dead_code)]

// 2. Work on `char`s, not bytes. Safe, but it may change the length.
fn upcase(s: &str) -> String {
    s.to_uppercase()
}

// 4. Stop at a character boundary.
fn mask_prefix(s: &mut str, n: usize) {
    let mut n = n.min(s.len());
    while !s.is_char_boundary(n) {
        n -= 1;
    }
    // SAFETY: `as_bytes_mut` requires valid UTF-8 when the borrow ends.
    // `..n` is whole characters, which all become ASCII `*`. `n` is a
    // character boundary, so `n..` is still whole characters.
    let bytes = unsafe { s.as_bytes_mut() };
    bytes[..n].fill(b'*');
}

fn main() {
    let mut s = String::from("é1");
    mask_prefix(&mut s, 1);
    assert_eq!(s, "é1");
    mask_prefix(&mut s, 2);
    assert_eq!(s, "**1");
    println!("{}", upcase("ÿ"));
}
```

<details>

- **Skip if behind.** It goes with its exercise.
- **Walk through first:** Only the two broken functions are shown: `upcase` now
  returns a new `String` from `to_uppercase`, and `mask_prefix` backs `n` up to
  a character boundary before filling with `*`. `main` tries it on `"é1"`.

- **Answer:** 2 breaks for 3- and 4-byte characters like `€`, and 4 when `n`
  cuts a character. 1 and 3 are fine: the bytes only have to be valid when the
  borrow ends.

- `to_uppercase` returns a new `String`, because uppercasing can change the
  length (`ß` becomes `SS`). In-place byte tricks only work for ASCII, which
  `str::make_ascii_uppercase` already does safely.
- the `SAFETY:` comment on `mask_prefix` answers the clock: it says why the
  bytes are valid when the borrow ends.
- 1, `underscores`, is fine: ASCII bytes become ASCII bytes.
- 2, `upcase_latin1` (subtract `0x20` from bytes `0xE0..=0xFE`), breaks for any
  3- or 4-byte character. `€` is `E2 82 AC`; `E2` becomes `C2`, which leaves
  `AC` on its own. ASCII and `é` (`C3 A9`) pass, so tests in English or French
  pass too.
- 3, `reverse`, is fine. The bytes are invalid halfway through, and valid again
  when the borrow ends. The usual wrong answer: "invalid at any point is UB".
  This bullet has a clock.
- If asked how `reverse`'s fix-up works: `b[j] & 0xC0 == 0x80` keeps the top two
  bits and asks "is this `10xxxxxx`?", a continuation byte. Every byte of a
  multi-byte character has its top bit set; only continuation bytes start `10`.
  After `b.reverse()`, each character's continuation bytes come first and its
  lead byte last. So `while b[j] & 0xC0 == 0x80 { j += 1; }` stops at the lead
  byte `j`, and `b[i..=j].reverse()` puts that character back in order. An ASCII
  byte stops at once (`j == i`). Example: `"a€"` is `61 E2 82 AC`; `b.reverse()`
  gives `AC 82 E2 61`; the loop turns `AC 82 E2` back into `E2 82 AC`, giving
  `"€a"`. The exercise's `main` shows `"😀 € é a"`.
- 4, `mask_prefix`, breaks when `n` cuts a character: `mask_prefix("é", 1)`.
- Usual wrong answer: "Only some inputs break it, so it's fine." Each of these
  is a safe `fn`, so every input counts.
  [Sound for Every Safe Caller](../../../06-sound-for-every-safe-caller.md)
  comes back to this.
- Not a fix: `str::from_utf8(bytes).unwrap()` after the loop. The panic ends the
  borrow while the bytes are still invalid, and whoever catches it sees a broken
  `str`.
- **Bridge to next:** Now that you can read a contract, how do you prove you met
  it?

</details>
