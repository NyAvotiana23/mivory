import PlanningCalendar from "./PlanningCalendar";

export default function ProjectPlanningTab({ projectId }: { projectId: string }) {
  return <PlanningCalendar projectId={projectId} />;
}
