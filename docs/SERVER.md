# A server of one's own

The page works without a server. With one, on Cloudflare's free plan, documents are also kept online: Claude writes them through MCP, programs fill them over [HTTP](HTTP.md), and several people change one at the same time.

## Where things are kept

| | In the browser | On the server |
|---|---|---|
| What | Templates on the list, with six earlier versions of each | Documents, with their earlier versions |
| In | IndexedDB | The SQL database (SQLite) of the Durable Object `SpaceObject`, in the table `kept` |
| Seen by | Only this browser | Everyone who has a link |

The Durable Object has the database inside of it, so nothing has to be set up, and what is written is seen by all who have a document open. The owner's data tables have a second one of the same kind. Cloudflare's other SQL database, D1, is made for many Workers that read the same tables, and has to be set up first.

## The documents on the list of templates

The tool `documents` gives `templates_page`: a link with `#shelf=` that puts all documents of the server on the list in the page. It asks first, and names the server. Then:

- Open together: the live document, the same that Claude sees.
- Copy to this browser: a template of one's own. The server keeps its document.
- Put on my server, in the menu of a template: under its name. One that is there gets a new version.
- Save to a file, PDF, Delete.

## What is private

The database has no address of its own. Everything goes through the server, which lets in:

| With | One gets |
|---|---|
| `KEY`, in the address for Claude or in the header of [HTTP](HTTP.md) | Everything |
| The owner's link (`templates_page`), and a passkey once there is one | Everything on the list, links, tables and queries |
| A link of a document | That document, to read, to fill in its settings, or to change |

### The owner's passkey

Server, Protect with a passkey, on the list. A window of the server itself asks the device for a fingerprint, a face or its code. From then on the owner's link alone opens nothing. Signing in lasts 30 days. Someone who is signed in can add passkeys for other devices and sign out everywhere.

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

At most 50,000 rows and 90 columns a table, and 20,000 rows an answer. On the command line, the answer is a file beside the document: `Sales by month.csv`.

## Requests of the list

The address in the owner's link is `/{key}/shelf`, with a key of its own, made from `KEY`. Once there is a passkey, `Authorization: Bearer` with the word from signing in has to come along; without it the answer is 401.

| Request | Gives |
|---|---|
| `GET /{key}/shelf` | `documents`, with name, time and links, and whether it is `locked` |
| `GET`, `PUT`, `DELETE /{key}/shelf/{name}` | The script and the `libraries` it uses, keeps the one in the body, deletes it |
| `DELETE /{key}/shelf` | Signs out everywhere |
| `GET`, `POST`, `DELETE /{key}/links/{name}` | The links, makes one from `may`, `label` and `days`, cancels one by `?id=`, or all |
| `GET /{key}/tables`, `PUT`, `DELETE /{key}/tables/{name}` | The tables, keeps one from CSV, deletes it |
| `GET`, `POST /{key}/queries` | The queries, tries the `sql` in the body |
| `PUT`, `DELETE /{key}/queries/{name}` | Keeps `sql` and `documents`, deletes it |
| `GET /{key}/owner` | The window for the passkey |
