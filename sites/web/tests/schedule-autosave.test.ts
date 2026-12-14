import assert from "node:assert/strict";
import { test } from "node:test";
import { ScheduleAutosaver } from "../src/lib/schedule-autosave.ts";
import type { Schedule } from "../src/lib/schedules.ts";

const plan: Schedule = { id: "plan", name: "Fall", term_id: "F26", revision: 1, items: [] };
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}
void test("autosave coalesces pending edits and serializes newer edits with the returned revision", async () => {
  const first = deferred<Schedule>();
  const calls: Schedule[] = [];
  const saved: Schedule[] = [];
  const saver = new ScheduleAutosaver({
    save: (value) => {
      calls.push(value);
      return calls.length === 1 ? first.promise : Promise.resolve({ ...value, revision: 3 });
    },
    saved: (value) => {
      saved.push(value);
    },
    failed: (issue) => {
      throw issue;
    },
    saving: () => {},
  });
  saver.queue({ ...plan, name: "Older" });
  saver.queue({ ...plan, name: "Latest" });
  const done = saver.flush();
  assert.equal(calls.length, 1);
  assert.equal(calls[0].name, "Latest");
  saver.queue({ ...plan, name: "Typed while saving" });
  assert.equal(calls.length, 1);
  first.resolve({ ...calls[0], revision: 2 });
  assert.equal(await done, true);
  assert.equal(calls.length, 2);
  assert.equal(calls[1].revision, 2);
  assert.equal(saved[1].name, "Typed while saving");
  saver.reset();
});
void test("failed autosaves preserve the latest draft for explicit retry without looping", async () => {
  let attempts = 0;
  const failures: unknown[] = [];
  const saver = new ScheduleAutosaver({
    save: (value) =>
      ++attempts === 1
        ? Promise.reject(new Error("Offline"))
        : Promise.resolve({ ...value, revision: 2 }),
    saved: () => {},
    failed: (issue) => {
      failures.push(issue);
    },
    saving: () => {},
  });
  saver.queue({ ...plan, name: "Keep my changes" });
  assert.equal(await saver.flush(), false);
  assert.equal(attempts, 1);
  assert.equal(failures.length, 1);
  assert.equal(await saver.flush(), true);
  assert.equal(attempts, 2);
  saver.reset();
});
void test("reset prevents a late response from updating another schedule or session", async () => {
  const first = deferred<Schedule>();
  const saved: Schedule[] = [];
  const saver = new ScheduleAutosaver({
    save: () => first.promise,
    saved: (value) => {
      saved.push(value);
    },
    failed: () => {},
    saving: () => {},
  });
  saver.queue(plan);
  const done = saver.flush();
  saver.reset();
  first.resolve({ ...plan, revision: 2 });
  assert.equal(await done, false);
  assert.deepEqual(saved, []);
});
void test("reverting an edit during a write saves the original content with the new revision", async () => {
  const first = deferred<Schedule>();
  const calls: Schedule[] = [];
  const saver = new ScheduleAutosaver({
    save: (value) => {
      calls.push(value);
      return calls.length === 1 ? first.promise : Promise.resolve({ ...value, revision: 3 });
    },
    saved: () => {},
    failed: (issue) => {
      throw issue;
    },
    saving: () => {},
  });
  saver.queue({ ...plan, name: "Temporary" });
  const done = saver.flush();
  saver.queue(plan);
  first.resolve({ ...plan, name: "Temporary", revision: 2 });
  await done;
  assert.equal(calls[1].name, "Fall");
  assert.equal(calls[1].revision, 2);
  saver.reset();
});
