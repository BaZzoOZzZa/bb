# Real Git path corpus

Producer: Git 2.56.0, generated 2026-11-05 by `../../tools/capture_git_paths.py`.
Each `.hex` file is the exact byte output of staged `git diff --find-renames=50%`
with explicit a/b prefixes, no external diff/textconv/colors and core.quotePath.
Hex preserves meaningful header TABs and trailing filename spaces without
whitespace-check exceptions. The test decodes bytes, then invokes the real
public parser boundary; expected path bytes are independent assertions.

Cases 0–3: space name; 4–7: quote + space; 8–11: TAB + space;
12–15: trailing space; 16–19: Unicode + space. Within each group the operations
are modify, add, delete and rename-with-edit. Rename prefixes are old/new.
All content comes from fixture-only Git repositories; no user data is copied.

Reproduce from the repository root with a fresh evidence path:

```
python3 packages/rust/bb-diff/tests/tools/capture_git_paths.py <fresh-evidence-directory> packages/rust/bb-diff/tests/fixtures/git-paths
```

The producer saves raw `.patch` files and `producer.json` (version, commands,
old/new paths and exact hex) to the fresh evidence directory. Tests include
mutations for double TAB, timestamps, changed path bytes and unexpected delimiter
on a no-space path. No whitespace or path-byte normalization is permitted.
