| # | To read a `T` through a pointer, it must be | Meaning                                     |
| - | ------------------------------------------- | ------------------------------------------- |
| 1 | Non-null                                    | Not `0`                                     |
| 2 | Live                                        | Not freed, dropped, or out of scope         |
| 3 | Aligned                                     | Address is a multiple of `align_of::<T>()`  |
| 4 | Initialized                                 | Every byte read has been written            |
| 5 | In bounds                                   | Inside the allocation its provenance covers |
