---
name: discuss-features-first
description: Use at the start of any new quickfiles feature, or any change to how an existing one looks or behaves, before writing or editing code. The user always wants to talk the feature through together first; no implementation until they agree on the approach.
---

# Discuss a feature before building it

When the user brings up a new feature (or a visible change to an existing one), the first step is a conversation, not code. Even when the request sounds clear and the codebase suggests an obvious way to do it, do not start implementing.

## What to do

1. Read the code you need to understand the context (this is fine and expected), but make no edits.
2. Come back with a short proposal: what you understood the goal to be, how you would approach it (UI, where it opens, keys, which components it reuses or adds), and the open questions or alternatives worth choosing between.
3. Wait for the user to answer. Iterate on the design until they say to go ahead.
4. Only then write the code, following what was agreed.

Preparatory steps the user explicitly asked for (pulling a branch, creating one) can be done right away; the pause is before the implementation itself.

## Why

The user has their own idea of how each feature should look and work. Implementing straight away from a one-line request produces something that has to be redone, and skips the part of the work they care about most: designing it together.
