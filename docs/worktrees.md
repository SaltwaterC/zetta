# Git worktrees

`zwt` gives each piece of work its own branch and directory, then merges it back
and cleans up. A stash is never needed, and your main checkout isn't disturbed.

```sh
zwt new feature/api   # create a branch and worktree, and go there
# ...commit your work...
zwt sync              # optional: rebase onto the latest source branch
zwt done              # rebase, merge into the source branch, clean up
```

To throw the work away instead, run `zwt abort`. **It deletes uncommitted files and
unmerged commits**, and leaves the source branch alone.

| Command | Does |
| --- | --- |
| `zwt new NAME` | Creates branch `wt/NAME` from the current branch, in its own directory |
| `zwt status` | Shows the branch, its source and where worktrees go |
| `zwt sync [COMMIT]` | Rebases onto the source branch, or onto a commit on it |
| `zwt done` | Rebases, fast-forwards the source branch, removes the worktree |
| `zwt abort` | Removes the worktree and its branch without merging |
| `zwt config` | Sets up Git globally for this way of working; see below |

`zetta wt` does the same. Changing directory for you needs
[shell integration](shell-integration.md); in scripts, add `--path-only` to print
the path instead.

## Bringing untracked files along

A new worktree has only what Git tracks. Copy the rest from the current one:

```sh
zwt new feature/api --copy .env.local --copy node_modules
```

On Btrfs, XFS with reflinks, APFS and ReFS the copy is instant and takes no extra
space until files change. If anything fails, the new worktree is removed again.

Submodules are initialized for you, at the commits your branch records.

## When there's a conflict

`zwt sync` and `zwt done` stop with the rebase in progress. Fix the files,
`git add` them, and run the same command again.

`zwt done` needs both the worktree and the source checkout to be clean. `zwt sync`
doesn't: it puts your uncommitted changes aside and brings them back. If they no
longer apply after the rebase, resolve those files by hand.

## Where worktrees go

By default, beside the repository in `<repository>-worktrees`. To change it for one
repository:

```sh
git config --local wt.root ../project-worktrees
```

A relative path starts from the main checkout.

## Recommended Git settings

`zwt config` sets these globally, and leaves your other settings alone:

```ini
pull.rebase = true
rebase.autoStash = true
alias.up = pull --rebase --autostash
rerere.enabled = true
rerere.autoupdate = true
```

## From the sidebar

The [project sidebar](usage.md#project-sidebar) does all this without typing:

- **New worktree**, on a project's row, creates one. You can list files to copy.
- Right-click a worktree to **Sync**, **Integrate** (`zwt done`) or **Discard**
  (`zwt abort`) it. The last two ask first.

Worktrees made with plain Git are listed too, but only offer **New Tab**.

## In Zetta

A tab in a worktree is named after it, unless you rename the tab. A worktree
belongs to the same [project](projects.md) as its main checkout, and uses its own
`.zetta/config.json` if it has one.
