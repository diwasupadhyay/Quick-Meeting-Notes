import assert from "node:assert/strict";
import { test } from "node:test";
import { OVERRUN_MS, selectMeeting, withOverrun } from "../src/lib/utils/meetings.ts";

const a = { id: "a" };
const b = { id: "b" };

test("a single meeting is used, overlaps are asked about", () => {
  assert.deepEqual(selectMeeting([], undefined), { meeting: null, needsChoice: false });
  assert.deepEqual(selectMeeting([a], undefined), { meeting: a, needsChoice: false });
  assert.deepEqual(selectMeeting([a, b], undefined), { meeting: null, needsChoice: true });
  assert.deepEqual(selectMeeting([a, b], "b"), { meeting: b, needsChoice: false });
  assert.deepEqual(selectMeeting([a], null), { meeting: null, needsChoice: false });
  assert.deepEqual(selectMeeting([a, b], "gone"), { meeting: null, needsChoice: true });
});

test("a meeting you wrote in stays available when the call runs over", () => {
  const last = { meeting: a, at: 0 };
  const over = withOverrun([], last, 30 * 60 * 1000);
  assert.equal(selectMeeting(over, undefined).meeting?.id, "a");
  // Another meeting has started: ask, never guess.
  assert.equal(selectMeeting(withOverrun([b], last, 1), undefined).needsChoice, true);
  assert.deepEqual(withOverrun([a], last, 1), [a]);
  assert.deepEqual(withOverrun([], last, OVERRUN_MS), []);
});
