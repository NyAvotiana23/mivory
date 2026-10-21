import { describe, expect, it } from "vitest";
import type { KanbanColumn, Task } from "../../lib/api";
import { assignColumns, dropPosition, positionBetween, visibleColumns } from "./logic";

const cards = [
  { id: "a", position: 1024 },
  { id: "b", position: 2048 },
  { id: "c", position: 3072 },
];
const col = (id: string, status_key: KanbanColumn["status_key"], hidden = false) =>
  ({ id, project_id: "p", name: null, status_key, position: 0, hidden, wip_limit: null }) as KanbanColumn;
const task = (id: string, status: Task["status"], column_id: string | null) => ({ id, status, column_id }) as Task;

describe("kanban positions", () => {
  it("positionBetween", () => {
    expect(positionBetween()).toBe(1024);
    expect(positionBetween(undefined, 1000)).toBe(500);
    expect(positionBetween(1000)).toBe(2024);
    expect(positionBetween(1000, 2000)).toBe(1500);
  });
  it("drop at end / before first / between", () => {
    expect(dropPosition(cards, "x", null)).toBe(4096);
    expect(dropPosition(cards, "x", "a")).toBe(512);
    expect(dropPosition(cards, "x", "b")).toBe(1536);
  });
  it("same-column move down goes after the hovered card, move up before", () => {
    expect(dropPosition(cards, "a", "b")).toBe(2560); // entre b et c
    expect(dropPosition(cards, "c", "b")).toBe(1536); // entre a et b
  });
});

describe("kanban columns", () => {
  const cols = [col("c1", "proposed"), col("c2", "todo"), col("c3", "done", true)];
  it("assigns by column then by status", () => {
    const m = assignColumns(cols, [task("1", "todo", null), task("2", "todo", "c2"), task("3", "proposed", "gone")]);
    expect(m.get("c2")!.map((t) => t.id)).toEqual(["1", "2"]);
    expect(m.get("c1")!.map((t) => t.id)).toEqual(["3"]);
  });
  it("hides empty proposed when auto-accept, and hidden columns", () => {
    const empty = assignColumns(cols, []);
    expect(visibleColumns(cols, empty, true).map((c) => c.id)).toEqual(["c2"]);
    expect(visibleColumns(cols, empty, false).map((c) => c.id)).toEqual(["c1", "c2"]);
    const full = assignColumns(cols, [task("1", "proposed", "c1")]);
    expect(visibleColumns(cols, full, true).map((c) => c.id)).toEqual(["c1", "c2"]);
  });
});
