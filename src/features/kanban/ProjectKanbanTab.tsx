import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { api } from "../../lib/api";
import { BoardFilterBar } from "./BoardFilterBar";
import KanbanBoard, { NO_FILTERS, type BoardFilters } from "./KanbanBoard";

export default function ProjectKanbanTab({ projectId }: { projectId: string }) {
  const [filters, setFilters] = useState<BoardFilters>(NO_FILTERS);
  // Meme cle que le tableau : pas de requete en plus.
  const { data: tasks = [] } = useQuery({ queryKey: ["tasks", "board", projectId], queryFn: () => api.tasks.list({ project_id: projectId, include_done: true }) });
  const tags = [...new Set(tasks.flatMap((x) => x.tags))].sort();
  return (
    <div className="flex flex-col gap-4 py-4">
      <BoardFilterBar value={filters} onChange={setFilters} tags={tags} />
      <KanbanBoard projectId={projectId} filters={filters} />
    </div>
  );
}
