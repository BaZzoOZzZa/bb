import type { ReviewNote, ReviewSnapshot } from "../review-types";
import {
  BB1_ARCHITECTURE_PATCH,
  BB2_MAIN_PATCH_FIRST_THREE_HUNKS,
  BB2_README_PATCH,
  BB2_RUNNER_CONTRACT_PATCH,
} from "./patches";

const SHARED_BASE_SHA = "a7bb17401bdf64dbc8bccd01e7db8b861f96a26d";
const BB2_HEAD_SHA = "06abb61474523253f3da357a0ccc3998352a2e96";
const BB1_HEAD_SHA = "807ab355f1b36ac25b26208a6dde44fc709b1011";

const BB2_ROOT = "apps/server-rs/spikes/plugin-host";

export const BB2_SNAPSHOT: ReviewSnapshot = {
  taskKey: "BB-2",
  title: "Rust plugin-host spike checks",
  versionOrdinal: 1,
  newerVersionOrdinal: null,
  baseSha: SHARED_BASE_SHA,
  headSha: BB2_HEAD_SHA,
  files: [
    {
      id: "bb2-readme",
      path: `${BB2_ROOT}/README.md`,
      previousPath: null,
      changeKind: "added",
      insertions: 94,
      deletions: 0,
      patch: BB2_README_PATCH,
      load: { kind: "loaded" },
    },
    {
      id: "bb2-main",
      path: `${BB2_ROOT}/src/main.rs`,
      previousPath: null,
      changeKind: "modified",
      insertions: 427,
      deletions: 169,
      patch: BB2_MAIN_PATCH_FIRST_THREE_HUNKS,
      load: {
        kind: "partial",
        reason: "Hunks 1–3 of 4 are in this fixture. The last hunk is absent.",
      },
    },
    {
      id: "bb2-outcome",
      path: `${BB2_ROOT}/src/outcome.rs`,
      previousPath: null,
      changeKind: "added",
      insertions: 553,
      deletions: 0,
      patch: null,
      load: {
        kind: "not_loaded",
        reason:
          "The file is in the snapshot manifest but its patch is not loaded.",
      },
    },
    {
      id: "bb2-runner-contract",
      path: `${BB2_ROOT}/tests/runner_contract.rs`,
      previousPath: null,
      changeKind: "added",
      insertions: 114,
      deletions: 0,
      patch: BB2_RUNNER_CONTRACT_PATCH,
      load: { kind: "loaded" },
    },
  ],
  checks: [
    {
      id: "bb2-check-unit",
      label: "Unit and contract tests",
      status: "passed",
      source: "demo",
      detail:
        "Demo check invented for this fixture. Not a real run of this snapshot.",
    },
    {
      id: "bb2-check-lint",
      label: "Lint",
      status: "failed",
      source: "demo",
      detail: "Demo check invented to show a failed state. Not a real run.",
    },
    {
      id: "bb2-check-device",
      label: "Real device check",
      status: "not_run",
      source: "demo",
      detail:
        "Demo check: not run. Needs a phone, which the fixture does not have.",
    },
  ],
};

export const BB1_SNAPSHOT: ReviewSnapshot = {
  taskKey: "BB-1",
  title: "Rust server architecture",
  versionOrdinal: 1,
  newerVersionOrdinal: null,
  baseSha: SHARED_BASE_SHA,
  headSha: BB1_HEAD_SHA,
  files: [
    {
      id: "bb1-architecture",
      path: "docs/rust-server-architecture/README.md",
      previousPath: null,
      changeKind: "added",
      insertions: 222,
      deletions: 0,
      patch: BB1_ARCHITECTURE_PATCH,
      load: { kind: "loaded" },
    },
  ],
  checks: [],
};

export const BB2_SAVED_NOTES: readonly ReviewNote[] = [
  {
    id: "fixture-bb2-old-range",
    anchor: {
      kind: "lineRange",
      fileId: "bb2-main",
      side: "old",
      startLine: 207,
      endLine: 208,
    },
    body: "Fixture note on removed lines: why was the entry resolver dropped?",
    status: "saved",
  },
  {
    id: "fixture-bb2-new-line",
    anchor: {
      kind: "lineRange",
      fileId: "bb2-readme",
      side: "new",
      startLine: 3,
      endLine: 3,
    },
    body: "Fixture note on an added line.",
    status: "saved",
  },
  {
    id: "fixture-bb2-file-note",
    anchor: { kind: "file", fileId: "bb2-runner-contract" },
    body: "Fixture file note: cover the exit-code contract for a failed bridge.",
    status: "saved",
  },
];
