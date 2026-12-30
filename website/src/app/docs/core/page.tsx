import Link from "next/link";
import { ApiQuickstart } from "@/components/api-quickstart";
import { InstallCommand } from "@/components/install-command";
import { RuntimeDiagram } from "@/components/runtime-diagram";

export const metadata = { title: "Core · Local model execution" };

export default function CorePage() {
  return (
    <>
      <section className="hero shell">
        <div className="hero-copy-block">
          <Link href="/#cognition" className="eyebrow">← COGNITION</Link>
          <h1>Omnix <span>Core.</span></h1>
          <p className="hero-copy">Omnix is the Extended Mind. Core is its meta-runtime. Your app loads a model, starts a conversation and streams the reply. Core routes the work to a compatible runtime.</p>
          <div className="hero-actions">
            <a className="button" href="#example">Try the API ↓</a>
            <Link className="button quiet" href="/docs#status">Platform support</Link>
          </div>
        </div>
        <RuntimeDiagram />
      </section>
      <section className="shell section quickstart-section" id="example">
        <div className="quickstart-copy">
          <h2>Stream a reply.</h2>
          <p>Choose your language. The default Flutter build includes LiteRT-LM for CPU text chat. Supply your own compatible model file.</p>
          <Link href="/docs#getting-started" className="text-link">Read the setup guide →</Link>
          <div><InstallCommand /></div>
        </div>
        <ApiQuickstart />
      </section>
      <section className="shell docs-section">
        <h2>Changing runtimes</h2>
        <p>On Windows x64, you can include llama.cpp alongside LiteRT-LM to open compatible GGUF files. This requires a source build. Changing runtimes may change model requirements, supported features and resource use.</p>
        <p>See the <a href="https://pub.dev/packages/omnix_core">Dart configuration</a> or the <a href="https://crates.io/crates/omnix-core">Rust feature flags</a>.</p>
      </section>
    </>
  );
}
