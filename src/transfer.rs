//! The static TypeScript-to-Rust transfer table.
//!
//! Hand-written Rust data rather than a parsed file, so it cannot fail at runtime.
//! The agent may personalise these concepts but never invents them (decision D2).

use serde::{Deserialize, Serialize};

use crate::graph::SkillId;

/// How a concept relates to what a TypeScript developer already knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GapKind {
    /// The instinct carries over; mostly new syntax.
    Transfers,
    /// Looks the same as in TypeScript but behaves differently.
    FalseFriend,
    /// No TypeScript counterpart.
    New,
}

/// One TypeScript-to-Rust concept with its check question.
#[derive(Debug, PartialEq, Eq)]
pub struct Concept {
    /// Stable key, used in gaps, step keys and evidence.
    pub key: &'static str,
    pub title: &'static str,
    pub kind: GapKind,
    /// The TypeScript-side skill this concept builds on, if any.
    pub anchor: Option<SkillId>,
    pub difference: &'static str,
    pub ts_snippet: &'static str,
    pub rust_snippet: &'static str,
    /// Keys of concepts that must come first.
    pub prerequisites: &'static [&'static str],
    pub question: &'static str,
    pub options: &'static [&'static str],
    /// Index into `options` of the correct answer.
    pub answer: usize,
    /// The Rust Book or Rust by Example.
    pub link: &'static str,
}

/// Looks a concept up by key.
pub fn concept(key: &str) -> Option<&'static Concept> {
    TABLE.iter().find(|c| c.key == key)
}

/// Position of a concept in the table, used as the ordering tie-break.
pub fn position(key: &str) -> Option<usize> {
    TABLE.iter().position(|c| c.key == key)
}

/// The transfer table, in teaching order (the tie-break for path ordering).
pub static TABLE: &[Concept] = &[
    Concept {
        key: "package-manager",
        title: "npm and package.json become cargo and Cargo.toml",
        kind: GapKind::Transfers,
        anchor: Some(SkillId::NODE_JS),
        difference: "cargo builds, tests, formats and lints as well as fetching crates. Cargo.lock plays the role of package-lock.json.",
        ts_snippet: "// package.json\n{ \"dependencies\": { \"zod\": \"^3.23.0\" } }",
        rust_snippet: "# Cargo.toml\n[dependencies]\nserde = { version = \"1\", features = [\"derive\"] }",
        prerequisites: &[],
        question: "Which file plays the role of package.json in a Rust project?",
        options: &[
            "Cargo.lock",
            "Cargo.toml",
            "src/main.rs",
            "rust-toolchain.toml",
        ],
        answer: 1,
        link: "https://doc.rust-lang.org/book/ch01-03-hello-cargo.html",
    },
    Concept {
        key: "modules",
        title: "ES modules become mod, use and pub",
        kind: GapKind::Transfers,
        anchor: Some(SkillId::JAVASCRIPT),
        difference: "Modules are declared with `mod`, not found by import path alone, and every item is private until marked `pub`.",
        ts_snippet: "// utils.ts\nexport function helper() {}\n// main.ts\nimport { helper } from \"./utils\";",
        rust_snippet: "// main.rs\nmod utils;\nuse utils::helper;\n// utils.rs\npub fn helper() {}",
        prerequisites: &[],
        question: "`fn helper()` in `mod utils` has no `pub`. What happens when main.rs calls `utils::helper()`?",
        options: &[
            "It compiles and runs",
            "A warning, then it runs",
            "Compile error: function `helper` is private",
            "A panic at runtime",
        ],
        answer: 2,
        link: "https://doc.rust-lang.org/book/ch07-03-paths-for-referring-to-an-item-in-the-module-tree.html",
    },
    Concept {
        key: "generics",
        title: "Generics, with trait bounds instead of structural constraints",
        kind: GapKind::Transfers,
        anchor: Some(SkillId::TYPESCRIPT),
        difference: "Generic code is compiled once per concrete type, and what a `T` can do is declared with trait bounds.",
        ts_snippet: "function first<T>(xs: T[]): T | undefined {\n  return xs[0];\n}",
        rust_snippet: "fn first<T>(xs: &[T]) -> Option<&T> {\n    xs.first()\n}",
        prerequisites: &[],
        question: "`fn largest<T>(xs: &[T]) -> &T` compares items with `>`. What does the compiler require?",
        options: &[
            "Nothing extra, it compiles",
            "A bound such as `T: PartialOrd`",
            "A runtime type check",
            "That T is a number type",
        ],
        answer: 1,
        link: "https://doc.rust-lang.org/book/ch10-01-syntax.html",
    },
    Concept {
        key: "enums",
        title: "Union types versus enums",
        kind: GapKind::FalseFriend,
        anchor: Some(SkillId::TYPESCRIPT),
        difference: "A Rust enum is a named, closed set of variants that can carry data, and `match` must cover every variant. There are no ad hoc `string | number` unions.",
        ts_snippet: "type Shape =\n  | { kind: \"circle\"; r: number }\n  | { kind: \"square\"; side: number };",
        rust_snippet: "enum Shape {\n    Circle { r: f64 },\n    Square { side: f64 },\n}",
        prerequisites: &[],
        question: "A `match` on `Shape` handles only `Shape::Circle`. What happens?",
        options: &[
            "Compile error: non-exhaustive patterns",
            "It compiles and a Square falls through",
            "A panic when a Square arrives",
            "It returns undefined for a Square",
        ],
        answer: 0,
        link: "https://doc.rust-lang.org/book/ch06-00-enums.html",
    },
    Concept {
        key: "option",
        title: "null and undefined versus Option",
        kind: GapKind::FalseFriend,
        anchor: Some(SkillId::JAVASCRIPT),
        difference: "There is no null. A value that may be missing has type `Option<T>`, and the compiler makes you handle `None` before you use it.",
        ts_snippet: "const user = users.find((u) => u.id === id);\nconsole.log(user?.name);",
        rust_snippet: "let user = users.iter().find(|u| u.id == id);\nif let Some(u) = user {\n    println!(\"{}\", u.name);\n}",
        prerequisites: &["enums"],
        question: "What does `let name: String = None;` do?",
        options: &[
            "name holds null",
            "name is an empty string",
            "A panic at runtime",
            "Compile error: mismatched types",
        ],
        answer: 3,
        link: "https://doc.rust-lang.org/book/ch06-01-defining-an-enum.html#the-option-enum-and-its-advantages-over-null-values",
    },
    Concept {
        key: "result",
        title: "try/catch versus Result and ?",
        kind: GapKind::FalseFriend,
        anchor: Some(SkillId::JAVASCRIPT),
        difference: "Errors are return values of type `Result<T, E>`, not exceptions. `?` returns the error early from the current function; nothing unwinds to a distant catch.",
        ts_snippet: "try {\n  const text = await readFile(path);\n} catch (e) {\n  console.error(e);\n}",
        rust_snippet: "fn load(path: &Path) -> Result<Config, Error> {\n    let text = std::fs::read_to_string(path)?;\n    parse(&text)\n}",
        prerequisites: &["enums", "option"],
        question: "Inside `fn load() -> Result<Config, Error>`, what does `read(path)?` do when `read` returns `Err(e)`?",
        options: &[
            "Throws an exception up the stack",
            "Returns `Err` from load early, converting e with `From`",
            "Panics",
            "Evaluates to undefined",
        ],
        answer: 1,
        link: "https://doc.rust-lang.org/book/ch09-02-recoverable-errors-with-result.html",
    },
    Concept {
        key: "ownership",
        title: "Ownership and moves",
        kind: GapKind::New,
        anchor: None,
        difference: "Every value has one owner. Assigning a heap value moves it, and the old name can no longer be used.",
        ts_snippet: "const a = { s: \"hi\" };\nconst b = a;\nconsole.log(a.s); // fine: a and b share one object",
        rust_snippet: "let a = String::from(\"hi\");\nlet b = a; // a is moved into b\n// println!(\"{a}\"); would not compile",
        prerequisites: &[],
        question: "`let a = String::from(\"hi\"); let b = a; println!(\"{a}\");` What happens?",
        options: &[
            "It prints hi",
            "Compile error: borrow of moved value `a`",
            "It prints an empty string",
            "A panic at runtime",
        ],
        answer: 1,
        link: "https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html",
    },
    Concept {
        key: "borrowing",
        title: "Borrowing: shared or mutable, never both",
        kind: GapKind::New,
        anchor: None,
        difference: "References are checked at compile time: any number of `&T` or exactly one `&mut T` at a time.",
        ts_snippet: "const v = [1];\nconst first = v[0];\nv.push(2); // fine",
        rust_snippet: "let mut v = vec![1];\nlet first = &v[0];\n// v.push(2); would not compile while `first` is in use\nprintln!(\"{first}\");",
        prerequisites: &["ownership"],
        question: "`let mut v = vec![1]; let first = &v[0]; v.push(2); println!(\"{first}\");` What happens?",
        options: &[
            "It prints 1",
            "It prints 2",
            "Compile error: cannot borrow `v` as mutable because it is also borrowed as immutable",
            "Undefined behaviour",
        ],
        answer: 2,
        link: "https://doc.rust-lang.org/book/ch04-02-references-and-borrowing.html",
    },
    Concept {
        key: "no-gc",
        title: "No garbage collector: drop at end of scope",
        kind: GapKind::New,
        anchor: None,
        difference: "Memory is freed deterministically when its owner goes out of scope. There are no GC pauses and no finalizers to wait for.",
        ts_snippet: "function f() {\n  const big = new Array(1e6).fill(0);\n} // freed later, whenever the GC runs",
        rust_snippet: "fn f() {\n    let big = vec![0u8; 1_000_000];\n} // freed here, at the closing brace",
        prerequisites: &["ownership"],
        question: "When is the memory of a `String` owned by a local variable freed?",
        options: &[
            "When the garbage collector runs",
            "When you call free()",
            "When the variable goes out of scope",
            "Only when the program exits",
        ],
        answer: 2,
        link: "https://doc.rust-lang.org/book/ch15-03-drop.html",
    },
    Concept {
        key: "closures",
        title: "Arrow functions become closures",
        kind: GapKind::Transfers,
        anchor: Some(SkillId::JAVASCRIPT),
        difference: "A closure borrows or moves what it captures. `move` transfers ownership into the closure.",
        ts_snippet: "const name = \"Sam\";\nconst greet = () => console.log(`hi ${name}`);",
        rust_snippet: "let name = String::from(\"Sam\");\nlet greet = move || println!(\"hi {name}\");",
        prerequisites: &["borrowing"],
        question: "After `let greet = move || println!(\"hi {name}\");` where `name` is a `String`, can you still use `name`?",
        options: &[
            "No, it was moved into the closure",
            "Yes, closures share captured values",
            "Only inside an unsafe block",
            "Only if greet is never called",
        ],
        answer: 0,
        link: "https://doc.rust-lang.org/book/ch13-01-closures.html",
    },
    Concept {
        key: "traits",
        title: "Interfaces versus traits",
        kind: GapKind::FalseFriend,
        anchor: Some(SkillId::TYPESCRIPT),
        difference: "TypeScript interfaces are structural: the right shape fits. Rust traits are nominal: a type implements a trait only through an explicit `impl`.",
        ts_snippet: "interface Shape { area(): number }\nconst sq = { area: () => 4 }; // fits Shape by shape",
        rust_snippet: "trait Shape { fn area(&self) -> f64; }\nimpl Shape for Square {\n    fn area(&self) -> f64 { self.side * self.side }\n}",
        prerequisites: &["generics"],
        question: "`Square` has a method `fn area(&self) -> f64` but no `impl Shape for Square`. Can you pass it where `impl Shape` is expected?",
        options: &[
            "Yes, the shape matches",
            "No: traits are implemented explicitly",
            "Yes, with a warning",
            "Only checked at runtime",
        ],
        answer: 1,
        link: "https://doc.rust-lang.org/book/ch10-02-traits.html",
    },
    Concept {
        key: "iterators",
        title: "Array methods become iterator adapters",
        kind: GapKind::Transfers,
        anchor: Some(SkillId::JAVASCRIPT),
        difference: "`map` and `filter` are lazy and do nothing until consumed, for example by `collect()`.",
        ts_snippet: "const doubled = xs.map((x) => x * 2);",
        rust_snippet: "let doubled: Vec<i32> = xs.iter().map(|x| x * 2).collect();",
        prerequisites: &["closures", "traits"],
        question: "What is `doubled` after `let doubled = v.iter().map(|x| x * 2);`?",
        options: &[
            "A Vec<i32>",
            "An array",
            "A Promise",
            "A lazy iterator: nothing runs until it is consumed",
        ],
        answer: 3,
        link: "https://doc.rust-lang.org/book/ch13-02-iterators.html",
    },
    Concept {
        key: "lifetimes",
        title: "Lifetimes",
        kind: GapKind::New,
        anchor: None,
        difference: "When a function returns a reference, the compiler must know which input it borrows from. Lifetime parameters say so.",
        ts_snippet: "function longest(a: string, b: string): string {\n  return a.length > b.length ? a : b;\n}",
        rust_snippet: "fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {\n    if a.len() > b.len() { a } else { b }\n}",
        prerequisites: &["borrowing", "generics"],
        question: "`fn longest(a: &str, b: &str) -> &str { if a.len() > b.len() { a } else { b } }` What happens?",
        options: &[
            "It compiles",
            "It returns a copy of the string",
            "Compile error: missing lifetime specifier",
            "A panic when the lengths are equal",
        ],
        answer: 2,
        link: "https://doc.rust-lang.org/book/ch10-03-lifetime-syntax.html",
    },
    Concept {
        key: "futures",
        title: "async/await versus lazy Futures",
        kind: GapKind::FalseFriend,
        anchor: Some(SkillId::JAVASCRIPT),
        difference: "A Promise starts running when created. A Rust Future does nothing until it is awaited or polled, and you choose the runtime that polls it.",
        ts_snippet: "const p = fetchUser(1); // the request is already in flight\nconst user = await p;",
        rust_snippet: "let fut = fetch_user(1); // nothing has happened yet\nlet user = fut.await;",
        prerequisites: &["traits"],
        question: "`let fut = fetch_user(1);` is never awaited. What happens?",
        options: &[
            "The request runs in the background",
            "It blocks until the request is done",
            "Nothing runs: futures are lazy until awaited or polled",
            "Compile error",
        ],
        answer: 2,
        link: "https://doc.rust-lang.org/book/ch17-01-futures-and-syntax.html",
    },
    Concept {
        key: "send-sync",
        title: "Send and Sync: thread safety in the type system",
        kind: GapKind::New,
        anchor: None,
        difference: "The compiler tracks which types may move to or be shared between threads, so data races are compile errors.",
        ts_snippet: "// one event loop: no shared-memory threads by default\nnew Worker(\"./worker.js\");",
        rust_snippet: "let name = Arc::new(String::from(\"Sam\"));\nlet n = Arc::clone(&name);\nstd::thread::spawn(move || println!(\"{n}\"));",
        prerequisites: &["traits", "closures"],
        question: "You `std::thread::spawn` a closure that uses an `Rc<String>`. What happens?",
        options: &[
            "Compile error: `Rc<String>` cannot be sent between threads safely",
            "It works, Rc is reference counted",
            "A data race at runtime",
            "It works but leaks memory",
        ],
        answer: 0,
        link: "https://doc.rust-lang.org/book/ch16-04-extensible-concurrency-sync-and-send.html",
    },
    Concept {
        key: "macros",
        title: "Macros",
        kind: GapKind::New,
        anchor: None,
        difference: "Names ending in `!` are macros, expanded at compile time. `#[derive(...)]` generates trait impls for you.",
        ts_snippet: "console.log(`x = ${x}`);",
        rust_snippet: "println!(\"x = {x}\");\nlet v = vec![1, 2, 3];",
        prerequisites: &[],
        question: "Why does `println!` end with `!`?",
        options: &[
            "It panics on failure",
            "It is unsafe",
            "It is a macro, expanded at compile time",
            "It returns a Result",
        ],
        answer: 2,
        link: "https://doc.rust-lang.org/rust-by-example/macros.html",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn table_integrity() {
        assert!((14..=17).contains(&TABLE.len()), "about 15 concepts");
        let mut keys = HashSet::new();
        for c in TABLE {
            assert!(keys.insert(c.key), "duplicate key {}", c.key);
            assert!(c.options.len() >= 2, "{} needs options", c.key);
            assert!(c.answer < c.options.len(), "{} answer out of range", c.key);
            assert!(
                c.link.starts_with("https://doc.rust-lang.org/book/")
                    || c.link
                        .starts_with("https://doc.rust-lang.org/rust-by-example/"),
                "{} link must be The Book or Rust by Example",
                c.key
            );
            assert!(!c.ts_snippet.is_empty() && !c.rust_snippet.is_empty());
            assert!(!c.question.is_empty() && !c.difference.is_empty());
            if c.kind == GapKind::New {
                assert!(
                    c.anchor.is_none(),
                    "{} is new ground, so no TS anchor",
                    c.key
                );
            } else {
                assert!(c.anchor.is_some(), "{} needs a TS anchor", c.key);
            }
        }
        for (i, c) in TABLE.iter().enumerate() {
            for p in c.prerequisites {
                assert!(
                    concept(p).is_some(),
                    "{} names unknown prerequisite {p}",
                    c.key
                );
                assert!(
                    position(p) < Some(i),
                    "{} comes before its prerequisite {p}",
                    c.key
                );
            }
        }
    }

    #[test]
    fn table_names_required_false_friends_and_new_ground() {
        for key in ["enums", "traits", "futures", "option", "result"] {
            assert_eq!(
                concept(key).map(|c| c.kind),
                Some(GapKind::FalseFriend),
                "{key}"
            );
        }
        for key in [
            "ownership",
            "borrowing",
            "lifetimes",
            "no-gc",
            "send-sync",
            "macros",
        ] {
            assert_eq!(concept(key).map(|c| c.kind), Some(GapKind::New), "{key}");
        }
    }
}
