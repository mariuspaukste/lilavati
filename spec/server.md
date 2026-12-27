# server

The way in from outside: addresses, the list, HTTP for programs, and what runs at night. docs/HTTP.md and `openapi.json` describe it.

Files: worker/{index,shelf,api}.js
Uses: backup, base, charts, compare, documents, doors, store, tables

## Rules

- **server.described** Every answer has the status and shape that the OpenAPI description tells, and every operation there was tried.
- **server.key** Without the key programs get nothing.
- **server.whole** Every file that the server asks for is there when it is put together.

## Why so, and what is weak

Local tests play Cloudflare with SQLite of Node. Its limits of time and memory are not played.
