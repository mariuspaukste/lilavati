# A server of one's own

The page works without a server. With one, on Cloudflare's free plan, templates are kept in its database: the same list on every device, Claude writes them through MCP, programs fill them over [HTTP](HTTP.md), and several people change one at the same time.

## Signing in

The list begins with a login screen when the page has a server. The page of this repository has one, named in `web/index.html` in `<meta name="lilavati-server">`: `content` is the server, `data-for` the host of the page. Take the line out, or put in your own, for a page of your own.

1. Once, on one device: open the owner's link, which the tool `documents` gives as `templates_page`, and choose Create a passkey.
2. From then on, on any device: open the page and choose Sign in. The passkey of an iPhone, an Android phone or a password manager is there on all devices that share it. For others there is Server, Add another passkey.
3. Whoever goes on without signing in has templates in the browser only.

## Where templates are kept

| | Signed in | Not signed in |
|---|---|---|
| In | The SQL database (SQLite) of the Durable Object `SpaceObject`, in the table `kept` | IndexedDB of this browser |
| Earlier versions | The last hundred, and those with a name for good. What happened goes back 500 changes | Twenty |
| Seen by | The owner, Claude, and those who got a link | Only this browser |

Move all to the database takes what is in the browser there, with earlier versions. One that has the name of another gets a number. Each is taken out of the browser only after it was read back and is the same.

### History, and changes that wait

Every change makes a version. History, in the menu of a document and in the editor, tells for each when it was made, by whom (a person, Claude, Claude after you agreed, a program), the note that was left, and how many lines came and went. Press one to see the lines, compare it with the present one, bring it back, or give it a name, so that it is never thrown away. Bringing one back is a change too, so nothing gets lost by it. What somebody types within ten minutes is one entry.

Claude's changes to a document that was there before the chat don't go into it at once. They wait beside it: everyone still sees the old one, and in the page stands "Claude suggests changes". There, or in the view that Claude shows in the chat, you see what changes and press Keep or Discard. Each place is a card with the heading or function it belongs to. A line that changed in part stands there once, with the old words struck out and the new ones beside them. In the page the part of each page that looks otherwise is shown before and after. Untick a card to leave it out: the rest is kept, and that one is dropped. If the rest doesn't work without it, nothing is kept and you are told why. If you say yes in the chat, Claude keeps them with `keep_changes`, and the history says that you agreed. Changes that people make in the meantime are joined with them. A document that Claude made in the same chat is changed at once, until somebody else changes something in it. "Changes by Claude" in the menu of a document switches the asking off or on.

On the list each has Open, Rename, Make a copy, History, Changes by Claude, Links for others, Save to a file, PDF, Copy to this browser and Delete. New, Import and the examples make documents in the database.

A second database of the same kind has the owner's data tables. Cloudflare's other SQL database, D1, is made for many Workers that read the same tables, and has to be set up first.

## What is private

The database has no address of its own. Everything goes through the server, which lets in:

| With | One gets |
|---|---|
| `KEY`, in the address for Claude or in the header of [HTTP](HTTP.md) | Everything |
| The owner's link (`templates_page`), and a passkey once there is one | Everything on the list, links, tables and queries |
| A link of a document | That document, to read, to fill in its settings, or to change |

### The owner's passkey

A window of the server itself asks the device for a fingerprint, a face or its code. From then on the owner's link alone opens nothing, and the page doesn't keep it any more. Signing in lasts 30 days. Someone who is signed in can add passkeys for other devices, and sign out here or everywhere.

Until there is a passkey, whoever has the owner's link can add the first one, so do it before you give the link to another device. If all passkeys are lost, set another `KEY` in Cloudflare: passkeys of the old one don't count any more. The documents and tables stay, every link changes, and so does the address for Claude.

`KEY` itself, and Claude with it, doesn't need the passkey.

### Links

Each document has three links that follow from `KEY`: to change it, to fill in its settings, to look at it. Any number of others can be made, each for somebody, with an end if wanted: Links for others in the menu of a document, or the tool `share`. A link that is cancelled stops working at once, and whoever has the document open with it is sent away. Cancel all links also changes the three. A document that is deleted leaves no links, also not for a later one with its name.

What somebody has seen, saved or printed can't be taken back.

### Tables and queries

Tables are for data that readers shouldn't have. They are in a Durable Object of their own, whose database holds nothing else, and no document or link leads to them. A document gets the answer to a query:

```lua
data("sales", { query = "Sales by month" })
chart{ "sales", x = "month", y = "amount" }
```

- The owner writes the query, not the document: Data tables on the list, the tools `tables` and `queries`, or `/api/tables` and `/api/queries`.
- Each query says which documents may ask it. For others there is no such query.
- A query is one `SELECT` or `WITH` of SQLite. It can't write, and it can't reach anything but these tables.
- The answer goes to everyone who has the document open, all of it, also what the page doesn't draw. So add things up, and leave out names.
- When a table is replaced, the answers follow, also in open pages.

Claude and programs work on the tables too. The tool `tables` makes them from CSV, adds rows, changes them with one `INSERT`, `UPDATE` or `DELETE`, and goes back by one step with `do = undo`. `POST /api/tables/{name}` adds rows. Everyone who has the address for Claude can do that, so it is as secret as a password.

At most 50,000 rows and 90 columns a table, and 20,000 rows an answer. On the command line, the answer is a file beside the document: `Sales by month.csv`.

### Backups

Every night at three a copy of everything is made: documents with their named versions and waiting changes, originals, tables, queries and fonts. Copies are in a database of their own, so deleting a document doesn't reach them. Seven days, four weeks and six months stay. **Server → Backups** on the list shows them, makes one, brings back one document or everything, and saves a copy as a `.zip` of ordinary files. Bringing back adds versions and deletes nothing.

Copies are in the same Cloudflare account. To be safe also from losing that, let a program fetch `GET /api/backup` now and then, or save a file by hand. [The specification](../spec/backup.md) has every rule and the format of the file.

### Documents that stopped

If a document doesn't run any more, because a component, a query or the server changed, the list says so in red, with the line and the reason. Claude and programs are told in `stops`. [The rules](../spec/health.md).

## Requests of the list

The address is `/me/shelf`, with `Authorization: Bearer` and the word from signing in. Without it the answer is 401. The address in the owner's link has a key in place of `me`, made from `KEY`, and works without a word as long as there is no passkey.

| Request | Gives |
|---|---|
| `GET /me/shelf` | `documents`, with name, time and links, and whether it is `locked` |
| `GET`, `PUT`, `DELETE /me/shelf/{name}` | The script and the `libraries` it uses, keeps the one in the body, deletes it |
| `POST /me/shelf/{name}` | Another name: `{"name": "…"}` |
| `GET /me/shelf/{name}?versions`, `?rev=` | What is kept of it, and the script of one version |
| `DELETE /me/shelf`, `?all` | Signs out, or signs out everyone |
| `GET`, `POST`, `DELETE /me/links/{name}` | The links, makes one from `may`, `label` and `days`, cancels one by `?id=`, or `?all` |
| `GET /me/tables`, `PUT`, `DELETE /me/tables/{name}` | The tables, keeps one from CSV, deletes it |
| `GET`, `POST /me/queries` | The queries, tries the `sql` in the body |
| `PUT`, `DELETE /me/queries/{name}` | Keeps `sql` and `documents`, deletes it |
| `GET /me/copies`, `/me/copies/{id}` | Backups, and one of them as a `.zip` (`?list`: the names in it) |
| `POST`, `PUT /me/copies` | Makes one now, takes one from a file |
| `POST /me/copies/{id}` | Brings back everything, or one `document` |
| `POST /me/health` | Looks at documents that nobody looked at since something changed: `left`, `stopped` |
| `GET /me/owner` | The window for the passkey |

## A document right in the chat

Ask Claude to **show** a document. In apps that support [MCP Apps](https://modelcontextprotocol.io/extensions/apps/overview) it appears in the conversation, with four views: the page, the page as on a phone, the sheets of paper, and the script. **Larger** fills the screen. In **Script** you can change lines and press **Run**: the document is saved for everyone, and a mistake is told with its line. If somebody else changed the document in the meantime, nothing is overwritten.

The view is one page, `worker/view.js`, that the server gives as the resource `ui://lilavati/view`. It runs apart from the chat and talks only through it, with two tools that Claude itself doesn't get, `panel_read` and `panel_save`. Charts by ECharts are drawn there, but don't answer to the finger as they do in the editor; **Open editor** leads there.
