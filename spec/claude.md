# claude

What Claude talks to: the protocol, the tools, and the document in the chat.

Files: worker/{mcp,tools,view}.js
Uses: changes, store

## Rules

- **claude.protocol** Messages are answered as the Model Context Protocol says, the wrong ones too.
- **claude.key** Without the key there is nothing, and another web page can’t talk to it.
- **claude.shows** The page, the phone, paper, the script and what waits can be seen in the chat.
- **claude.short** No description of a tool is longer than 1,000 letters. A longer one may be left out by the app without a word.

## Why so, and what is weak

What Claude makes of a description can’t be tested here. When a tool was used wrongly, its description was changed.
