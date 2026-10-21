import DashboardView from "./DashboardView";

export default function ProjectDashboardTab({ projectId }: { projectId: string }) {
  return <DashboardView projectId={projectId} />;
}
