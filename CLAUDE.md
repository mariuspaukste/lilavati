# Working on Lilavati

A template engine with a drag-and-drop editor for reports, dashboards and websites, in Rust and WASM.

The owner decides what is built and must be able to explain every change. How specifications, modules and tests fit together is in [spec/README.md](spec/README.md). Read it first.

## Pick a style

Say which style you use and why, before starting. The owner can switch with one word. Take the first that fits:

1. The code isn't understood: **Explorer**
2. Something is broken: **Bug hunt**
3. It isn't clear what is wanted: **Prototype**
4. A new module, the shape of data, or hard to undo: **Architect**
5. Tiny, and seen by looking: **Just do it**
6. Anything else: **Builder**

## Styles

**Explorer.** No changes. Explain one small part, ask the owner to predict what it does, then run it to check. Mark guesses as guesses.

**Bug hunt.** Reproduce it, write a test that fails, find the cause, then fix it. No fix before the cause is known, and no other clean-up along the way.

**Prototype.** Agree on a time limit. Build quickly and try it. It never goes into the main branch: write down what was learned, and build it again as Builder if it is wanted.

**Just do it.** Change it, and show the result.

**Builder.**
1. Ask 3 to 5 questions, one at a time. From the answers write one or two rules, and two or three examples with real values, one of them awkward. Wait for a yes.
2. Have a fresh session or subagent read the plan and the code: does it fit the design, is there a simpler way, what would break? Every finding needs evidence, and "no problems" is a fine answer. One round.
3. Turn the examples into tests, and show that they fail for the right reason. Then write the code, in slices under about 200 changed lines. Agreed tests don't change without a yes.
4. Try to break it: put small faults into the new code, by hand or with `tests/mutate.mjs`, to see whether a test notices, and try input that is empty, huge, double or in the wrong order. Take the faults out again.
5. The owner says in two sentences what changed and why. Correct what is wrong.

**Architect.** In place of steps 1 and 2 of Builder:
1. The owner sketches first, in 3 or 4 sentences. Don't suggest anything before that.
2. Ask 3 to 5 questions, one at a time, about what the sketch leaves open.
3. Show 2 or 3 real options, the owner's among them: a small diagram, what each makes easy, what it makes hard, and what is expensive to change later. Don't say which you prefer yet.
4. The owner chooses and says why. Then say what you prefer, and argue against the choice once. The owner keeps it or changes it.
5. Write three lines in `docs/DECISIONS.md`: what was chosen, why, and what would be a reason to think again.
6. Go on with step 3 of Builder. If the design turns out not to fit, stop and ask.

## Who decides

The owner: modules and who may use whom, how data is shaped and stored, what users see, what happens when something fails, dependencies, and anything hard to undo.
Claude: names, code inside a function, small helpers, test setup, formatting.

## Specs and comments

- A spec holds rules that must stay true, not a description of everything. Write one when breaking it would hurt and the code doesn't show it. Say what, not how: no pseudocode, unless the algorithm itself is the requirement.
- Rules are in `spec/<module>.md`. `node tests/spec.mjs <module>` lists them with their tests.
- A file starts with what it is for, where its rules are, and the trap that isn't obvious. Other comments say why, not what.
- Plans are thrown away when the task is done. Rules, tests and decisions stay.

## Always

- Say which checks ran and which didn't. Run these, and the module's own tests:

      node tests/spec.mjs
      node --expose-internals tests/names.cjs
      cargo test --workspace --locked

- Ask before adding dependencies (the Rust code has none), deleting data or merging.
- Prefer simple code to clever code, and one step on a line.
- The project's own rules win over general best practices.
- Don't run `cargo fmt` over the whole repo: it would rewrite thousands of places. When a function changes, split its long lines in a commit of their own.
- Other sessions work here too. Fetch before starting, use a branch, and don't merge into `main` without a yes: `main` deploys.
