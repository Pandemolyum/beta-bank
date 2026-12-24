---
name: next-step
description: Take the next step of the build plan from idea to an approved design, then give a prompt that executes it in a new chat.
argument-hint: "[step number]"
disable-model-invocation: true
allowed-tools: Read Bash(git fetch *)
---

Take one step of `docs/designs/PLAN-OVERVIEW.md` through three stages: choose and design, review, hand off. This skill writes documents only. The code is written in another chat, with the prompt from stage 3.

## Find the step and the stage

1. Run `git fetch origin`. Compare with `origin/main`, not with the current branch, which may be an old one.
2. The step is `$ARGUMENTS` if given. Otherwise it is the first step of the plan whose work is not on `origin/main`. A linked or approved design doesn't mean that the step is built: check the commits and the code.
3. Continue where the files say the work stopped, so that this skill can be run again after `/clear`. The design can be on a branch that isn't merged, so also look at the local and remote `phase-*` branches. If it is on one, switch to that branch first, by the rules in [The branch](#the-branch).

| State of the design in `docs/designs/` | Start at |
|---|---|
| Doesn't exist | Stage 1 |
| `Status: Draft` | Stage 2. If the review reports in the repository root name this design as their target, ask whether to resolve their findings or to review again. |
| `Status: Approved`, but the work isn't on `origin/main` | Stage 3 |

If the previous step is still in an open branch or pull request, say so and ask whether to go on.

## Stage 1: Choose and design

1. Describe the step at a very high level, in at most 8 lines: what it adds, what someone can run or see afterwards, what it builds on, and the one or two hardest decisions. No file names and no solutions. Mention any "decision needed before" note in the plan and any open question (FEATURES.md §6) that blocks it.
2. In the same turn, ask with `AskUserQuestion` how to create the design:
   - **Normal design**: you ask about the main decisions, then write the whole document
   - **Google EGM workflow**: brainstorm, then a draft that is approved section by section
3. The file is `docs/designs/phase-XX-feature-name.md`. `XX` is the phase number and the next free letter in that phase, and the name is short and in kebab case: `phase-1b-openbeta-import.md` is followed by `phase-1c-...`. A new phase starts at `a`.

### The branch

Once the file name is known, and before anything is written, create the branch for this step:

1. If tracked files have uncommitted changes, show them and ask what to do with them. Never stash, discard or carry them along silently. Untracked files can stay.
2. `git switch --no-track -c <file name without .md> origin/main`. If a branch with this name exists, ask.
3. If `origin/main` lacks something that this step builds on, because it is still in an open branch, ask whether to wait or to start from that branch.

Commit only the design document on it, never the working files of EGM or the review reports. Don't push.

### For both ways

- Read the plan's notes for this step, "Notes for later steps" in earlier designs, the related parts of FEATURES.md, and the code that it builds on.
- Try assumptions about data or tools on the real thing where that is cheap, and write the measured result into the design. Keep such scripts in the scratchpad.
- The author decides open questions. Never settle one silently.
- Don't change other tracked files yet. Updates to FEATURES.md, PLAN-OVERVIEW.md, CLAUDE.md or README.md go into the design's list of files, so that they are made together with the code.

### Normal design

1. Ask about the decisions that change the design, each with your suggestion and its main drawback. Decide the small ones yourself and list them in the document.
2. Write the document with the structure and header of the newest design in `docs/designs/`, and `Status: Draft`. Keep the heading `## Detailed Implementation Plan`, because the review splits the document there. That part needs an order of work in steps that can each be committed, every file to change, test cases, and a verification plan with expected results.
3. Commit the draft. Give the path and the two or three decisions that matter most, then go to stage 2.

### Google EGM workflow

1. `egm-draft` reads any `concepts_brief.md` that it finds. If `concepts_brief.md`, `discussion_summary.md` or `design_draft.md` are left from another step, ask before you delete them.
2. Run `egm-brainstorm` for this step (see [Running an EGM skill](#running-an-egm-skill)).
3. When the author chooses to proceed to the draft, run `egm-draft` directly, instead of telling them to start it. The target file is the one from above, so skip the question where to save it. Check that its status is `Draft`.
4. When it is saved, commit it and go to stage 2 directly.

## Stage 2: Review

1. If `*_report.md` files of another design are in the repository root, say that the review overwrites them.
2. Run `egm-review` with:
   - `TargetFile`: the design
   - `GoldfishContext`: `CLAUDE.md`, the files in `.claude/rules/` that fit the areas it touches, and the earlier designs it builds on. Say which files you pass, and don't ask for more.
   - `Step`: not set, so that the author chooses the mode
3. Resolve the findings. First ask about those that only the author can decide, or that change one of their decisions. Then run `egm-resolve` for the rest, unless the review has already done it.
4. Say what changed and what is still open, and ask whether the design is approved. Only after a clear yes, set `Status: Approved` and "Last updated", and commit the reviewed design. Never approve it yourself.

## Stage 3: Prompt for a new chat

Read the approved document again and write the prompt from it, not from memory. The new chat knows nothing of this one, so anything it needs must be in the prompt or in a file that the prompt names. Give it in one `text` code block, and leave out lines that don't apply:

```text
Implement the approved design docs/designs/<file>.md.

- Read it fully first, along with <earlier designs it builds on>.
- Work on the branch <branch>, where the design is already committed. <What it builds on that is already there.>
- Follow "Order of work" and commit after each of the <n> steps, once its checks pass.
- Don't push. At the end, give me the push command, and open the pull request once I have pushed.
- Leave <untracked files that don't belong to this work> out of the commits.
- <What the design assumes but nobody has tried yet.> If something in the design turns out to be wrong, tell me before you deviate from it.
- <Steps that need me or a device, such as the phone, and what to prepare.>
- Compare the result with the Verification Plan and explain every difference.
- At the end, show me <the results that I should check myself>.
```

Below the block, say in a few lines:

- Run `/clear` or open a new chat in this folder, and paste the prompt.
- Which working files are no longer needed (`concepts_brief.md`, `design_draft.md`, `*_report.md`). Ask whether to delete them. First name anything in them that is worth keeping and isn't in the design, and offer to move it to `docs/research/`.

Then stop. Don't start the implementation here.

## Running an EGM skill

The `Skill` tool refuses the EGM skills. The plugin's own guide (`docs/claude.md`) says to read their instructions and follow them in the same chat:

1. Get the `installPath` of `egm@egm` from `~/.claude/plugins/installed_plugins.json`. Don't guess the version folder. If the plugin is missing, say so and give the install commands: `claude plugin marketplace add google/elephant-goldfish-model`, then `claude plugin install egm@egm`.
2. Read `<installPath>/docs/claude.md`, then `<installPath>/skills/<name>/SKILL.md`, and follow it completely, with its questions and its reviewer agents. Where they use the placeholder `CLAUDE_PLUGIN_ROOT`, use `<installPath>`.
3. Where this skill says something else, such as file names or what comes next, this skill counts.
4. If you can't follow it, stop and ask the author to type `/egm:<name> <file>`. Never replace the review with your own: it needs reviewers that haven't seen this chat.
