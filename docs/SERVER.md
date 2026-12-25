# A server of one's own

The page works without a server. With one, on Cloudflare's free plan, documents are also kept online: Claude writes them through MCP, programs fill them over [HTTP](HTTP.md), and several people change one at the same time.

## Where things are kept

| | In the browser | On the server |
|---|---|---|
| What | Templates on the list, with six earlier versions of each | Documents, with their earlier versions |
| In | IndexedDB | The SQL database (SQLite) of the Durable Object `SpaceObject`, in the table `kept` |
| Seen by | Only this browser | Everyone who has a link |

The Durable Object has the database inside of it, so nothing has to be set up, and what is written is seen by all who have a document open. Cloudflare's other SQL database, D1, is made for many Workers that read the same tables. It would be the place for data that reports ask for with SQL, not for the documents.

## The documents on the list of templates

The tool `documents` gives `templates_page`: a link with `#shelf=` that puts all documents of the server on the list in the page. It asks first, and names the server. Then:

- Open together: the live document, the same that Claude sees.
- Copy to this browser: a template of one's own. The server keeps its document.
- Put on my server, in the menu of a template: under its name. One that is there gets a new version.
- Save to a file, PDF, Delete.

This link opens, changes and deletes everything on the server. It is for the owner. The links of a single document do only what they say.

## Requests of the list

The address in the link is `/{key}/shelf`, with a key of its own, made from `KEY`.

| Request | Gives |
|---|---|
| `GET /{key}/shelf` | Name, time and links of each document |
| `GET /{key}/shelf/{name}` | `script`, and the `libraries` it uses |
| `PUT /{key}/shelf/{name}` | Keeps the script in the body |
| `DELETE /{key}/shelf/{name}` | Deletes it |
