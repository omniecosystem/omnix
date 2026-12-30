import { ModuleIcon } from "@/components/module-icon";
import Link from "next/link";
import { InstallCommand } from "@/components/install-command";
import { ApiQuickstart } from "@/components/api-quickstart";
import { RuntimeDiagram } from "@/components/runtime-diagram";
import { modules, repository } from "@/modules";

export default function Home() {
  return (
    <>
      <section className="hero shell">
        <div className="hero-copy-block">
          <p className="eyebrow"><span className="pulse" /> OPEN SOURCE · APACHE 2.0</p>
          <h1>Local AI.<br /><span>One API.</span></h1>
          <p className="hero-copy">Stream replies from a model running on the device. Use the same Flutter code on Android, iOS, macOS and Windows.</p>
          <div className="hero-actions">
            <Link className="button" href="/docs#getting-started">Start building <span aria-hidden="true">&#8594;</span></Link>
            <Link className="button quiet" href="#modules">Explore modules</Link>
          </div>
          <InstallCommand />
        </div>

        <RuntimeDiagram />
      </section>

      <section className="signal-strip" aria-label="Developer resources">
        <div className="shell signals">
          <a href="https://pub.dev/packages/omnix_core">Flutter SDK ↗</a>
          <a href="https://crates.io/crates/omnix-core">Rust crate ↗</a>
          <a href={`${repository}/tree/main/modules/core/c-api`}>C API ↗</a>
          <Link href="/docs#extensions">Agent skills →</Link>
        </div>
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
          <div><span className="kicker">ARCHITECTURE</span><h2>From app to runtime.</h2></div>
          <p>Your app decides what to send. Core checks the model file and routes the request to a compatible runtime in your build.</p>
        </div>
        <div className="architecture-flow">
          <article><span>HOST</span><strong>Your app or service</strong><p>Interface, consent, permissions and OS integration.</p></article>
          <div className="flow-arrow" aria-hidden="true">&#8594;</div>
          <article className="active-layer"><span>MODULES</span><strong>Omnix</strong><p>Core runs the model. Storage saves records. Nexus connects agents. Your app chooses which modules to install.</p></article>
          <div className="flow-arrow" aria-hidden="true">&#8594;</div>
          <article><span>BACKENDS</span><strong>Native libraries</strong><p>LiteRT-LM for text generation, SQLite for records or Qdrant Edge for vectors.</p></article>
        </div>
      </section>

      <section className="section shell" id="modules">
        <div className="section-heading">
          <div><span className="kicker">MODULES</span><h2>Choose what you need.</h2></div>
          <Link className="text-link" href="/docs#modules">Module guide <span aria-hidden="true">&#8594;</span></Link>
        </div>
        <div className="module-grid">
          {modules.map((module) => (
            <a className="module-card" href={module.source} key={module.title}>
              <div className="module-top"><ModuleIcon name={module.title} /><span className={`status status-${module.state === "Preview" ? "preview" : "sdk"}`}>{module.state}</span></div>
              <div><h3>{module.title} <span aria-hidden="true">↗</span></h3><p>{module.description}</p></div>
            </a>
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
