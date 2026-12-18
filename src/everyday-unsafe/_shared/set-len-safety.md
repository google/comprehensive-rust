| # | `Vec::set_len(new_len)` requires                       |
| - | ------------------------------------------------------ |
| 1 | `new_len` must be less than or equal to `capacity()`   |
| 2 | The elements at `old_len..new_len` must be initialized |
