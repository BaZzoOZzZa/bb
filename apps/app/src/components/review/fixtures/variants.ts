import type { ReviewSnapshot } from "../review-types";
import { BB2_SNAPSHOT } from "./snapshots";

export const BB2_STALE_SNAPSHOT: ReviewSnapshot = {
  ...BB2_SNAPSHOT,
  newerVersionOrdinal: 2,
};
