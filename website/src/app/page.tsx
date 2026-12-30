import Link from "next/link";
import { ApiQuickstart } from "@/components/api-quickstart";
import { RuntimeDiagram } from "@/components/runtime-diagram";
import { modules, repository } from "@/modules";

export default function Home() {
  return (
    <>
      <section className="hero shell">
        <div className="hero-copy-block">
          <p className="eyebrow"><span className="pulse" /> OPEN SOURCE · EXTENDED MIND</p>
          <h1>Build AI that runs<br /><span>on your devices.</span></h1>
          <p className="hero-copy">Add offline chat to your app with one API for Android, iOS, macOS and Windows. Choose the model, design the interface and decide what stays on the device.</p>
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
          <p>Start with a local model file and stream a reply. The default Flutter build fetches the native runtime for you.</p>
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
              <div className="module-top"><span className="module-index">{module.index}</span><span className={`status status-${module.state === "Preview" ? "preview" : "sdk"}`}>{module.state}</span></div>
              <div><h3><a href={module.source}>{module.title} <span aria-hidden="true">↗</span></a></h3><p>{module.description}</p></div>
            </article>
          ))}
        </div>
      </section>

      <section className="section ecosystem-section">
        <div className="shell ecosystem-panel">
          <div><span className="kicker">CONTRIBUTE</span><h2>Find your place in the code.</h2></div>
          <p>Follow a streamed reply from the Dart API through the C interface to Rust. Each module keeps its implementation, bindings and tests together.</p>
          <div className="ecosystem-links">
            <a href={`${repository}/blob/main/CONTRIBUTING.md`}>Contributor guide ↗</a>
            <Link href="/docs#contribute">Explore the codebase →</Link>
          </div>
        </div>
      </section>
    </>
  );
}
