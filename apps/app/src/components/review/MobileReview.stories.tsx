import { MobileReview } from "./MobileReview";
import {
  BB2_SAVED_NOTES,
  BB1_SNAPSHOT,
  BB2_SNAPSHOT,
} from "./fixtures/snapshots";
import { BB2_STALE_SNAPSHOT } from "./fixtures/variants";

export default {
  title: "Review / Mobile review (fixture pilot)",
};

const STORY_CLASS = "h-dvh w-full";

export function Bb2Incomplete() {
  return <MobileReview className={STORY_CLASS} snapshot={BB2_SNAPSHOT} />;
}

export function Bb2WithSavedNotes() {
  return (
    <MobileReview
      className={STORY_CLASS}
      snapshot={BB2_SNAPSHOT}
      initialNotes={BB2_SAVED_NOTES}
    />
  );
}

export function Bb2StaleVersion() {
  return (
    <MobileReview
      className={STORY_CLASS}
      snapshot={BB2_STALE_SNAPSHOT}
      initialNotes={BB2_SAVED_NOTES}
    />
  );
}

export function Bb2Offline() {
  return (
    <MobileReview
      className={STORY_CLASS}
      snapshot={BB2_SNAPSHOT}
      connection="offline"
    />
  );
}

export function Bb1CompleteSingleFile() {
  return <MobileReview className={STORY_CLASS} snapshot={BB1_SNAPSHOT} />;
}
