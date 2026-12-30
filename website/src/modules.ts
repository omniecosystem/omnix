export const repository = "https://github.com/omniecosystem/omnix";

const definitions = [
  { title: "Core", description: "Stream replies from a local model. Core reads the model header and selects a compatible runtime from those you bundled.", state: "SDK available" },
  { title: "Storage", description: "Save records in SQLite or search vectors with Qdrant Edge. Use either engine independently, even without a model.", state: "SDK available" },
  { title: "Knowledge", description: "Index local text and retrieve passages with links to their sources.", state: "Rust and Windows C SDKs" },
  { title: "Nexus", description: "Host a public A2A agent or connect paired agents across networks. Matter support is experimental.", state: "A2A SDK available" },
  { title: "Agent", description: "Let a model call tools in a loop. Your app supplies the tools and decides which actions need approval.", state: "Preview" },
  { title: "Workflow", description: "Save step results and resume interrupted tasks. Your app decides when to run them.", state: "Preview" },
] as const;

export const modules = definitions.map(module => ({
  ...module,
  source: `${repository}/tree/main/modules/${module.title.toLowerCase()}`,
}));

type ModuleName = (typeof definitions)[number]["title"];

export const faculties = [
  {
    name: "Cognition", question: "How does it think?",
    detail: "Given the meeting notes, a local model can summarize the decision. Core runs the model and streams its reply.",
    implementation: ["Core"],
  },
  {
    name: "Memory", question: "What does it remember?",
    detail: "Reopen the conversation tomorrow. Storage can save the notes and replies locally. Your app decides what to keep, recall or forget.",
    implementation: ["Storage"],
  },
  {
    name: "Knowledge", question: "How does it know?",
    detail: "Check the answer against the original notes. Knowledge retrieves relevant passages and identifies their sources.",
    implementation: ["Knowledge"],
  },
  {
    name: "Agency", question: "How does it act?",
    detail: "Turn the decision into a follow-up task. Agent can call a calendar tool with your app’s approval. Workflow can resume interrupted steps.",
    implementation: ["Agent", "Workflow"],
  },
  {
    name: "Nexus", question: "How does it connect?",
    detail: "Ask a paired computer to check its copy of the notes. Nexus also supports public A2A agents. Your app controls what leaves the device.",
    implementation: ["Nexus"],
  },
] as const satisfies readonly {
  name: string;
  question: string;
  detail: string;
  implementation: readonly ModuleName[];
}[];
