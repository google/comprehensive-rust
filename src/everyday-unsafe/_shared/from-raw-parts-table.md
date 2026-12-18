| # | `std::slice::from_raw_parts(data, len)` requires                             |
| - | ---------------------------------------------------------------------------- |
| 1 | `data` is non-null and aligned, even if `len == 0`                           |
| 2 | `data` is valid for reads of `len * size_of::<T>()` bytes, in one allocation |
| 3 | `data` points to `len` initialized values of type `T`                        |
| 4 | The memory isn't mutated for `'a` (except inside an `UnsafeCell`)            |
| 5 | `len * size_of::<T>()` is at most `isize::MAX`, with no address wraparound   |
