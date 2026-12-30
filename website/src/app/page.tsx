import Link from "next/link";
import { MindMap } from "@/components/mind-map";
import { ModuleIcon } from "@/components/module-icon";
import { faculties, modules, repository } from "@/modules";
import styles from "./page.module.css";

const integrations = [
  { name: "Rust", detail: "Call the implementation directly and select runtime features with Cargo.", href: "/docs#developer-path" },
  { name: "C / C++", detail: "Embed the native library or build bindings for another language.", href: `${repository}/tree/main/modules/core/c-api` },
  { name: "Dart / Flutter", detail: "Use prebuilt libraries for Android, iOS, macOS and Windows.", href: "/docs#getting-started" },
];

export default function Home() {
  return (
    <>
      <section className="hero shell">
        <div className="hero-copy-block">
          <p className="eyebrow"><span className="pulse" /> OMNIX · OPEN SOURCE</p>
          <h1>Extended<br /><span>Mind.</span></h1>
          <p className="hero-copy">Give people a way to think, remember and act with AI on their own devices. Choose the capabilities your app needs.</p>
          <div className="hero-actions">
            <a className="button" href="#modules">Explore faculties ↓</a>
            <a className="button quiet" href="#build">Start building</a>
          </div>
        </div>
        <MindMap />
      </section>

      <section className={styles.faculties} id="modules">
        <div className="shell section">
          <div className="section-heading split-heading">
            <div><span className="kicker">FOUR FACULTIES</span><h2>What makes a mind?</h2></div>
            <p>Imagine asking your device, “What did we decide last week?” Here’s how the modules could work together, from finding a note to scheduling a follow-up.</p>
          </div>
          {faculties.map(({ name, question, detail, implementation }) => (
            <article key={name} id={name.toLowerCase()} className={styles.faculty}>
              <div>
                <span className="kicker">{name.toUpperCase()}</span>
                <h3><Link href={`/faculties/${name.toLowerCase()}`}>{question} <span aria-hidden="true">→</span></Link></h3>
              </div>
              <p>{detail}</p>
              <div className={styles.links}>
                {implementation.map(title => {
                  const entry = modules.find(item => item.title === title)!;
                  const href = title === "Core" ? "/docs/core" : entry.source;
                  return (
                    <Link key={title} href={href} className={styles.module}>
                      <ModuleIcon name={title} />
                      <span>{entry.label} {href.startsWith("/") ? "→" : "↗"}<small>{entry.state}</small></span>
                    </Link>
                  );
                })}
              </div>
            </article>
          ))}
        </div>
      </section>

      <section className="section shell" id="architecture">
        <div className="section-heading split-heading">
          <div><span className="kicker">ARCHITECTURE</span><h2>Built to evolve.</h2></div>
          <p>A faculty describes what a person can do. A module gives developers an API. For example, the same conversation API can work with different runtimes when the model and platform support them.</p>
        </div>
        <div className="architecture-flow">
          <article><span>FACULTY</span><strong>Cognition</strong><p>A person asks a question and sees a reply as it forms.</p></article>
          <div className="flow-arrow" aria-hidden="true">→</div>
          <article className="active-layer"><span>MODULE</span><strong>Local inference</strong><p>Load a model, start a conversation and stream the reply through one API.</p></article>
          <div className="flow-arrow" aria-hidden="true">→</div>
          <article><span>RUNTIME</span><strong>LiteRT-LM or llama.cpp</strong><p>Omnix checks the model format and selects a compatible runtime included in your build.</p></article>
        </div>
        <Link className={styles.more} href="/docs/core">Explore local inference →</Link>
      </section>

      <section className="section shell" id="build">
        <div className="section-heading split-heading">
          <div><span className="kicker">DEVELOPER GUIDES</span><h2>Build with Omnix.</h2></div>
          <p>Start with one module. Your application owns the interface, the data and the decisions about access.</p>
        </div>
        <div className={styles.guides}>
          {integrations.map(({ name, detail, href }) => (
            <Link href={href} key={name}><h3>{name} <span aria-hidden="true">↗</span></h3><p>{detail}</p></Link>
          ))}
        </div>
        <Link href="/docs#extensions" className={styles.more}>Set up your coding agent →</Link>
      </section>

      <section className="section ecosystem-section">
        <div className="shell ecosystem-panel">
          <div><span className="kicker">CONTRIBUTE</span><h2>Help build the Extended Mind.</h2></div>
          <p>Bring a runtime to a new device, improve retrieval or add a language binding. Start with the module you use and a test that shows what should change.</p>
          <div className="ecosystem-links">
            <Link href="/docs#contribute">Explore the codebase →</Link>
            <a href={`${repository}/blob/main/CONTRIBUTING.md`}>Contributor guide ↗</a>
          </div>
        </div>
      </section>
    </>
  );
}
