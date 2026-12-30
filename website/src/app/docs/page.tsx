import type { Metadata } from "next";
import Link from "next/link";
import { ApiQuickstart } from "@/components/api-quickstart";
import { modules, repository } from "@/modules";

export const metadata: Metadata = {
  title: "Developer guide",
  description: "Run a local model, stream a reply and save a conversation with Omnix Core and Storage.",
};

const sections = [
  ["getting-started", "First reply"],
  ["status", "Platform support"],
  ["storage", "Local storage"],
  ["developer-path", "Native SDKs"],
  ["architecture", "Architecture"],
  ["modules", "Modules"],
  ["extensions", "Coding agents"],
  ["contribute", "Contribute"],
  ["roadmap", "Other targets"],
];

const targets = [
  ["Android", "ARM64, API 31+. Install the NDK and enable native library extraction.", "Installer available"],
  ["iOS", "ARM64 device or simulator. Target iOS 13 or your Flutter minimum, whichever is higher. Check memory on a real device.", "Local file"],
  ["macOS", "Apple silicon, macOS 14+. Give the app persistent read access to the model.", "Local file"],
  ["Windows", "x64. Use Flutter or a Dart console app. GGUF requires the optional llama.cpp source build.", "Installer available"],
];

export default function DocsPage() {
  return (
    <div className="docs-layout shell">
      <aside className="docs-nav" aria-label="Documentation sections">
        <span>DOCUMENTATION</span>
        {sections.map(([id, label]) => <a key={id} href={`#${id}`}>{label}</a>)}
      </aside>
      <article className="docs-content">
        <header className="docs-hero" id="overview">
          <p className="eyebrow"><span className="pulse" /> DEVELOPER GUIDE</p>
          <h1>Build with Omnix.</h1>
          <p>Explore the SDKs or follow the first example to run a model locally.</p>
          <div className="hero-actions">
            <a className="button" href="#modules">Browse modules</a>
            <Link className="button quiet" href="/docs/core">Local inference →</Link>
          </div>
        </header>

        <section className="docs-section" id="getting-started">
          <span className="kicker">01 / CORE</span><h2>Stream your first reply</h2>
          <p>In a Flutter project with Dart 3.12.2 or later, install <a href="https://pub.dev/packages/omnix_core">Omnix Core</a>. Check the <a href="#status">target requirements</a> before building.</p>
          <pre><code>flutter pub add omnix_core</code></pre>
          <p>The first build fetches verified CPU libraries for LiteRT-LM. Supply a compatible model separately, such as <a href="https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/blob/main/gemma-4-E2B-it.litertlm">Gemma 4 E2B</a> (2.59 GB). Once the file is on the device, chat works offline.</p>
          <p>Use the Dart tab for Flutter. Copy the package import and <code>ask</code> function into your app. Pass an absolute model path and append each chunk to one reply.</p>
          <ApiQuickstart />
          <h3>Try it in a Windows terminal</h3>
          <p>Save the complete Dart example as <code>bin/chat.dart</code> in a Dart project. Substitute your own model path.</p>
          <pre><code>{String.raw`dart pub add omnix_core
dart run bin/chat.dart "C:\models\gemma.litertlm"`}</code></pre>
          <p>You should see a greeting. For follow-ups, load the model once and reuse the conversation. Call <code>cancelGeneration()</code> to stop an active reply. Close both handles when finished.</p>
        </section>

        <section className="docs-section" id="status">
          <span className="kicker">02 / FLUTTER</span><h2>Choose a target</h2>
          <p>All four targets support local CPU text chat, SQLite and optional Qdrant Edge. Each accepts a local model file. The optional model installer can also download and verify models on Android and Windows.</p>
          <div className="module-table">
            {targets.map(([name, requirements, model]) => (
              <div key={name}><strong>{name}</strong><span>{requirements}</span><em>{model}</em></div>
            ))}
          </div>
          <h3>Android packaging</h3>
          <p>Set the minimum SDK to at least 31. Inside the existing <code>android</code> block in <code>android/app/build.gradle.kts</code>, add</p>
          <pre><code>packaging.jniLibs.useLegacyPackaging = true</code></pre>
        </section>

        <section className="docs-section" id="storage">
          <span className="kicker">03 / STORAGE</span><h2>Keep a conversation</h2>
          <p>After a turn finishes, save the string from <code>await chat.exportHistory()</code> in a SQLite row keyed by thread ID. On restart, load the same model, start a fresh conversation and call <code>await chat.restoreHistory(snapshot)</code>.</p>
          <pre><code>flutter pub add omnix_storage</code></pre>
          <p>Use the <a href="https://pub.dev/packages/omnix_storage">Storage examples</a> for parameterized writes and vector search. SQLite is the default. Add Qdrant Edge only if you need similarity search. Your app supplies the vectors.</p>
        </section>

        <section className="docs-section" id="developer-path">
          <span className="kicker">NATIVE SDKs</span><h2>Build directly in Rust or C</h2>
          <p>For Rust, choose a runtime feature and supply its native libraries. Follow the <a href="https://crates.io/crates/omnix-core">Core crate guide</a> or add <a href="https://crates.io/crates/omnix-storage">Storage</a> independently.</p>
          <pre><code>cargo add omnix-core --features litertlm</code></pre>
          <h3>Versioned native examples</h3>
          <ul>
            <li><strong>Windows x64.</strong> Download the <a href="https://github.com/omniecosystem/omnix/releases/download/v0.1.0/omnix-core-0.1.0-windows-x64.zip">Core C SDK ZIP</a> and verify its <a href="https://github.com/omniecosystem/omnix/releases/download/v0.1.0/omnix-core-0.1.0-windows-x64.zip.sha256">SHA-256</a>. The ZIP includes a CMake sample that streams a text reply.</li>
            <li><strong>Android ARM64.</strong> Download the <a href="https://github.com/omniecosystem/omnix/releases/download/v0.1.0/omnix-kotlin-0.1.0-android-arm64.aar">Kotlin AAR</a> and verify its <a href="https://github.com/omniecosystem/omnix/releases/download/v0.1.0/omnix-kotlin-0.1.0-android-arm64.aar.sha256">SHA-256</a>. The <a href="https://github.com/omniecosystem/omnix/tree/main/examples/android-kotlin">Android example</a> shows how to load a model and stream a reply.</li>
          </ul>
          <p>Find toolchain requirements and build commands in the <a href="https://github.com/omniecosystem/omnix/blob/v0.1.0/tool/sdk/README.md">SDK installation guide</a>.</p>
        </section>

        <section className="docs-section" id="architecture">
          <span className="kicker">ARCHITECTURE</span><h2>Follow a request</h2>
          <div className="docs-callout"><strong>Dart API</strong><span>→</span><strong>C ABI</strong><span>→</span><strong>Rust</strong><span>→</span><strong>Runtime</strong></div>
          <p>Omnix reads the model header and routes the request to a compatible runtime included in your build. Rust applications call the implementation directly. Other languages can use the same C interface as Dart.</p>
        </section>

        <section className="docs-section" id="modules">
          <span className="kicker">MODULES</span><h2>Explore the source</h2>
          <div className="module-table">
            {modules.map(({ title, label, description, state, source }) => (
              <div key={title}><strong><a href={source}>{label} ↗</a></strong><span>{description}</span><em>{state}</em></div>
            ))}
          </div>
          <p><Link href="/nexus">Explore local and wide AI networks</Link> or try the <a href={`${repository}/tree/main/modules/nexus/rust/transport`}>two-peer walkthrough</a> with a scripted reply.</p>
        </section>

        <section className="docs-section" id="extensions">
          <span className="kicker">CODING AGENTS</span><h2>Give your editor the SDK guides</h2>
          <p>Core 0.4.1 and Storage 0.5.1 include integration skills. In a project that uses either package, run the command below and select the relevant skills.</p>
          <pre><code>dart run skills@ get</code></pre>
          <p>Or share the <a href={`${repository}/blob/main/modules/core/dart-api/skills/omnix-core-dart/SKILL.md`}>Core guide</a> or <a href={`${repository}/blob/main/modules/storage/dart-api/skills/omnix-storage-dart/SKILL.md`}>Storage guide</a> directly with your coding agent.</p>
          <h3>Building an agent inside your app?</h3>
          <p>The <a href={`${repository}/tree/main/modules/agent`}>Agent preview</a> runs a model and tools in a loop. Your app provides callbacks and asks for approval before sensitive actions.</p>
        </section>

        <section className="docs-section" id="contribute">
          <span className="kicker">CONTRIBUTE</span><h2>Where to make a change</h2>
          <ul>
            <li><a href={`${repository}/tree/main/modules/core/dart-api/lib`}>Dart API</a> for the methods Flutter developers call.</li>
            <li><a href={`${repository}/tree/main/modules/core/c-api`}>C interface</a> for native handles, ownership and bindings.</li>
            <li><a href={`${repository}/tree/main/modules/core/rust/src/runtime`}>Rust runtime</a> for model selection and provider behavior.</li>
          </ul>
          <p>Read the <a href={`${repository}/blob/main/MODULE_STANDARD.md`}>module standard</a>, add a test for the behavior you changed and follow the <a href={`${repository}/blob/main/CONTRIBUTING.md`}>contribution guide</a>. Include your target and runtime in the pull request.</p>
        </section>

        <section className="docs-section" id="roadmap">
          <span className="kicker">OTHER TARGETS</span><h2>Linux, web and embedded</h2>
          <p>The published Dart packages do not yet provide a complete chat and storage setup on these targets. <a href={`${repository}/issues`}>Check open issues</a> or describe your target, architecture and runtime requirements.</p>
        </section>
      </article>
    </div>
  );
}
