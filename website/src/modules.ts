export const repository = "https://github.com/omniecosystem/omnix";

const definitions = [
  { title: "Core", label: "Local inference", description: "Stream replies from a local model. Omnix reads the model header and selects a compatible runtime from those you bundled.", state: "SDK available" },
  { title: "Storage", description: "Save records in SQLite or search vectors with Qdrant Edge. Use either engine independently, even without a model.", state: "SDK available" },
  { title: "Knowledge", description: "Index local text and retrieve passages with links to their sources.", state: "Rust and Windows C SDKs" },
  { title: "Nexus", label: "Networking", description: "Host a public A2A agent or connect paired agents across networks. Matter support is experimental.", state: "A2A SDK available" },
  { title: "Agent", description: "Let a model call tools in a loop. Your app supplies the tools and decides which actions need approval.", state: "Preview" },
  { title: "Workflow", description: "Save step results and resume interrupted tasks. Your app decides when to run them.", state: "Preview" },
] as const;

export const modules = definitions.map(module => ({
  ...module,
  label: "label" in module ? module.label : module.title,
  source: `${repository}/tree/main/modules/${module.title.toLowerCase()}`,
}));

type ModuleName = (typeof definitions)[number]["title"];

export const faculties = [
  {
    name: "Agency", question: "How does it act?",
    detail: "Turn the decision into a follow-up task. With approval, an agent can call a calendar tool and resume interrupted work.",
    implementation: ["Agent", "Workflow"],
  },
  {
    name: "Cognition", question: "How does it think?",
    detail: "Given the meeting notes, a local model can summarize the decision. Your app can display the answer as it forms.",
    implementation: ["Core"],
  },
  {
    name: "Knowledge", question: "How does it know?",
    detail: "Check the answer against the original notes. Retrieve relevant passages and see where they came from.",
    implementation: ["Knowledge"],
  },
  {
    name: "Memory", question: "What does it remember?",
    detail: "Reopen the conversation tomorrow. Save notes and replies locally. Your app decides what to keep, recall or forget.",
    implementation: ["Storage"],
  },
] as const satisfies readonly {
  name: string;
  question: string;
  detail: string;
  implementation: readonly ModuleName[];
}[];
