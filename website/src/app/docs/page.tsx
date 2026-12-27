import type { Metadata } from "next";
import { ApiQuickstart } from "@/components/api-quickstart";

export const metadata: Metadata = {
  title: "Documentation",
  description: "Build an Extended Mind with independent Omnix modules.",
};

const install = `flutter pub add omnix_core
# Optional local history
flutter pub add omnix_storage`;

const runtime = `Host app / service
    → Omnix API (Rust, Dart, C or Kotlin)
    → Selected Rust modules
    → Native runtime / database / protocol`;

const moduleRows = [
  ["Core", "Model execution, streamed text, cancellation, embeddings", "SDK available"],
  ["Storage", "SQLite records and Qdrant vectors", "SDK available"],
  ["Agent", "Model/tool loop, skills and host callbacks", "Native preview"],
  ["Workflow", "Durable steps, retry rules, results and recovery; host-owned triggers", "Native preview"],
  ["Knowledge", "Profile-bound indexes, attributed retrieval", "Rust and Windows C SDKs"],
  ["Nexus", "Public and paired A2A exchange; experimental Matter", "A2A SDK available"],
];

export default function DocsPage() {
  return (
    <div className="docs-layout shell">
      <aside className="docs-nav" aria-label="Documentation sections">
        <span>DOCUMENTATION</span>
        <a href="#overview">Overview</a><a href="#getting-started">Getting started</a><a href="#developer-path">Source integration</a><a href="#architecture">Architecture</a><a href="#extensions">Developer extensions</a><a href="#modules">Modules</a><a href="#status">Release status</a><a href="#roadmap">Roadmap</a>
      </aside>
      <article className="docs-content">
        <header className="docs-hero" id="overview">
          <p className="eyebrow"><span className="pulse" /> OMNIX SDKs</p>
          <h1>Build with Omnix.</h1>
          <p>Omnix is an Extended Mind for a device. Its open-source Rust modules let applications interpret requests locally, use information a person chooses to share and act through tools that person authorizes.</p>
        </header>

        <section className="docs-section" id="getting-started">
          <span className="kicker">01 / GETTING STARTED</span><h2>Install a Core SDK</h2>
          <p>Both samples can fetch and verify the pinned LiteRT-LM CPU runtime during the build. For your first text turn, download the tested <a href="https://huggingface.co/litert-community/gemma-4-E2B-it-litert-lm/blob/main/gemma-4-E2B-it.litertlm">Gemma 4 E2B CPU model</a> (2.59 GB).</p>
          <ul>
            <li><strong>Windows x64.</strong> Download the <a href="https://github.com/omniecosystem/omnix/releases/download/v0.1.0/omnix-core-0.1.0-windows-x64.zip">Core C SDK ZIP</a> and verify its <a href="https://github.com/omniecosystem/omnix/releases/download/v0.1.0/omnix-core-0.1.0-windows-x64.zip.sha256">SHA-256</a>. The ZIP includes a CMake sample that streams a text reply.</li>
            <li><strong>Android ARM64.</strong> Download the <a href="https://github.com/omniecosystem/omnix/releases/download/v0.1.0/omnix-kotlin-0.1.0-android-arm64.aar">Kotlin AAR</a> and verify its <a href="https://github.com/omniecosystem/omnix/releases/download/v0.1.0/omnix-kotlin-0.1.0-android-arm64.aar.sha256">SHA-256</a>. The <a href="https://github.com/omniecosystem/omnix/tree/main/examples/android-kotlin">Android example</a> shows how to load a model and stream a reply.</li>
          </ul>
          <p>Find toolchain requirements and build commands in the <a href="https://github.com/omniecosystem/omnix/blob/v0.1.0/tool/sdk/README.md">SDK installation guide</a>.</p>
          <ApiQuickstart />
          <p><a href="https://github.com/omniecosystem/omnix/tree/main/examples">Browse all examples in the repository</a>.</p>
          <h3>Add the Flutter packages</h3>
          <p>Add Core to your Flutter project and supply a compatible model. See the <a href="https://pub.dev/packages/omnix_core">Core guide</a> for platform requirements and a streaming example.</p>
          <pre><code>{install}</code></pre>
          <p>Core runtimes, Storage backends and Nexus protocols are explicitly selected. Rust modules can be consumed independently of their Flutter bindings.</p>
          <pre><code>{runtime}</code></pre>
        </section>

        <section className="docs-section" id="developer-path">
          <span className="kicker">SOURCE INTEGRATION</span><h2>Native control. Approachable APIs.</h2>
          <p>Rust developers can add <code>omnix-core</code> or <code>omnix-storage</code> directly with Cargo.</p>
          <p>Dart and Flutter apps import individual packages. Each package owns its native build hook. The app owns the interface, permissions and data paths.</p>
          <p>Use Core for a first conversation. Add Storage to save messages between sessions.</p>
          <div className="notice"><strong>The API promise</strong><p>Choose your capabilities, receive streaming events and control resource lifecycles through explicit APIs. Unsupported operations return clear errors. Pre-1.0 module APIs and storage formats can still evolve. Check the runtime and platform notes when planning your integration.</p></div>
        </section>

        <section className="docs-section" id="architecture">
          <span className="kicker">02 / ARCHITECTURE</span><h2>Clear contracts, replaceable internals</h2>
          <div className="docs-callout"><strong>Host application</strong><span>&#8594;</span><strong>Omnix API</strong><span>&#8594;</span><strong>Provider adapters</strong><span>&#8594;</span><strong>Model runtime</strong></div>
          <p>Public Dart contracts are handwritten, so you can use them without working with generated bridge code. Rust-only applications have no Flutter dependency. Core runs models, Workflow manages durable tasks, and Nexus checks remote authority before dispatch.</p>
        </section>

        <section className="docs-section" id="extensions">
          <span className="kicker">DEVELOPER GUIDE</span><h2>Give an agent tools</h2>
          <p>Embed Omnix in your application, service or device. Supply capabilities through public tool definitions and host callbacks, select skill instructions and grant access explicitly. Rust owns the agent loop; your host owns OS integration, consent and the interface. You do not need to understand generated bridge code or internal orchestration.</p>
          <p>The Agent source preview supports tools and skills. Your host decides which actions need approval. Skill instructions grant no permissions.</p>
          <p>Build an end-user experience like OmniAsk, or embed Omnix in your own product. If your app accepts resources from Omnies or another catalog, validate their compatibility and request any required permissions in your host. Neither OmniAsk nor an Omnies account is required to embed Omnix.</p>
          <div className="notice"><strong>Integration notes</strong><p>You can combine media input and tools when your chosen model and runtime support them. Rust handles validation, execution bounds and session state; your host supplies callbacks, storage configuration, permissions and OS services. Background execution is subject to the target operating system&apos;s limits.</p></div>
        </section>

        <section className="docs-section" id="modules">
          <span className="kicker">03 / MODULES</span><h2>Capability boundaries</h2>
          <p>Select the capabilities your application needs. Each module can be used independently or combined in your application.</p>
          <div className="module-table">
            {moduleRows.map(([name, responsibility, state]) => <div key={name}><strong>{name}</strong><span>{responsibility}</span><em>{state}</em></div>)}
          </div>
        </section>

        <section className="docs-section" id="roadmap">
          <span className="kicker">PLATFORM ROADMAP</span><h2>Beyond the current native integrations.</h2>
          <p>Linux and browsers are future OmniAsk targets. Planned browser integrations include JavaScript or WebAssembly model runtimes, with LiteRT-LM and llama.cpp as candidate paths, plus browser-compatible storage and networking.</p>
          <p>Apple Silicon macOS and ARM64 iOS have a LiteRT-LM CPU text profile for Flutter. Test memory use on a physical iPhone before shipping.</p>
          <p>Nexus can run independently of Omnix Core. A2A handles the exchange of requests and results. The host configures endpoint exposure, identity and permissions. Paired agents can communicate across networks through Iroh. <a href="/nexus">Explore Nexus and AI networks</a>.</p>
          <p>Run the <a href="https://github.com/omniecosystem/omnix/tree/main/modules/omnix_nexus/rust/transport">two-peer Iroh walkthrough</a> to see a streamed A2A reply across two peers. It uses two local peers and a scripted answer, so it needs no model download.</p>
        </section>

        <section className="docs-section" id="status">
          <span className="kicker">04 / RELEASE STATUS</span><h2>Supported integrations</h2>
          <p>The Windows C and Android Kotlin SDKs were tested with streamed Gemma 4 E2B text on CPU. Android qualification also verified a follow-up in the same conversation on an ARM64 device running Android 13. Other combinations depend on your model, runtime and device.</p>
          <div className="module-table">
            <div><strong>Android</strong><span>Use LiteRT-LM for local text conversations on supported ARM64 devices. OS permissions and background limits still apply.</span><em>Kotlin SDK</em></div>
            <div><strong>Windows</strong><span>Try native examples for LiteRT-LM and llama.cpp text generation, persistence and retrieval. Model and accelerator compatibility varies.</span><em>Core C SDK</em></div>
            <div><strong>CPU / GPU</strong><span>Select a backend where your runtime supports it. GPU availability and performance depend on your device. General NPU support is not yet available.</span><em>Device-dependent</em></div>
            <div><strong>Other targets</strong><span>iOS, macOS, Linux, web and embedded integrations are not currently supported end to end. Follow the platform roadmap for future availability.</span><em>Future integrations</em></div>
            <div><strong>Knowledge</strong><span><a href="https://github.com/omniecosystem/omnix/releases/tag/knowledge-v0.1.0">Install the Knowledge SDK</a> for local text indexing and retrieval with source attribution.</span><em>Rust and Windows x64 C</em></div>
            <div><strong>Nexus</strong><span><a href="/nexus">Install the Rust A2A SDK</a> to host a public agent. Matter controller adapters remain in preview.</span><em>A2A SDK available</em></div>
          </div>
          <div className="notice"><strong>Plan your integration</strong><p>Find build prerequisites, runtime compatibility notes and tested configurations in the repository. <a href="https://github.com/omniecosystem/omnix/tree/main/doc" target="_blank" rel="noopener noreferrer" title="Opens in a new tab">Explore the technical documentation</a>.</p></div>
        </section>
      </article>
    </div>
  );
}
