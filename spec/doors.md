# doors

Who gets in: the passkey of the owner, and links for others.

Files: worker/{owner,links}.js
Uses: nothing

## Rules

- **doors.passkey** Once there is a passkey, the list opens only for who signed in with it. The owner’s link alone doesn’t do any more.
- **doors.forged** A passkey of nobody, an old question and a changed answer don’t get in.
- **doors.links** A link opens one document, for what it was given, and ends or is cancelled without the others.
- **doors.apart** The key of a document opens nothing of the owner’s.

## Why so, and what is weak

Links are secrets in an address. Who gets one can pass it on. The passkey is tied to the address of the server and doesn’t move with it.
