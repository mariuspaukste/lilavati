# Documents for other programs

The server in `worker/` fills documents over plain HTTP. [`openapi.json`](../web/openapi.json) describes all of it, and the server gives it at `/openapi.json`, so that clients can be generated and tools such as Postman can read it. `tests/api.mjs` holds every answer against that description.

Claude doesn't need this. It uses [MCP](MCP.md), which describes its own tools.

Each request carries the KEY of the server in a header, never in the address:

```sh
curl https://lilavati.example.workers.dev/api/documents/Offer/pdf \
  -H "Authorization: Bearer $KEY" -H "content-type: application/json" \
  -d '{ "payload": { "customer": "Rasa" }, "settings": { "color": "#1d7a66" }, "language": "lt" }' -o offer.pdf
```

| Request | Gives |
|---|---|
| `GET /api/documents` | Names and times |
| `GET /api/documents/{name}` | Settings, and the sample payload whose shape yours should have |
| `PUT /api/documents/{name}` | Saves a script, unless it has a mistake |
| `GET /api/documents/{name}/{pdf, html, lua}` | The document as it is |
| `POST /api/documents/{name}/{pdf, html, lua}` | The document filled with `payload`, `settings` and `language`. The document itself stays as it is |
| `POST /api/documents/{name}/many` | A `.zip` with a PDF for each of `payloads`. `"name": "{id}"` names the files after a field. Those that didn't work are in `mistakes.json` |
| `GET`, `PUT`, `POST /api/documents/{name}/originals` | The PDFs of another system and how close each one is, what may differ, and comparing those that aren't known ([COMPARE.md](COMPARE.md)) |
| `POST`, `DELETE /api/documents/{name}/originals/{original}` | One compared, with all that differs, or deleted |
| `GET`, `PUT /api/documents/{name}/originals/{original}/{pdf, payload}` | The old PDF and the payload it was made from |
| `POST /api/render/{pdf, html, lua}` | The same from a `script` that isn't kept |

Mistakes come as `{ "error": "…", "line": 12 }`: 400 for a body that can't be read, 401 without the key, 404 for what isn't there, 422 if the script can't work with the payload.

Charts of `echarts` are drawn on the server as well, see [CHARTS.md](CHARTS.md). Otherwise there is no browser there. A drawing that needs one, such as an SVG with a mask or an element with JavaScript, shows its still form in the PDF. The page itself puts a picture of it there.
