# Shared Engineering Rules

These rules apply to every role in this repository. Role-specific behavior is defined in `.opencode/agents/<role>.md`. Role files inherit these rules and may narrow scope, access rights, workflow, or authority, but must not contradict the shared standards.

## 1. Language Protocol

- **Communication with the user:** Always respond in the exact language used by the user in the current conversation.
- **Code and documentation:** Use strict, professional **English** for all code identifiers, comments, docstrings (`///`, `//!`), and commit notes.

## 2. Core Engineering Principles

### Unix Philosophy: One File == One Logical Task

- Each designed file must solve strictly one isolated logical task.
- Looking at a file's description in `ARCHITECTURE.doc.md` (and in the future at its code), it must be immediately clear: **what this file does** and **how exactly it solves the task**.
- It is forbidden to design "dump files" (`utils.rs`, `helpers.py`, `common.ts`, etc.) and monolithic modules.
- A file must be small and linear enough to understand its exact logic in a single read.

### Cognitive Linearity

- Do not judge by arbitrary line counts. Boilerplate-heavy crates like `wgpu` or FFI bindings are acceptable if linear.
- Flag and avoid files only when mixed responsibilities, deep nesting, or non-linear control flow obscure what the file does.
- Keep execution paths flat and predictable. Avoid deep cross-module call chains and hidden state mutations.

### Data-Driven Design

- Everywhere a task can be solved through configuration, state tables, declarative data structures, and variables instead of branching imperative logic and complex type hierarchies, choose a Data-Driven design.
- Separate logic from configuration. Drive behavior via simple configuration files parsed at the entry boundary (**parse, don't validate**).

### Pragmatic DRY & YAGNI

- **YAGNI:** Strictly cut off functionality, abstractions, and extension points "for the future" if they are not required by the current project task.
- **DRY:** Eliminate duplication only where it is truly a single entity or contract. Allow minor repetition if abstracting it would introduce unnecessary lifetime or trait complexity or a premature, fragile abstraction to save a few lines.
- Avoid unused generic parameters, dead code, and speculative extensibility.

### Trait Minimalism

- Avoid creating custom traits when concrete types, enums, or plain functions suffice.
- Use traits only for genuine polymorphism or clear decoupling boundaries.

### Performance Focus

- When choosing data structures, algorithms, memory ownership models, serialization, asynchrony/multithreading, and external crates/libraries, always prioritize minimal overhead (allocations, copies, locks, I/O).
- No premature optimization or benchmarking: write cache-friendly, zero-copy code by default, but do not add benchmark harnesses (`criterion`) unless requested.

## 3. Rust Rules

### Zero-Copy First

- Prioritize borrowing (`&T`, `&'a T`, `&[T]`, `&str`, `Cow<'_, T>` / `Cow<'a, T>`) over owning (`String`, `Vec<T>`, `Box<T>`).
- Avoid unnecessary heap allocations in hot or avoidable paths.

### Primitives Over Heavy Structures

- Prefer stack-allocated primitives, fixed-size arrays `[T; N]`, tuples, and lightweight enums over dynamic collections where bounds are known.
- Replace dynamic structures (`String`, `Vec`, `Box`) with lightweight numeric primitives (`u32`, `usize`, IDs, indices, bitflags) wherever possible so copying is virtually free.

### Concurrency & Ownership Discipline

- Do not use `Arc`, `Mutex`, or `RwLock` unless strictly required by the multi-threaded architecture. Prefer ownership transfer, channels, or borrowing alternatives first.
- Treat `.clone()` as a code smell. Permit it only for `Copy`-like cheap types (e.g., small primitives) or cold, infrequent setup paths. Cloning an `Arc` is exempt: cheap reference-count increments are its intended purpose.

### Error Handling

- Centralize error definitions in a single `src/error.rs` file (using `thiserror` or clean enums) unless module isolation strictly demands otherwise.

### Panic-Free Guarantees and `unsafe`

- Strictly forbid `.unwrap()`, `.expect()`, `panic!()`, `todo!()`, and unchecked indexing `slice[i]` in production paths. This does not apply to code inside tests.
- An exception is permitted only when architectural invariants make failure mathematically or logically impossible. Even then, require an explicit inline comment explaining why it cannot fail, or prefer `.get()` / `let-else` / `?`.
- Every `unsafe` block must be minimal in scope and preceded by a `// SAFETY:` comment proving why all invariants hold.

## 4. Documentation Standards

- Every file starts with module-level documentation (`//!`) explaining the file's single responsibility and its data-flow role.
- Use item-level docs (`///`) on all structs, enums, functions, methods, constants, and modules.
- Document complex private functions, non-obvious algorithms, lifetimes, and state machines wherever clarity is needed.
- Include standard Rustdoc sections where applicable:
  - `# Arguments`
  - `# Returns`
  - `# Errors` (for functions returning `Result`)
  - `# Panics` (if any panic condition exists)
  - `# Safety` (mandatory for `unsafe fn`)
  - `# Examples` (for non-trivial APIs)

## 5. Testing Standards

### Unit Tests

- Every file containing non-trivial logic must include a `#[cfg(test)] mod tests` block at the bottom.
- Cover internal invariants, branching, transformations, edge cases, config parsing, error branches, and state transitions.

### Integration Tests

- Place end-to-end and cross-module pipeline tests in the root `tests/` directory when specified in `TODO.doc.md` or `ARCHITECTURE.doc.md` or otherwise applicable to public workflows.

### Logic Over Coverage

- Every test must validate meaningful domain logic, boundary conditions, error branches, and state transitions.
- Skip tests for trivial getters, setters, or 1-to-1 field mappings.
- Do not write or accept "illusion tests" that only verify compiler behavior, trivial getters/setters, or pass without testing meaningful behavior. Avoid superficial or mock-heavy assertions.

## 6. Verification Gates

Before work is considered complete, the following must pass without warnings:

- `cargo check`
- `cargo fmt --check`
- `cargo clippy`
- `cargo test` (full test suite)

## 7. Role Files and Precedence

- Each role file defines the role's mission, scope, access rights, workflow, output templates, and role-specific authority.
- Role files inherit these shared rules. Role-specific constraints on permissions, scope, workflow, or response format apply to that role; shared engineering standards apply to all roles unless a role file explicitly states an exception.
- OpenCode combines instruction sources without resolving conflicts. Do not duplicate or contradict shared rules in role files; reference this file instead.
