# What others may change

A script is for its author. Everybody else gets Customize, which shows only what the author exposed. Three words make that form; [WORDS.md](WORDS.md) has their options.

- `setting("color", "#1d7a66", { … })` is one value. `as` picks a control: `swatches`, `buttons`, `switch`, `slider`. `html` draws one of your own.
- `panel([[…]])` is HTML for several settings together.
- `slot("stories", { accept = { "Story", "Quote" } })` is a place where people add elements. They search the components by name, `about` and `tags`, see each one drawn with its `sample`, fill in its options, move, copy and remove it, and save a filled one for later.

## Controls in HTML

The HTML runs in a frame without access to the page, to storage or to the script. All it can do is set the values it was given, and the engine checks those like any other.

| In the HTML | Does |
|---|---|
| `<input name="color">`, `<select name=…>`, `<textarea name=…>` | Shows and changes that setting. In the HTML of a single setting the name can be left out |
| `<button data-set="mood=calm">` | Sets it. Has `aria-pressed="true"` while it is so |
| `<b data-value="mood">` | Shows the value |
| `<div data-when="mood=calm">` | Is there only then |
| `lila.set(name, value)`, `lila.on(f)` | For scripts: set one value, hear of all |
| `var(--accent)`, `--ink`, `--soft`, `--panel`, `--edge`, `--hover`, `--on-accent` | The colors of the tool, which has themes |

## Where it is kept

In one line at the top of the script, as plain values:

```lua
customized{ color = "#a03d4e", stories = { { "Quote", text = "Quiet and light.", who = "Rasa" } }, saved = { { title = "Our best quote", item = { "Quote", text = "…" } } } }
```

It is written as data and read as data, so nothing that people type can become part of the script. An element whose component is gone, or isn't accepted any more, is left out. Leave the line in place when you edit the script; delete it to go back to what the author chose.
