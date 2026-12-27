# claude

What Claude talks to: the protocol, the tools, and the document in the chat.

Files: worker/{mcp,tools,view}.js
Uses: changes, store

## Rules

- **claude.protocol** Messages are answered as the Model Context Protocol says, the wrong ones too.
- **claude.key** Without the key there is nothing, and another web page can’t talk to it.
- **claude.shows** The page, the phone, paper, the script and what waits can be seen in the chat.

## Why so, and what is weak

What Claude makes of a description can’t be tested here. When a tool was used wrongly, its description was changed.
