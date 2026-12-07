---
name: release
description: Use when publishing a new version of quickfiles (a release, a version bump, a vX.Y.Z tag), or when asked how releases and the "continuous" build work. Gives the steps, from changing the version on dev to checking the published release.
---

# Publishing a version

Two kinds of release come out of `.github/workflows/build.yml`:

- **`continuous`**: a prerelease rebuilt at every push on `main`. Nothing to do for it.
- **`vX.Y.Z`**: one per version tag pushed on `main`, never changed once published. GitHub marks the highest version as Latest, and the install scripts download that one by default.

The version lives only in `[workspace.package]` of the root `Cargo.toml`; every crate inherits it, and the crates depend on each other by `path` only, without a `version`, so nothing else in the manifests changes. Keep it that way when adding a dependency between crates. The app compares it with the last version run to show the update toast, with a link to the release of that tag, so the tag and `Cargo.toml` must always match.

## Choosing the number

While the version is 0.x: `0.x.Y+1` for fixes only, `0.X+1.0` for new features or anything a user must adapt to (keys, configuration fields, files). Ask the user when it isn't obvious from the changes since the last tag (`git log --oneline $(git describe --tags --abbrev=0 --match 'v*')..dev`).

## Steps

The version changes on `dev`, so that `main` and `dev` end on the same commit and nothing has to be merged back:

```sh
git switch dev && git pull --ff-only
# set version = "X.Y.Z" in [workspace.package] of the root Cargo.toml
# and "quickfiles X.Y.Z" in the .TH line of docs/quickfiles.1, with today's date
cargo check                      # updates Cargo.lock: CI builds with --locked
git commit -am "vX.Y.Z"
git switch main && git pull --ff-only
git merge --ff-only dev
git tag vX.Y.Z
git push origin main dev vX.Y.Z
```

- If `git merge --ff-only dev` stops, `main` has commits `dev` lacks: merge `main` into `dev` first, then run it again.
- Tagging and pushing publish the version for everyone: confirm with the user before `git tag` and `git push`, showing the version and the commits it adds.
- A tag already pushed is never moved or reused: if the release went wrong, fix it and publish the next patch version.

## What CI checks

Before publishing, the release job fails when:

- the tag differs from the version in `Cargo.toml` (`v` + version);
- the tagged commit is not on `main`;
- a release for that tag already exists.

## Checking the result

The repository is public, so the API answers without logging in:

```sh
curl -fsS "https://api.github.com/repos/andreadev-it/quickfiles/actions/runs?per_page=3" \
  | jq -r '.workflow_runs[] | "\(.head_branch) \(.status) \(.conclusion)"'
curl -fsSLI -o /dev/null -w '%{url_effective}\n' https://github.com/andreadev-it/quickfiles/releases/latest
```

The run for the tag must end with `success`, and the second command must print `.../releases/tag/vX.Y.Z`.

## Release notes

CI writes the notes from the changes since the previous tag; don't replace them. The user reviews and edits them by hand, since the app's update toast links to that page: when the tag is pushed, give the user the link to the release, `https://github.com/andreadev-it/quickfiles/releases/tag/vX.Y.Z`, even if CI hasn't published it yet.
