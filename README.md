# project-hub

[![CI](https://github.com/ewellinger/project-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/ewellinger/project-hub/actions/workflows/ci.yml)

`hub` makes a lightweight "glue" repository for working across several
repositories at once, carrying the guidance coding agents need to see how
those repositories fit together. It leans on git worktrees so that several
features can be in progress at any given time, and so that an agent working
on one of them references the right state of every repository involved.

A hub is a git repo whose `hub.json` lists the member repos by role; give it a
remote and teammates share it. Each feature gets a hub worktree for its
documents, a branch and worktree in every repo it touches, a tmux session,
and a VS Code workspace. `hub status` compares all of it with what is
actually on disk, and `hub feature finish` takes it down again, keeping every
branch. Those bindings are recorded on this machine under the hub's
`.git/hub/features/<name>.json` and are never committed; `hub.json` and the
documents on feature branches are the only hub state git tracks.

## Why?

This project was inspired by work on a project that spanned several
distinct repositories, which sometimes needed coordinated changes across
them.

For example, suppose a project has these components:

- A UI frontend, where users actually interact with the application.
- An API the frontend calls, which coordinates between the application
  database and a separate AI API. For brevity this is called the
  "Backend-for-Frontend", or BFF.
- The AI/agent/ML API.

Running Claude or Codex inside one of those repos made it over-index on that
component, unless it was explicitly told to look at the larger picture. There
was also the overhead of keeping track of many git worktrees, and of making
sure agents _actually_ referenced the right state of each codebase.

This project was also an excuse to get more experience with Rust and with
building a TUI in [Ratatui](https://ratatui.rs).

## The workflow `hub` assumes

`hub` is built around one way of working, and fits best when yours is close
to it:

- Work is organized as features. A feature touches one or more member
  repos, and several features can be open at once.
- Each repo a feature touches gets its own branch and its own worktree under
  `worktree_dir`. The main clones stay on their base branches.
- The hub gets a worktree per feature too, on a hub branch that holds that
  feature's documents: plans, specs, notes. You and your coding agent work
  from there, so the agent sees the hub's guidance and the [agent
  skill](#agent-skill), and `hub status` points it at every member worktree
  for the feature.
- Each repo's change is reviewed and merged on its own, through a GitLab
  merge request or GitHub pull request; `hub feature review` and
  `hub feature merged` or `hub feature dropped` (an abandoned change) record that
  progress one repo at a time.
- When the feature is done, `hub feature finish` removes its worktrees and
  session and keeps every branch.
- Optionally, each feature gets a tmux session, and an editor workspace
  opens all of its worktrees together.

If your workflow differs a lot, for example you work in one repo at a time,
keep all your work on one long-lived branch, or don't use worktrees, `hub`
will likely get in your way more than it helps.

## What goes in a hub

The hub's `AGENTS.md` and its feature documents are where an agent learns
how the member repos fit together. Keep them to what no single repo can say.

Do put in the hub:

- How the member repos relate: which calls which, the contracts between
  them, and the data that flows across them.
- Ordering: dependencies between changes, which repo merges first, and the
  order to deploy in.
- Per-feature plans and designs that span more than one repo.

Don't put in the hub:

- Guidance or context that already lives in a member repo, such as its own
  `CLAUDE.md`, `AGENTS.md`, or README. The agent reads those when it works in
  that repo, and a copy in the hub drifts out of date.

Feature documents live on the feature's hub branch and reach `main` only
when someone merges them (see [Pull and base updates](#pull-and-base-updates)).
Those merges stay conflict-free when each feature owns one folder, say
`docs/features/<feature>/`, and a hub branch adds documents there and edits
nothing outside it. Documents shared across features, such as `hub.json`,
the README, and `AGENTS.md`, change on `main` or in a docs-only feature
started for that purpose. Put that layout and when to merge (after a review
round, when the last role is merged, before `finish`) in the hub's
`AGENTS.md`; the agent skill carries the merge procedure itself.

## Install

From crates.io, with a Rust toolchain of 1.88 or newer:

```bash
cargo install project-hub
```

Add `--locked` to build with the exact dependency versions a release was
tested with.

Prebuilt binaries for macOS (Apple silicon and Intel) and Linux (x86_64)
are attached to every [GitHub release](https://github.com/ewellinger/project-hub/releases).
The installer script puts `hub` in `~/.cargo/bin`:

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/ewellinger/project-hub/releases/latest/download/project-hub-installer.sh | sh
```

From a clone: `cargo install --path .`.

### Requirements

- `git` 2.31 or newer on `PATH`.
- `tmux`, optional: see [Without tmux](#without-tmux).
- An editor launcher for `hub open` and the dashboard's `o`: `code` (VS Code)
  unless the config file names another.
- `glab` or `gh`, authenticated for the host, for `hub feature start-review`
  and for the review state `hub status` reads; when it is missing, `status`
  warns and carries on.

### Configuration

`hub` needs to know where main clones and worktrees live. Set both once:

```bash
hub config set project_home ~/workspace
hub config set worktree_dir ~/workspace/worktrees
```

This writes `~/.config/hub/config.toml` (`$XDG_CONFIG_HOME/hub/config.toml`
when that variable is set; the path is the same on macOS and Linux), which
you can also edit by hand:

```toml
project_home = "~/workspace"           # main clones live at <project_home>/<clone>
worktree_dir = "~/workspace/worktrees" # worktrees live at <worktree_dir>/<clone>/<name>
editor = "code"                        # optional: the command `hub open` runs
tmux = false                           # optional: skip tmux sessions (default: on when tmux is on PATH)
```

Both directories must already exist, and a leading `~` in the file is your
home directory. `editor` is split on whitespace and run without a shell, so
arguments work (`"code --new-window"`) but quoting and `$VAR` do not. The
environment variables `PROJECT_HOME` and `GIT_WORKTREE_DIR`, when set and
non-empty, override the file's two paths. With neither source, every command
exits with the file's path and the example above.

`hub config` lists every key with its effective value and where it comes
from (the variable, the file, or the default), and `--json` gives the same
for scripts. `hub config set KEY VALUE` checks the value the way every
command does (directories must exist, `tmux` is `true` or `false`) before
writing, keeps comments and other keys, and refuses unknown keys; `hub
config unset KEY` removes one.

### Without tmux

With `tmux = false` in `config.toml`, or when `tmux` is not on `PATH`,
`hub` still creates every worktree, workspace file, and feature record but
no session: `feature start`, `start-review`, and `add` print `tmux is off;
no session created`, `finish`, `merged`, and `dropped` skip their session
steps, `status` and the dashboard leave out the attach hints, and `hub
tmux` refuses. Open the feature with `hub open` or `cd` into the paths `hub
status` lists. Setting `tmux = true` with no `tmux` installed prints one
warning and carries on without sessions.

With tmux on, a session `hub` creates starts `hub` in its `hub` window, so
the feature view is waiting when you attach; quitting it leaves a shell.

## Quick start

The member repos are already cloned as `acme-api`, `acme-web`, and `acme-bff`
under `~/workspace`; `hub init` makes the new directory a git repo:

```bash
mkdir ~/workspace/acme && cd ~/workspace/acme
hub init --checkout-template 'acme-{feature_snake}'
hub repo add api acme-api --description 'API service'
hub repo add ui acme-web --branch-template 'jdoe/{feature}'
hub feature start suspense --repo ui --repo api:feature/acme-suspense
tmux attach -t acme-suspense
hub repo add bff acme-bff --description 'BFF service'
hub feature add bff --branch feature/acme-suspense
hub feature review api https://gitlab.example/merge_requests/412
hub feature merged api
hub feature finish
```

`--checkout-template` names each feature's hub worktree and tmux session; it
takes `{feature}`, `{feature_snake}` (dashes become underscores), and
`{hub}`. `hub tmux` from the main hub renders it with `main` as the feature
to name the base checkouts' session, so `feature start` refuses that
checkout name. Feature, checkout and hub names take letters, digits, `_`, `-` and
`.` (no `..`, trailing `.` or `.lock` suffix); tmux cannot hold a `.` in a
session name, so the session uses `_` in its place. A role's `--branch-template` names the branch `feature start`
creates in that repo, with `{feature}` substituted; it defaults to
`{feature}`, and `ROLE:BRANCH` overrides it for one feature.

## Commands

| Command | What it does |
|---|---|
| `hub init [--name N] [--checkout-template T] [--force]` | Turn the current directory into a hub; `--force` refreshes an existing hub's init-owned files |
| `hub repo add ROLE CLONE [--base B] [--branch-template T] [--description D] [--setup P]` | Register `<project_home>/CLONE` under a role; `--setup` names a script run in each new worktree (see [Setup scripts](#setup-scripts)) |
| `hub repo set ROLE [--clone C] [--base B] [--branch-template T] [--description D] [--setup P]` | Change a role's fields in place, keeping its position; `--setup ""` clears the script |
| `hub repo rename OLD NEW [--records-only [--clone C]]` | Rename a role in `hub.json` and this machine's feature records |
| `hub repo remove ROLE` / `hub repo list [--json]` | Unregister / show the member repos |
| `hub feature start NAME [--checkout C] [--repo ROLE[:BRANCH]]... [--freeze ROLE]... [--no-setup]` | Hub branch + worktree, one change per `--repo`, one frozen reference worktree per `--freeze` (local base tip), tmux session, then each new worktree's setup script; prompts for roles, roles to freeze, and branches in a terminal |
| `hub feature start-review URL [--name N] [--checkout C] [--no-setup]` | Review feature for the one role whose remote the GitLab MR or GitHub PR URL names: its real source branch at the verified head, base = the MR's target, stage `review`, workspace and session; refuses forks, closed reviews, and occupied branches |
| `hub feature add [ROLE] [--branch B] [--from REF \| --from-latest] [--base B] [--worktree W] [--no-setup]` | Bring one more role into the feature, then run its setup script; prompts for the role and branch in a terminal. On a frozen role a new branch starts from the pin unless `--from-latest` |
| `hub feature setup [ROLE]` | Run the role's setup script again in its worktree, or every hub-created worktree's when no role is given; exit 1 when one fails |
| `hub feature set-base ROLE BRANCH` | Record the branch the role's open change merges into; the member branch and its git upstream are untouched |
| `hub feature freeze ROLE [--at REF]` | Pin a role to the tip of its local base (or `REF`, a commit on it): a role outside the feature gets a detached reference worktree, an open change is pinned at its merge base and measured against the pin |
| `hub feature unfreeze ROLE [--force]` | Release the pin and remove the reference worktree |
| `hub feature refreeze ROLE` | Move the pin, and the reference worktree, to the local base's current tip |
| `hub feature review ROLE [URL]` | Record that the role's change is in review |
| `hub feature viewed ROLE` | Mark the role's review as viewed: record its head and comment count, and flag it as `pushed` or `N replies` when they grow |
| `hub feature merged ROLE [--force]` | Close the change: remove its worktree, keep the branch |
| `hub feature dropped ROLE [--force]` | Close the change as abandoned: remove its worktree, keep the branch |
| `hub feature finish [--force]` | Remove every worktree and the session; keep every branch. Refuses while a role is `working` or `review` unless `--force`, which also removes dirty worktrees |
| `hub feature remove NAME` | Free a finished feature's name for reuse: delete its local member branches (each marked merged or dropped, or contained in its base, and gone from origin), its hub branch (nothing beyond `main`), and its record; any refusal changes nothing |
| `hub feature highlight [--off]` | Mark the feature as one of your own, for example to tell it from features that only review other people's work; `--off` removes the mark. The mark is local to this machine |
| `hub feature list [--all] [--highlighted] [--refresh] [--json]` | Open features with the stage of each role, a review word after a role in review (`api:review(ci failed)`), and frozen roles as `ROLE:frozen`; `--all` includes finished ones; `--highlighted` keeps only features marked with `feature highlight`, which show as `NAME *`; `--refresh` reads review state from the forge for every open feature first |
| `hub status [--feature N] [--base] [--json] [--no-fetch]` | Compare feature state, or base checkouts from any hub worktree, with reality; `--no-fetch` skips the git fetches; merged or dropped roles and finished features list under `Completed`; a feature's merge and pull requests list in a review section; exit 30 on structural drift |
| `hub pull [--feature N] [--base]` | Fast-forward each role's checkout to its copy on origin: the base checkouts from the main hub, the feature's open changes from a feature worktree; a checkout that cannot simply move forward is reported and left alone |
| `hub config [--json]` / `hub config set KEY VALUE` / `hub config unset KEY` | Show each config key with its value and source / validate and write a key / remove it; works outside a hub |
| `hub tmux` / `hub open` / `hub sync` | Repair the session / open the workspace / regenerate it; from the main hub, `tmux` and `open` use all base checkouts |

Feature commands infer the feature from the hub worktree you are in, or take
`--feature NAME`. From the main hub without `--feature`, `hub open` opens a
workspace containing every base checkout, and `hub status` reports their
configured branch, path, cleanliness, and ahead/behind state.

Exit codes: `0` ok, `1` usage or precondition error (nothing changed), `2`
bad arguments, `20` dirty worktree, `21` worktree in use, `30` drift.

## How it works

### One open change per role

A feature holds at most one open change per role: one branch, in one
worktree. To work on another branch of the same repo, first close the open
change with `hub feature merged ROLE` (or `hub feature dropped ROLE`), then run
`hub feature add ROLE --branch OTHER`. Until then, `feature add` refuses
with `role 'ROLE' already has an open change on branch '...'`.

This is deliberate. Within a feature, a role always resolves to exactly
one checkout: the feature's open change while it is working or in review,
and the base checkout otherwise. The commands that name a role (`review`,
`merged`, `dropped`, `set-base`), the rows of `status` and `pull`, the workspace file,
the tmux window named after the role, and an agent reading the hub all rely
on that answer being unambiguous. With two open branches of the same repo,
each of them would first have to ask which one you meant. Work that needs
two branches of one repo at the same time belongs in two features.

### Bases

Each change records the branch it merges into: the role's base from
`hub.json` unless `feature add --base` or `feature set-base` names another
one, such as a long-lived integration branch. `set-base` changes only the
feature record and re-derives `base_sha` as the merge base of the branch and
the new base; it never checks out, rebases, or edits git's upstream, and
git's upstream never changes the recorded base. Merge hints target the
recorded base.

### Frozen bases

A busy base branch keeps moving while a feature is in progress. Freezing a
role pins it, for one feature, to a single commit of its base: `hub feature
freeze ROLE` checks the tip of the local base branch (the main clone's, so
run `hub pull --base` first for the latest) out, detached, in a reference
worktree named `<feature>-frozen`. The feature's workspace and tmux session
include it, so you and your agent read that repo at a fixed state instead of
whatever the main clone is on.

`hub feature add ROLE` on a frozen role turns the reference worktree into
a change: a new branch starts at the pin and keeps it, `--from-latest`
starts from `origin/<base>` and drops the pin (an explicit `--from REF`
drops it too), and an existing branch given with `--branch` keeps a pin at
its merge base with the local base. In a terminal, `add` asks which start
you want for a new branch, also one named with `--branch`, unless `--from`
or `--from-latest` is given; an existing branch never asks. `--from` with
an existing branch is refused on a frozen role, since it would drop the
pin. A change that keeps the pin must merge into the pin's base: if
`--base`, or a base changed in `hub.json` since the freeze, says otherwise,
pass `--from-latest`. `hub repo set ROLE --base` refuses while an open
feature has the role frozen, either kind; unfreeze it first. The reference worktree is removed once the change is
recorded. A dirty one, or one moved off its pin, stops `add` before
anything is created; if a process still runs in it, `add` undoes the new
branch and worktree and stops with exit 21. Like `unfreeze`, `add` re-points
the role's tmux window, which restarts that window's pane.

`hub status` lists the role with stage `frozen`, `frozen @<sha>`, and how
many commits the local base has gained since the pin (`master +3 since
pin`); `--json` carries `frozen_sha` and `base_moved`. A reference worktree
moved off its pin is drift (`off-pin`, exit 30). `hub pull` leaves frozen
worktrees alone. `hub feature refreeze ROLE` moves the pin to the base's
current local tip when you decide to take those commits in; `hub feature
unfreeze ROLE` removes the worktree and the feature reads the main clone
again. `finish` removes frozen worktrees with everything else. Commits made
on a reference worktree's detached HEAD are on no branch, so `refreeze`
refuses to move it and `unfreeze` and `finish` refuse to remove it without
`--force`; save the work with `git -C <path> branch <name>` first.

An open change can be pinned too: `hub feature freeze ROLE` on a role in
the feature pins the merge base of its branch and the local base, with no
extra worktree. `status` then measures the branch against the pin
(`base_behind` counts commits on the pin the branch lacks, shown as
`behind pin <sha> by <n>`, or `frozen @<sha>` while it is 0) and shows how
far the local base has moved since (`<base> +N since pin`). `refreeze` moves the pin to the local
base tip and reports the new lag; it never merges. `unfreeze` goes back to
comparing against `origin/<base>`, and `merged` drops the pin with the
change. `set-base` refuses a pinned change: unfreeze first, set the base,
and freeze again if you still want a pin.

To freeze roles from the start, pass `--freeze ROLE` (repeatable) to `hub
feature start`; each pins its local base tip exactly as `freeze` does. A role
is either worked on or frozen, so naming it in both `--repo` and `--freeze`
is an error (exit 1). If anything fails before the feature record is
written, the frozen worktrees are removed along with everything else.

### Status

`hub status` fetches each repo and compares the feature branch with
`origin/<base>`, showing `behind base <branch> by <n>` in yellow when the
base has commits the branch lacks. A pinned change (see Frozen bases) is
compared with its pin instead and shows `behind pin <sha> by <n>`. A `BASE` column appears only when some
change merges into a branch other than its role's base, so a feature on
default bases keeps the compact table. `--json` carries it as `base`,
`custom_base`, and `base_behind` (counted against the pin for a pinned
change, whose row also carries `frozen_sha`) next to `ahead`/`behind` against the
branch's own origin copy, and reports `review_url` on every row. The feature's
hub row measures its hub branch against the main clone's `main` and adds
`base_ahead`, the commits not yet merged back (`null` on every other row).

Dirtiness and base lag are operational state, reported but never failing
the command. Missing or unregistered checkouts and wrong branches are
structural drift and exit 30. A merged or dropped role, or every row of a finished
feature, has no worktree by design, so `status` lists it in a separate
`Completed` table with role, branch, and stage rather than as missing. Paths
under your home directory print as `~/…`; `--json` keeps them absolute.

`hub status --no-fetch` skips every `git fetch`, in the member clones and in
the hub, for callers that poll, such as a dashboard reading `rows[].review`.
`ahead`/`behind`, `base_behind`, and the `merged into <base>` and `gone from
origin` hints then reflect whatever was fetched last. Review state is still
read from the forge, so `review` and the `merged on GitLab` / `GitHub` hint
stay current. `--json` carries a top-level `fetched` (`false` with the flag,
`true` otherwise), and the table ends with `note: no fetch ran; counts and
hints use the last fetched refs`.

For a feature with a role in review and a recorded `review_url`, `status`
also reads each merge or pull request from the forge, through `glab api` or
`gh api`, and prints a review section under the role table:

```
REVIEW  REQUEST  STATUS  APPROVED  PIPELINE  THREADS  CONFLICTS
api     !412     open    no        failed    2 open   no
web     #31      open    yes       passed    0 open   yes

review state read 4m ago
```

REQUEST is `!N` for a GitLab merge request and `#N` for a GitHub pull
request. STATUS is `open`, `draft`, `merged`, or `closed`. APPROVED is `yes`
when the approval requirement is met, `changes` when a reviewer requested
changes (GitHub), and `no` otherwise. PIPELINE is `passed`, `failed`,
`running`, or `none`, for the request's latest commit. THREADS counts
unresolved review threads in the first 100 the forge returns, with a `+`
(`100+ open`) when there may be more. CONFLICTS is `yes` or `no`. A field
the forge does not supply shows `?`; for a merged or closed request,
APPROVED, THREADS, and CONFLICTS show `-`. The age line gives the oldest
read shown. A merged request puts
`merged on GitLab; run hub feature merged ROLE` (or `GitHub`) in STATE, and
a closed one `closed on GitLab without merging; run hub feature dropped ROLE`
(or `GitHub`); either replaces git's hint
for that row.

`hub` remembers the last read per role, so a failed read (no `glab` or `gh`,
no login, no network) is a warning and the remembered row still shows. A
feature with no role in review prints no section, and `status --base` never
reads the forge. `--json` carries the state as `review` on each row (`null`
when there is none). `hub feature list` shows one word from the remembered
state after the stage of a role in review: the first of `merged`, `closed`,
`conflicts`, `ci failed`, `N threads`, `changes`, `ci running`, `approved`,
`draft` that applies; `--json` carries it as `roles[].review`. `hub feature
list --refresh` reads the forge for every open feature first.

`hub feature viewed ROLE` (TUI `V`) says "I have done my part; the ball is
with the other side": it reads the request once more and records its head
commit and comment count beside the remembered state. Every later read
compares against that mark. A new head gives the word `pushed`; a higher
comment count gives `N replies`. Both sit after `merged` and `closed` and
before every other word, in cyan, so the reviews that need you stand out in
the list. `hub status` and the TUI show the same thing as a hint in STATE,
`pushed since viewed` or `N replies since viewed`; the merged and closed
hints and git's own hints come first, since closing the change outranks
looking again. In the TUI, a marked review where nothing has moved shows
its role name dimmed, in the features pane and in the role table, so the
reviews you have already handled recede. A review that was never marked is
never flagged, and a new mark replaces the old one; there is no undo.
`--json` carries `head`, `comments` and `viewed` (`null` until marked) in
each row's `review`. A mark is taken only from a fresh read: when the forge
cannot be reached the command fails and records nothing.

### Pull and base updates

`hub pull` acts on the `+a/-b` column: from the main hub it fast-forwards
each role's base checkout to `origin/<base>`, and from a feature worktree, or
with `--feature`, each open change to `origin/<branch>`. Repos are fetched
and moved concurrently, and the lines come back in manifest order. A
checkout that is missing, on another branch, dirty, or diverged from origin
(local commits and new commits on origin) is reported and left exactly as it
was; one that is only ahead is reported as up to date. Nothing is merged,
rebased, or stashed, the hub's own clone is not pulled, and the feature
records are untouched.

`hub pull` never brings `origin/<base>` into a feature branch, and `status`
only measures that lag. Updating a feature from its bases is a job for the
[agent skill](#agent-skill): asked to, the agent merges `origin/<base>` into
each open change in turn, runs that repository's checks, and reruns
`status` until every selected role shows zero lag. The merge is local:
nothing is pushed, and the recorded base, stage, and worktree are unchanged.
`ahead` normally grows after such a merge.

Getting a feature's documents from its hub branch onto `main` is likewise a
job for the agent skill: asked to, the agent merges the hub branch into the
main clone's `main` with a merge commit, resolving conflicts by hand, and
pushes nothing. No hub command does this, and `finish` does not need it (it
prints a note with the count and keeps the branch), but `feature remove`
refuses a hub branch with commits beyond `main` until it has happened. The
feature's hub row in `status` shows the gap as `docs not on main: <n>`
(`base_ahead` in `--json`) and `main` moving on as `behind base main by <n>`.

### Reviewing a merge or pull request

`hub feature start-review URL` turns a merge or pull request into a feature
of its own. The URL is matched against the `remote` of every registered
role (HTTPS, `ssh://`, and `git@host:path` forms all reduce to host and
path); exactly one must match. The review is read through `glab api` or `gh
api`, so that CLI must be installed and logged in for the host; hub stores no
tokens. The role's source branch is checked out at the head the provider
reports, in a hub-owned worktree, and the change records the MR's target as
its base and the canonical URL as `review_url`. A local copy of the source
branch is reused when it is at that head, fast-forwarded when it is behind,
and refused when it is ahead, diverged, or checked out anywhere, including
the main clone; nothing is ever reset. Existing feature records (finished
ones too), hub branches, and sessions are collisions, not adoptions: pass
`--name` or `--checkout`. Everything created before the record write is
rolled back if a later step fails, with conditional ref updates so a branch
another process moved meanwhile is left alone. Finishing the feature works
as for any other and needs no provider access.

### Existing work and failures

Existing work is adopted, not refused: a branch already on origin, checked
out in the main clone, or checked out in a review worktree under
`<worktree_dir>` is bound as-is. The hub only creates what does not exist,
and rolls back exactly that if anything up to the record write fails. After
the write, a failed workspace or tmux step is printed as a `warning:` with
the command that retries it (`hub sync`, `hub tmux`).

`feature merged`, `feature dropped`, and `feature finish` refuse to remove
a dirty worktree without `--force`, and refuse (exit 21) while a process
has its working directory inside a worktree they are about to remove: a dev
server or test watcher recreating files mid-delete leaves an unregistered
directory behind. These commands re-point or kill the feature's own tmux
windows first, so only processes started elsewhere trip the check. Should
git unregister a worktree and still fail to delete its directory, the role
or feature is recorded as closed anyway and a `warning:` names the leftover
directory to inspect and delete by hand. Finished features are history:
only `feature list --all`, `status`, and `feature merged`/`feature dropped`
(which then change only the record) accept them.

### Setup scripts

A fresh worktree often needs a step before it is usable: `uv sync` for a
`.venv`, `npm ci` for `node_modules`. Give the role a script and hub runs it
in every worktree it creates for that role:

```bash
hub repo set api --setup scripts/setup-api.sh
```

The path is relative to the hub repo (so the script ships with `hub.json`
and the whole team gets it on pull) and is resolved against the hub's main
clone. It must stay inside the repo: absolute paths and `..` are refused.
Hub executes the file directly, so it needs a shebang and the executable
bit. It runs with the new worktree as its working directory, stdin closed,
and these variables set:

| Variable | Value |
|---|---|
| `HUB_ROLE` | the role |
| `HUB_FEATURE` | the feature |
| `HUB_BRANCH` | the branch checked out in the worktree |
| `HUB_WORKTREE` | the worktree (also the working directory) |
| `HUB_BASE` | the role's base checkout, the main clone |
| `HUB_ROOT` | the hub's main clone |

`feature start`, `feature add`, and `feature start-review` run it after the
feature record is written and the hub lock is released, one role at a time
in manifest order, so a slow install never blocks another terminal's hub
command and never rolls a feature back. Only worktrees hub created run it:
an adopted worktree, a branch used in place in the main clone, and a frozen
reference checkout do not. `--no-setup` skips it.

Each run prints `Running setup for <role>: <script>` first, then one result
line. Output goes to `.git/hub/setup/<feature>/<role>.log` in the hub's
main clone; on failure the last 20 lines follow the result line. A failed
or missing script is reported, never fatal: the command's exit code is
unchanged, and `hub feature setup [ROLE]` runs it again later (that command
alone exits 1 when a script fails). The dashboard shows the same rows in
the popup that follows a start or add, updating as each script finishes,
and refuses to quit while one is running.

### Hub files

`hub init` writes an `AGENTS.md` unless the directory already has one or a
`CLAUDE.md`, and merges `.gitignore`. After
upgrading `hub`, `hub init --force` in an existing hub brings the
init-owned files up to date: it merges the current ignore lines into
`.gitignore`, removes files they now match from the index (they stay on
disk), and commits the result as `hub: refresh init files`; `hub.json` and
the instructions file are never modified. Generated workspace files remain local:
every workspace write adds its exact filename to Git's local exclude file.

Feature records are plain JSON under `.git/hub/features/` in the hub's main
clone, and setup script logs under `.git/hub/setup/`; every hub worktree
reads the same files, so `hub feature list` and `hub status` agree
everywhere. `hub feature list --json` and `hub status
--json` are the supported way to read them.

### Sharing a hub

Sharing a hub is ordinary git. Push it, and a teammate clones it, writes
their own [`config.toml`](#configuration), and clones each member repo under
their `project_home` with the directory name `hub.json` records as its
`clone`. `hub feature start` then fetches the hub's origin and adopts a hub
branch a teammate already pushed, the same way it adopts member branches
that exist on origin. Nothing pushes or pulls on its own: `repo add`,
`remove`, `set`, and `rename` commit `hub.json` on `main`, and everyone
pulls `main` themselves. `hub status` shows each hub row's ahead/behind
against its origin copy, so a pushed `hub.json` change appears as `behind`
until you pull. `hub repo add` records the remote URL as git has it
configured (`remote.origin.url`), not a `url.<base>.insteadOf` rewrite.

Feature records are per machine, so a `hub repo rename` pulled from the
hub's remote leaves other machines' records on the old name. Run
`hub repo rename OLD NEW --records-only` on each of them. The same flag
with `--clone C` repairs records left by an earlier remove and re-add,
renaming only the changes recorded with clone `C`. NEW must already be
registered in `hub.json`. It refuses when OLD and NEW are the same, or when
the rewrite would leave a feature with two unmerged changes for one role.
When catching up a sequence of renames (a swap, say), run them in the order
they were made; running them out of order mixes histories, which `--clone`
repairs.

## Dashboard

`hub` with no subcommand, in a terminal, opens the dashboard: the base
checkouts and every open feature on the left, the live status of the
selected row on the right. Frozen roles are listed under their feature in
dim italics, marked `frozen`: they are read-only references, not members.
Status runs in the background when you move the
selection or press `r`, showing the last result until the new one lands.
Review state (see [Status](#status)) is read from the forge on `r`, on
entering a feature, and on `R` for every open feature; moving the selection
shows the remembered state and never reads the forge. The features list
shows the same word as `hub feature list` next to each role in review.
Finished features are hidden until `a` shows them. Run from a feature's hub
worktree, `hub` opens that feature's view directly; `Esc` returns to the
dashboard with that feature selected.

| Key | Action |
|---|---|
| `↑` `↓` `j` `k` | select a row |
| `Enter` | open the selected feature's view |
| `n` | start a new feature: name, roles, a branch per role, summary, then `feature start` |
| `a` | show or hide finished features |
| `h` | highlight the selected feature (a `★` before its name), or remove its highlight |
| `H` | show only highlighted features, or all of them |
| `r` | reload the feature list and refresh the selected row, with its review state |
| `R` | read review state for every open feature |
| `o` | open the selected row's workspace in the editor (base workspace on the base row) |
| `p` | `hub pull` for the selected row: the base checkouts, or the feature's open roles; each role's outcome is shown when it finishes |
| `x` | `hub feature remove` for the selected finished feature, after a confirmation listing the branches it deletes |
| `?` | list every key; `?`, `Esc`, or `q` closes the list |
| `q` `Esc` | quit; refused with `busy: <action>…; Ctrl-C quits anyway` while an action runs |
| `Ctrl-C` | quit at once, even mid-action: the worker is killed with the process |

`Enter` is refused on `base` and on a finished feature, with the reason in
the footer; `Ctrl-C` quits from either screen.

The feature view shows one feature's roles with their branch, stage, and
state, plus warnings, the selected role's review URL, and the attach command.
Open roles and frozen roles are listed above merged ones, and the branch
column is never truncated. A frozen role shows stage `frozen`, its base as the
branch, and `frozen @<sha>` with how many commits the local base gained since
the pin (`main +3 since pin`); a pinned open change shows the same marker in
its state.
Frozen rows are dim italic; with the cursor on one, the view says it is a
read-only reference checkout. A pinned open change is still a member and is
styled like one.
The footer shows the frequent keys, and `u` and `Z` with the cursor on a
frozen role or pinned change; `?` lists them all.
Its keys call the same commands the CLI has, under the hub lock (`V` without
it, as `hub feature viewed` does), and show the command's output when it
finishes; a failure shows the error and changes nothing.

| Key | Action |
|---|---|
| `↑` `↓` `j` `k` | select a role |
| `c` | copy the role's branch name (a frozen role's pinned commit), worktree path, or review URL to the OS clipboard; only what exists is offered |
| `v` | `feature review` for the role, with an optional URL |
| `V` | `feature viewed` for the role in review under the cursor |
| `m` | `feature merged` for the role, after a preview of the worktree it removes; `F` in the preview forces |
| `d` | `feature dropped` for the role, the same preview and `F` as `m` |
| `b` | `feature set-base` for the role |
| `+` | `feature add`: pick a role, then a branch; for a new branch of a frozen role, then whether it starts from the frozen commit (keeping the pin) or from `origin/<base>` (dropping it). An existing branch keeps the pin without asking |
| `z` | `feature freeze`: pick any role that is not frozen yet, with the role under the cursor preselected. A role with an open change has it pinned; any other role, including one not in the feature, gets a reference checkout at its local base tip |
| `u` | `feature unfreeze` for the frozen role or pinned change under the cursor. A reference worktree is previewed first, with a warning when it is dirty or off its pin; `F` in the preview forces. A pinned open change is unpinned at once |
| `Z` | `feature refreeze` for the frozen role or pinned change under the cursor: move its pin to the base's current local tip. An off-pin reference worktree is refused, and a dirty one is refused when the pin would move; the error is shown |
| `f` | `feature finish`, after a preview of every worktree it removes and a warning for roles still open (`! still open: api (review), web (working); record them with m or d, or F finishes anyway`); `F` forces |
| `o` | open the feature's workspace |
| `p` | `hub pull` for the feature: fast-forward every open role |
| `r` | refresh, with review state |
| `?` | list every key |
| `Esc` `q` | back to the dashboard |

Pickers offer the same rows the CLI prompts do: the default branch first,
marked `new` when it does not exist, then branches git already knows in that
clone, then a free-text row. `Esc` in any prompt cancels the whole action
with nothing changed. One action runs at a time; the footer shows it.

`finish` cannot run from inside the feature's own tmux session, because
killing the session would kill the dashboard; the preview says so and points
at the CLI command to run from another terminal. The dashboard never attaches
to tmux; the attach command is shown in the status pane. Without a terminal,
bare `hub` reports a missing subcommand on stderr and exits 2.

The manifest is read once at startup; restart the dashboard after `hub repo
add`, `remove`, `set`, or `rename`.

## Interactive use

When stdin and stderr are both a terminal, `feature start` and `feature add`
prompt for whatever you left out: the roles (`start` with no `--repo`, or
`add` with no role), then for `start` with no `--repo` which of the remaining
roles to freeze (none by default, added to any `--freeze` roles), and then a
branch per role. The roles prompt leaves out `--freeze` roles. The branch
prompt lists the
default first (marked `new` when it does not exist yet), then branches git
already knows in that clone, each showing whether it is local, on origin, or
checked out in a worktree the hub can adopt, and finally a free-text row.
Enter on the first row is exactly what the flags would have done. Esc or
Ctrl-C exits 1 with nothing changed; prompts finish before the hub lock is
taken. Without a terminal nothing prompts: `start` with no `--repo` is a
docs-only start and `add` needs its role. In a terminal, for a new branch
on a frozen role, including one given with `--branch`, `add` then asks whether to start
from the frozen commit or from the latest base; `--from` or `--from-latest`
answers it up front, and an existing branch is never asked about.

## Agent skill

`skills/hub/SKILL.md` teaches Claude Code and Codex to drive this binary;
`skills/hub/setup-scripts.md`, which it links, covers writing a setup
script. The binary embeds both at build time and writes them into every hub
worktree under `.claude/skills/hub/` and `.agents/skills/hub/` on every
command, so each hub always carries the copy that matches the installed
`hub`. The files are generated: `hub init` adds them to the hub's `.gitignore`,
every command also adds them to Git's local exclude file, and a copy that is
missing or edited is rewritten by the next command. A failed write is a
`warning:` and never fails the command. Nothing is installed at user scope.

## Development

See [CONTRIBUTING.md](CONTRIBUTING.md) for the toolchain, the checks CI runs,
how the fake `tmux`/`code` in `tests/fake-bin` work, and the release
procedure. Releases are listed in [CHANGELOG.md](CHANGELOG.md).

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

## AI disclosure

AI coding agents helped build this project, with the author directing and
reviewing the work.

## License

[MIT](LICENSE).
