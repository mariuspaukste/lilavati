# Specifications

One file for each module. It says what the module promises, in rules that have names, and a program holds them against the code and the tests:

```text
node tests/spec.mjs            what is wrong, and a board of all modules
node tests/spec.mjs backup     the rules of one module, where each is tested, and who uses it
```

Guides for people who use Lilavati are in [docs](../docs/README.md). Here is what somebody needs who changes it.

## What a specification has

```markdown
# backup

What it is for, in a sentence or two.

Files: worker/{backup,copies}.js
Uses: base
Longest file: 700

## Rules

- **backup.once** A part that several copies have is stored once.

## Why so, and what is weak
```

- **Files** Every source file belongs to exactly one module.
- **Uses** The modules whose files it imports, no more and no fewer. No two modules may use each other, not through others either.
- **Longest file** in lines. Without it, 700. A number that is higher may only become lower.
- **Rules** A name, and one thing that can be seen to be true or not. Names are words, since numbers would change with every rule put in between. A rule that changes its meaning gets a new name.
- A rule without a test says why: `(No test: …)`.
- **What is weak** is said by whoever knows best: who made it.

A test says which rules it is for, in front of its name (`'backup.once: …'`) or on the line above it (`// spec: backup.once`).

## Adding a module

1. Write `spec/name.md` first. If a rule is hard to put into one sentence, the module does two things.
2. Write its test, with the rules in front. `tests/kit.mjs` gives a server in memory whose steps can be made to fail.
3. Write the code until the test passes, and add the part to `tests/all.mjs` and `.github/workflows/pages.yml`.
4. `node tests/spec.mjs` says which files or borders were forgotten, and `node --expose-internals tests/names.cjs` which names nobody defined.
5. Test the test: `node tests/mutate.mjs worker/name.js -- node tests/name.mjs native` puts small faults into the code, one by one. Each that nobody notices is a rule that is missing or a test that looks away.
6. `node docs/make.mjs http://127.0.0.1:8080/` brings the made parts of the docs up to date.

Changing a module is the same from step 2. A fault that somebody found gets a rule or a test before it is mended.

## How others do it, and what was taken

| | What they do | Here |
|---|---|---|
| test262 (JavaScript) | Each test names the part of the standard it is for, by a name and no longer by the number of the section | The same, and also the other way: a rule without a test is a fault |
| CommonMark | The examples in the specification are the tests | The guide of the script language: every example in it is run |
| SQLite | Makes every single step fail once, and looks whether the database is still whole | `backup.whole` does this for copies |
| Mutation testing, as Stryker and PIT do it | Puts faults into the code to test the tests | `tests/mutate.mjs`, by hand and not on every push, since it takes minutes |
| Standards such as UAX #14, PDF/A, JSON | Come with files of cases, or a program that judges | Used as they are, see [TESTING.md](../docs/TESTING.md) |

## Where this can deceive

- **A mark isn't a proof.** A test can name a rule and look at something else. `mutate.mjs` finds this, but only where somebody runs it. The first run on `backup` found that its tests had no font in them.
- **Rules can be forgotten.** What nobody wrote down isn't missed by a program. Most rules here were written after the code, from its tests, so they say what is tested more than what should be.
- **Borders are of files, not of values.** The checker sees imports. `Space` gives its methods to its parts, and commands of the engine are called by names in texts: both can cross a border unseen.
- **`document` is too large**: 11,000 lines, of which thirteen files know each other in a circle. Its rules are good, and its borders aren't.
