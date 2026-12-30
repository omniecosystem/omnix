export const repository = "https://github.com/omniecosystem/omnix";

export const modules = [
  { title: "Core", description: "Stream replies from a local model. Core reads the model header and selects a compatible runtime from those you bundled.", state: "SDK available" },
  { title: "Storage", description: "Save records in SQLite or search vectors with Qdrant Edge. Use either engine independently, even without a model.", state: "SDK available" },
  { title: "Knowledge", description: "Index local text and retrieve passages with links to their sources.", state: "Rust and Windows C SDKs" },
  { title: "Nexus", description: "Host a public A2A agent or connect paired agents across networks. Matter support is experimental.", state: "A2A SDK available" },
  { title: "Agent", description: "Let a model call tools in a loop. Your app supplies the tools and decides which actions need approval.", state: "Preview" },
  { title: "Workflow", description: "Save step results and resume interrupted tasks. Your app decides when to run them.", state: "Preview" },
].map((module, index) => ({
  ...module,
  index: String(index + 1).padStart(2, "0"),
  source: `${repository}/tree/main/modules/${module.title.toLowerCase()}`,
}));
