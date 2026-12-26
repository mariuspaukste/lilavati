// Draws charts for programs without a browser, such as `lilavati --charts`:
// what to draw comes in, and the drawings go out, both as JSON.
import { load, one } from './charts.js';
let s = '';
for await (const c of process.stdin) s += c;
await load();
process.stdout.write(JSON.stringify(JSON.parse(s).map(one)));
