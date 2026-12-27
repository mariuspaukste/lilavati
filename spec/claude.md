# claude

What Claude talks to: the protocol, the tools, and the document in the chat.

Files: worker/{mcp,tools,view}.js
Uses: changes, store

## Rules

- **claude.protocol** Messages are answered as the Model Context Protocol says, the wrong ones too.
- **claude.key** Without the key there is nothing, and another web page can’t talk to it.
- **claude.shows** The page, the phone, paper, the script and what waits can be seen in the chat.
- **claude.styles** A document can be seen in all styles side by side without changing it. Claude or the person takes one, and in a document of somebody else it waits like every change.
- **claude.round** One answer tells every slip that can be found, so that all are mended in one go. Lines can be replaced by number, and when one edit doesn’t fit, none is made.
- **claude.overview** All pages come in one picture, and what each column of the data holds in one line.
- **claude.short** No description of a tool is longer than 1,000 letters. A longer one may be left out by the app without a word.

## Why so, and what is weak

Each call costs the person time. So an answer brings what the next step would have asked for: all slips and not the first, all pages and not one, all styles and not a name to guess at.

What Claude makes of a description can’t be tested here. When a tool was used wrongly, its description was changed.
