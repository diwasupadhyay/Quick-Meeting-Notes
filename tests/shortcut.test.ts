import assert from "node:assert/strict";
import { test } from "node:test";
import { displayShortcut, toAccelerator } from "../src/lib/utils/shortcut.ts";

const press = (code: string, mods: Partial<Record<"ctrlKey" | "altKey" | "shiftKey" | "metaKey", boolean>>) => ({
  code,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...mods,
});

test("builds accelerators and rejects unusable presses", () => {
  assert.equal(toAccelerator(press("Space", { ctrlKey: true, shiftKey: true })), "Ctrl+Shift+Space");
  assert.equal(toAccelerator(press("KeyN", { altKey: true })), "Alt+KeyN");
  assert.equal(toAccelerator(press("KeyN", { shiftKey: true })), null);
  assert.equal(toAccelerator(press("ControlLeft", { ctrlKey: true })), null);
  assert.equal(toAccelerator(press("Escape", { ctrlKey: true })), null);
});

test("formats shortcuts per platform", () => {
  assert.equal(displayShortcut("Ctrl+Shift+KeyN", false), "Ctrl + Shift + N");
  assert.equal(displayShortcut("Alt+Shift+Space", true), "⌥ ⇧ Space");
});
