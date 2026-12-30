import type { Metadata } from "next";

export const metadata: Metadata = {
  title: "Nexus",
  description: "Build local and wide AI networks with Omnix Nexus and A2A.",
};

export default function Nexus() {
  return (
    <div className="shell">
      <section className="docs-section">
        <h1>Omnix Nexus</h1>
        <p>Connect independently run assistants. Nexus links A2A messages, tasks, and results to your application’s transport, identity, and access policies.</p>
        <div className="docs-callout">
          <a href="#lain">Local AI Networks</a><span aria-hidden="true">·</span><a href="#wain">Wide AI Networks</a>
        </div>
      </section>
      <section className="docs-section" id="lain">
        <h2>Local AI Networks</h2>
        <p>A Local AI Network (LAIN) connects assistants over the network you already have at home or at work. Each assistant can run its own model and respond to peers it is configured to accept.</p>
        <div className="docs-callout"><strong>Android phone</strong><span>⇄</span><strong>Windows PC on the same LAN</strong></div>
        <p>For example, pair a phone and PC on the same network. Ask the user to approve the connection before forwarding a request to the PC.</p>
      </section>
      <section className="docs-section" id="wain">
        <h2>Wide AI Networks</h2>
        <p>A Wide AI Network (WAIN) connects assistants across separate networks. A phone on mobile data can send a question to a paired PC at home. The PC runs its local model and streams the answer back.</p>
        <div className="docs-callout"><strong>Android on mobile data</strong><span>⇄</span><strong>Windows on Wi-Fi</strong></div>
        <p>Keep the receiving agent online and restrict access to approved peers. Both devices need internet access. Nexus can use an Iroh relay when a direct path is unavailable.</p>
      </section>
      <section className="docs-section">
        <h2>Build with Nexus</h2>
        <p>The receiving application determines which requests it will accept and what data or tools it exposes. Compatible clients can also communicate through a reachable A2A endpoint, subject to the receiver’s authentication and access policy.</p>
        <p>Install the Rust server starter with Cargo, or download the editable project from the <a href="https://github.com/omniecosystem/omnix/releases/tag/nexus-v0.1.0">Nexus A2A SDK release</a>.</p>
        <ul>
          <li><a href="https://github.com/omniecosystem/omnix/tree/main/examples/public-a2a-agent">Build and deploy a public A2A agent</a></li>
          <li><a href="https://github.com/omniecosystem/omnix/tree/main/modules/nexus/rust/transport">Run the two-peer Iroh walkthrough</a></li>
          <li><a href="https://a2a-protocol.org/latest/">Read the A2A specification</a></li>
        </ul>
      </section>
    </div>
  );
}