---
name: sparse-comments
description: Use whenever writing or editing code in quickfiles, before adding, changing or keeping any comment or doc comment, and whenever using `unsafe`, `unwrap`, `expect` or `panic!`, which always need one. Defines when a comment is worth writing, what it may say and where it goes; most code needs none.
---

# Sparse comments

A comment has a specific purpose, and is not always needed. Before writing one, ask what a reader would miss without it: if the answer is nothing, leave it out. Every comment is in English, whatever language the conversation is in.

## What not to write

- **What the name already says.** A function with an explicit name, like `get_user_id()`, needs no comment explaining what it does.
- **How the code works inside.** Implementation details change, and the comment would have to be updated each time. State only the purpose of the function and, where it is not clear, the effect of a parameter, still without going into the implementation.
- **What the prompt asked for.** The request is not documentation. Asked to "make sure a user can't access another user's files", and changing `open_file` to do so, don't add "this makes sure that another user doesn't open the file" on top of the function. The other rules here decide whether it needs a comment at all.

```rust
// Bad: repeats the name, and tells how it is done
/// Gets the user id, reading the SID from the process token on Windows and calling geteuid elsewhere.
pub fn get_user_id() -> io::Result<String>

// Good
pub fn get_user_id() -> io::Result<String>
```

## Doc comments

They are useful only on functions exposed to others, generally to other crates, and only when necessary. A function used only inside its own module needs none.

A special case handled by the function does not belong in its doc comment: find the critical point in the body, and write the comment right above it.

## When a comment helps

- **Code that is not clear at sight.** Most code is readable and needs nothing. For a complex algorithm, like one made of many mathematical formulas, give its name and its purpose.
- **Long functions that work in steps.** When a function has a single purpose but is long (60-100 lines or more) and goes through 4 or more steps, a short comment at the start of each step divides it. A function of 20-30 lines generally doesn't need this, nor does one with only 2 steps.

## Always needed: code that could close the app

This is an exception to the rules above. Every `unsafe` block, `unwrap`, `expect`, `panic!` or other call that could close the application unexpectedly needs a comment right above it, telling why it doesn't happen there. Here the comment may talk about the implementation: that is where the reason is.

For `unsafe` it starts with `// SAFETY:`, the convention of Rust, and tells why the block is correct: a mistake there can crash the application, or corrupt its memory, without any error being returned.

```rust
// Bad: says what the call does
// Gets the first item
let first = items.first().unwrap();

// Good: says why it can't fail
// The empty list has already returned above
let first = items.first().unwrap();
```

Tests are not concerned: there, a panic is how they fail.
