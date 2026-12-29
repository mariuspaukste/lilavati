// Small things that all parts of the server need to agree on.

/** So many versions are kept of each document, and those that somebody wants to keep. The list of what happened goes back further. */
export const KEEP = 100, LOG = 500;
/** A name as it is kept: without line ends and slashes, 80 letters at most. */
export const clean = n => String(n ?? '').trim().replace(/[\s/\\]+/g, ' ').slice(0, 80);
/** What is before the name of a query among the names of documents. */
export const QUERY = 'query:';
/** Names that a script gives to use("…"), and those of the queries that it asks. */
export const uses = t => [...[...String(t).matchAll(/^[ \t]*use\s*\(?\s*(["'])(.*?)\1/gm)].map(m => m[2]), ...[...String(t).matchAll(/(?<![\p{L}\p{N}_.])query\s*=\s*(["'])(.*?)\1/gu)].map(m => QUERY + m[2])];
/** Bytes as base64. */
export const coded = b => { let s = ''; for (let i = 0; i < b.length; i += 8192) s += String.fromCharCode(...b.subarray(i, i + 8192)); return btoa(s); };
