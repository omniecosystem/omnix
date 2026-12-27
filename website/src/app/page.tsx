import Link from "next/link";
import { ApiQuickstart } from "@/components/api-quickstart";
import { RuntimeDiagram } from "@/components/runtime-diagram";

const modules = [
  { index: "01", title: "Core", description: "Select LiteRT-LM or llama.cpp for local inference. Streaming, cancellation, runtime controls and embeddings; multimodal input depends on the model and adapter.", state: "SDK available" },
  { index: "02", title: "Agent", description: "Run a model and tools in a loop. Your app supplies tools, skills and approval rules.", state: "Preview" },
  { index: "03", title: "Workflow", description: "Durable execution state, step results, retry rules and recovery. Hosts provide triggers and OS scheduling; Android has an example scheduling adapter.", state: "Preview" },
  { index: "04", title: "Knowledge", description: "Index local text and retrieve passages with source attribution. Use the Rust package or Windows x64 C SDK.", state: "SDK available" },
  { index: "05", title: "Nexus", description: "Build and host a public A2A agent with the Rust SDK. Connect paired agents across networks. Matter adapters are in preview.", state: "A2A SDK available" },
  { index: "06", title: "Storage", description: "Persist structured records with SQLite and embedding vectors with Qdrant. Choose either backend independently or use both.", state: "SDK available" },
];

export default function Home() {
  return (
    <>
      <section className="hero shell">
        <div className="hero-copy-block">
          <p className="eyebrow"><span className="pulse" /> OPEN SOURCE · EXTENDED MIND</p>
          <h1>Build AI that runs<br /><span>on your devices.</span></h1>
          <p className="hero-copy">Omnix gives a device an Extended Mind. Run a model locally, let it draw on information you choose, and give it permission to act through your app.</p>
          <div className="hero-actions">
            <Link className="button" href="/docs#getting-started">Start building <span aria-hidden="true">&#8594;</span></Link>
            <a className="button quiet" href="https://github.com/omniecosystem/omnix" target="_blank" rel="noopener noreferrer" title="Opens in a new tab">Explore the source</a>
          </div>
          <div className="release-note"><span>DART &amp; FLUTTER</span><p>Install <a href="https://pub.dev/packages/omnix_core">Core</a> for conversations and <a href="https://pub.dev/packages/omnix_storage">Storage</a> for local history.</p></div>
        </div>

        <RuntimeDiagram />
      </section>

      <section className="signal-strip" aria-label="Omnix principles">
        <div className="shell signals"><span>LOCAL-FIRST</span><i /><span>PROVIDER-NEUTRAL</span><i /><span>HEADLESS BY DESIGN</span><i /><span>OPEN SOURCE</span></div>
      </section>

      <section className="section shell quickstart-section">
        <div className="quickstart-copy">
          <h2>Run your first local model.</h2>
          <p>Choose your API to preview the integration. Use a compatible model and the runtime listed in the setup guide.</p>
          <Link className="button" href="/docs#getting-started">Read the quick start <span aria-hidden="true">&#8594;</span></Link>
          <p><a href="https://github.com/omniecosystem/omnix/tree/main/examples">Browse runnable examples on GitHub ↗</a></p>
        </div>
        <ApiQuickstart />
      </section>

      <section className="section shell" id="architecture">
        <div className="section-heading split-heading">
          <div><span className="kicker">ARCHITECTURE</span><h2>Choose what your device can do.</h2></div>
          <p>Choose the capabilities your application needs, with shared behavior implemented in Rust. Keep your own interface, consent flow and OS integration while Omnix coordinates local models, tools and tasks.</p>
        </div>
        <div className="architecture-flow">
          <article><span>HOST</span><strong>Your app or service</strong><p>Interface, consent, permissions and OS integration.</p></article>
          <div className="flow-arrow" aria-hidden="true">&#8594;</div>
          <article className="active-layer"><span>MODULES</span><strong>Omnix</strong><p>Core runs the model. Storage saves records. Nexus connects agents. Your app chooses which modules to install.</p></article>
          <div className="flow-arrow" aria-hidden="true">&#8594;</div>
          <article><span>BACKENDS</span><strong>Proven native libraries</strong><p>Explicitly selected model runtimes, stores and protocols.</p></article>
        </div>
      </section>

      <section className="section shell" id="modules">
        <div className="section-heading">
          <div><span className="kicker">COMPOSABLE CAPABILITIES</span><h2>Start with one module. Build your system.</h2></div>
          <Link className="text-link" href="/docs#modules">Explore the modules <span aria-hidden="true">&#8594;</span></Link>
        </div>
        <div className="module-grid">
          {modules.map((module) => (
            <article className="module-card" key={module.title}>
              <div className="module-top"><span className="module-index">{module.index}</span><span className={`status status-${module.state.toLowerCase()}`}>{module.state}</span></div>
              <div><h3>{module.title}</h3><p>{module.description}</p></div>
            </article>
          ))}
        </div>
      </section>

      <section className="section ecosystem-section">
        <div className="shell ecosystem-panel">
          <div><span className="kicker">PART OF THE OMNI ECOSYSTEM</span><h2>Neutral infrastructure. A shared direction.</h2></div>
          <p>OmniAsk uses Omnix for its local AI backend. Try the example application to explore capabilities before integrating them into your own product. You can use Omnix without OmniAsk, an account or a marketplace, or choose standalone Omnix Core for model execution.</p>
          <div className="ecosystem-links"><a href="https://omniecosystem.xyz" target="_blank" rel="noopener noreferrer" title="Opens in a new tab">Visit the ecosystem</a><a href="https://omnies.omniecosystem.xyz" target="_blank" rel="noopener noreferrer" title="Opens in a new tab">Explore Omnies</a></div>
        </div>
      </section>
    </>
  );
}
