import assert from "node:assert/strict";
import { test } from "node:test";
import { selectMeeting } from "../src/lib/utils/meetings.ts";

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
