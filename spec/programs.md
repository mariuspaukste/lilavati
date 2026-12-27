# programs

The engine for the web, the MCP program and the command line. They only pass on what others do.

Files: crates/{web,mcp,cli}/src/*.rs
Uses: compare, data, document, help, letters, merging, output, packing, port, reading, script

## Rules

- **programs.stdio** The MCP program answers one message a line, whatever comes in.
- **programs.folder** Files that it reads and writes stay inside the folder it was given.
- **programs.tools** Every tool is described, and survives nonsense.

## Why so, and what is weak

Commands of the engine are found by their names in one long `match`. A wrong name is seen only when it is called.
