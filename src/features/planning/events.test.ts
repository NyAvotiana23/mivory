import { describe, expect, it } from "vitest";
import type { NoteSummary, Task } from "../../lib/api";
import { buildEvents, type Layers } from "./events";

const all: Layers = { notes: true, due: true, planned: true, done: true };
const task = (o: Partial<Task>) =>
  ({ id: "t", project_id: "p", title: "T", status: "todo", planned_date: null, due_date: null, completed_at: null, project_color: "#111", project_name: "P", description: "", ...o }) as Task;
const note = { id: "n", project_id: "p", title: "", captured_at: "2026-10-21T08:00:00Z", summary: "s", snippet: "", language: "fr" } as NoteSummary;
const base = {
  range: { from: "2026-10-01", to: "2026-10-31" },
  colorOf: () => "#abc",
  dueLabel: (t: string) => "Due: " + t,
  untitled: "(untitled)",
};

describe("buildEvents", () => {
  it("maps notes, planned and due tasks; only planned is draggable", () => {
    const ev = buildEvents({ ...base, layers: all, notes: [note], tasks: [task({ planned_date: "2026-10-05", due_date: "2026-10-09" })] });
    expect(ev.map((e) => e.kind)).toEqual(["note", "planned", "due"]);
    expect(ev[0].title).toBe("(untitled)");
    expect(ev[1].startEditable).toBe(true);
    expect(ev[2].title).toBe("Due: T");
    expect(ev.filter((e) => e.startEditable)).toHaveLength(1);
  });
  it("respects layers and range", () => {
    const tasks = [task({ planned_date: "2026-11-02", due_date: "2026-10-09" })];
    const ev = buildEvents({ ...base, layers: { ...all, due: false, notes: false }, notes: [note], tasks });
    expect(ev).toEqual([]);
  });
  it("done tasks use completed_at, skip cancelled", () => {
    const done = task({ id: "d", status: "done", completed_at: "2026-10-12T12:00:00Z" });
    const cancelled = task({ id: "c", status: "cancelled", planned_date: "2026-10-05" });
    const ev = buildEvents({ ...base, layers: all, notes: [], tasks: [done, cancelled] });
    expect(ev.map((e) => e.id)).toEqual(["done:d"]);
    expect(buildEvents({ ...base, layers: { ...all, done: false }, notes: [], tasks: [done] })).toEqual([]);
  });
});
