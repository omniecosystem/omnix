import type { modules } from "@/modules";

const paths = {
  Core: "M16 16C-1 -6 -1 38 16 16S33 38 16 16Z",
  Storage: "M5 8a11 4 0 1 0 22 0a11 4 0 1 0 -22 0v16a11 4 0 0 0 22 0V8M5 16a11 4 0 0 0 22 0",
  Knowledge: "M3 6Q10 4 16 9Q22 4 29 6V25Q22 23 16 28Q10 23 3 25ZM16 9V28",
  Nexus: "M12 16a4 4 0 1 0 8 0a4 4 0 1 0 -8 0M16 12V8M12 18L7 22M20 18L25 22M13 5a3 3 0 1 0 6 0a3 3 0 1 0 -6 0M2 24a3 3 0 1 0 6 0a3 3 0 1 0 -6 0M24 24a3 3 0 1 0 6 0a3 3 0 1 0 -6 0",
  Agent: "M16 4V9M9 9H23Q28 9 28 14V21Q28 26 23 26H9Q4 26 4 21V14Q4 9 9 9ZM11 16V19M21 16V19",
  Workflow: "M4 4H12V12H4ZM20 20H28V28H20ZM12 8H20Q24 8 24 12V16M20 12L24 16L28 12M20 24H12Q8 24 8 20V16M4 20L8 16L12 20",
};

export function ModuleIcon({ name }: { name: (typeof modules)[number]["title"] }) {
  return (
    <svg width="32" height="32" viewBox="0 0 32 32" fill="none" stroke="var(--cyan)"
      strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={paths[name]} />
    </svg>
  );
}
