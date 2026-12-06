---
name: commit-messages
description: Use whenever writing a git commit message in quickfiles, including merge commits, amends and squashes, and the message of an annotated tag. Commit messages are always written in English, even when the conversation is in Italian.
---

# Commit messages

Every commit message is in English, whatever language the conversation or the request is in. If the user dictates a message in Italian, translate it rather than copying it.

The style follows the history (`git log --oneline`):

- the subject starts in lowercase and has no final period;
- it says what changed from the user's point of view, and why when that is not obvious, as a sentence rather than a list of touched files: `creating an item is a FileOp too: one way to change files`;
- a colon or a semicolon joins the parts of a longer subject, instead of a body, unless the details really need one;
- names from the code (types, functions, files, keys) go as they are: `rename Job to JobStatus: it describes a job, the clients can't act on it`.

Some older commits are in Italian: they stay as they are, and are not an example to follow.
