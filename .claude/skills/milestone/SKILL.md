---
name: milestone
description: 'Build the next milestone of ROADMAP.md, or a named one, from the check of the working tree to the report: one agent builds it with the spec process, you review it, the maintainer decides about the push. Use it when the user says "continue on the roadmap", "start M30" or "next milestone". Do not use it to change what the roadmap plans, for a small fix, or for a release.'
---

# Build a milestone

One milestone at a time, built by one agent and reviewed by you. The agent's report is a claim;
what you have checked yourself is a result. Say which is which.

`CLAUDE.md` and `.specify/memory/constitution.md` are binding and are not repeated here.

## 1. Look before starting

- `git status -sb`: the tree is clean, and you know what is not pushed yet. Changes that are not
  yours: ask.
- Read the milestone's section in `ROADMAP.md`. Without a number from the user it is the first one.
  A question that only the maintainer can answer is asked now, not halfway.
- `df -h .`, `free -g`, `uptime`: this is usually somebody's desktop. If something heavy runs, say
  so; wait if it is a measurement.
- Read the end of the report on the last milestone, if you have it: it says what helps or hinders
  this one.

## 2. Write the brief and start the agent

Fill in [brief.md](brief.md) and start **one** agent in the background, with the model that the user
wants (Sonnet unless they said otherwise). It starts no agents of its own.

The part that is worth your time is "Points to get right". Every point of the roadmap is a
requirement already; add what the roadmap does not say:

- what must stay as it was, and how that is proven (old binary against new, pixels, exit statuses)
- where it can go wrong: edges, fractional scales, two monitors, reload, hostile input, idleness
- what is decided, and what the agent decides and writes down in `research.md`
- what is measured before and after

While it runs, do not touch the files it works on and do not build. Do not guess at its progress.

## 3. Review

Do these yourself; several can run at once:

1. `scripts/check.sh` of this skill: format, clippy, all tests. Compare the number of tests with the
   one before; a lost test needs a reason.
2. Read the diff of the core files, not only the summary. `git diff --stat` shows what else changed:
   documentation, changelog, translations, schema and examples belong to it.
3. Try what the agent did not: your own inputs, extreme ones, and a comparison of the old and the
   new program where nothing should have changed.
4. Look at the pictures, enlarged. New screenshots too.
5. Search the new commits for private things (`git log -p origin/main..`): home paths, names of
   the maintainer's own programs and repositories, session links. Expect no hit.
6. No process of the agent is left, its large files are gone, the tree is clean.

A small mistake you correct yourself in a commit of its own. A larger one goes back to the same
agent, which still knows the code. Then repeat the checks that it touches.

## 4. Close

- The section is out of `ROADMAP.md` in the same change. If a private `roadmap-history.md` exists,
  add the section there with its boxes ticked; never commit that file.
- Tell the user, in plain words: what is new for them, what you checked and what only the agent
  checked, what is untested, and what they may want to decide differently. Send a picture if
  something visible changed, and a notification if they asked for one.
- **Ask before pushing**, with a yes for this push; an earlier yes does not count.
- After the push run `scripts/ci.sh COMMIT` in the background and report the result.
- Start the next milestone only when the user says so.

## Never

- Rewrite or force-push `main`, tag, or run `scripts/release.py` without `--dry-run`.
- Run specbar or test clients on the live session, its buses or its sound server: the rig is for that.
- Drop a check to be faster. Run parts side by side instead, as far as the machine can take it.
- Work around a refused command. Say that it was refused.
