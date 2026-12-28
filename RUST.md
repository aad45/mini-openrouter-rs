! is for macros
Self is like the type
return is done through ->
Syntax in ints allows for _
u is unsigned, i is signed, f is float
In C++, Endpoint b = a copies the endpoint
In Rust, let b = a moves our endpoint to b
Copy types like u32 get copied automatically
.clone() makes an explicit copy for types that implement Clone
self takes ownership, &self borrows to read, &mut self borrows to modify
if/else can assign a value directly, e.g. let status = if available { "Online" } else { "Offline" };
? to err or not to err
| Type | Automatically copied? |
|---|---|
| `u32` | yes |
| `usize` | yes |
| `bool` | yes |
| `String` | no |
| `Vec<T>` | no (use `.clone()` when T supports Clone) |
