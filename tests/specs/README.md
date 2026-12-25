# Published test files

Collections that others wrote, to check Lilavati against. Everything here
belongs to its authors and is used under their licences.

| Folder | What | From | Licence |
|---|---|---|---|
| `json.txt` | JSONTestSuite's `test_parsing`, one file a line: name, tab, base64 | github.com/nst/JSONTestSuite | MIT, © 2016 Nicolas Seriot |
| `csv/` | csv-spectrum, without `location_coordinates`, whose two files disagree | github.com/max-mapper/csv-spectrum | BSD |
| `png/` | PngSuite. `expected.txt` holds a checksum (FNV-1a) of each picture's pixels as libpng reads them | www.schaik.com/pngsuite | see `png/LICENSE`, © Willem van Schaik |
| `lua/` | Lua 5.4.7's own tests | github.com/lua/lua | MIT, © 1994–2024 Lua.org, PUC-Rio |
| `mcp/` | JSON Schemas of the Model Context Protocol, three versions of it | github.com/modelcontextprotocol/modelcontextprotocol | MIT and Apache 2.0, © its contributors |

They are run by `crates/core/tests/specs.rs`, `crates/lua/tests/official.rs` and `tests/mcp.mjs`.
