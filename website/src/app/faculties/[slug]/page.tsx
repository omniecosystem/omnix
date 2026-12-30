import Link from "next/link";
import { notFound } from "next/navigation";
import { faculties, repository } from "@/modules";
import { ModuleIcon } from "@/components/module-icon";
import styles from "./page.module.css";

const guides = {
  Agency: {
    prompt: "Remind me to send the draft on Friday.",
    steps: [
      ["Propose", "A model suggests a reminder. The app checks that a calendar tool is available and asks for a time if the request is incomplete."],
      ["Confirm", "Show the title, date, time and destination calendar. Let the person edit or cancel before the app calls the tool."],
      ["Recover", "Save the returned event ID. If the app restarts, check whether the reminder already exists before retrying."],
    ],
    boundary: "The agent and workflow modules are previews. Your app supplies the calendar integration, permission checks and scheduling. A saved checkpoint alone cannot prevent duplicate calendar events.",
    links: [
      ["Tool calls", `${repository}/tree/main/modules/agent`],
      ["Workflow recovery", `${repository}/tree/main/modules/workflow`],
    ],
  },
  Cognition: {
    prompt: "Summarize our decision in one sentence.",
    steps: [
      ["Prepare", "Give the model the question and the relevant meeting excerpt. Keep unrelated notes out of the prompt."],
      ["Reason", "A compatible runtime runs the model on the device. The app can show the reply as it arrives and let the person stop it."],
      ["Follow up", "Keep the conversation open for the next question. Reuse the loaded model for a separate conversation with its own context."],
    ],
    boundary: "The model determines the quality of the answer. The runtime must support its format, and the device needs enough memory to run it. Show the source passage so the reader can check the summary.",
    links: [
      ["Run a local model", "/docs/core"],
      ["Check platform support", "/docs#status"],
    ],
  },
  Knowledge: {
    prompt: "Where did we agree to send the draft on Friday?",
    steps: [
      ["Index", "Split the notes into passages. Keep a reference to the meeting and the position of each passage in the original document."],
      ["Retrieve", "Use the same embedding profile for the question and the index. Search only the documents the person is allowed to read."],
      ["Cite", "Return the matching text and its source alongside the answer. If there is no supporting passage, say so."],
    ],
    boundary: "The Rust and Windows C SDKs support local text indexing and retrieval. Your application supplies the documents and embedding provider. Indexing a note does not retrain the model.",
    links: [
      ["Rust example", `${repository}/tree/main/examples/knowledge-rust`],
      ["Indexing guide", `${repository}/tree/main/modules/knowledge`],
    ],
  },
  Memory: {
    prompt: "Pick up where we left off yesterday.",
    steps: [
      ["Save", "When a reply finishes, save a conversation snapshot under its thread ID. Use an app-private location for the database."],
      ["Resume", "Load the same model and restore the saved history into a fresh conversation. Keep different threads separate."],
      ["Forget", "When someone deletes a thread, remove its saved history and any associated search entries. Tell them what remains in backups."],
    ],
    boundary: "SQLite stores records. Qdrant Edge adds optional vector search. Your app decides what to remember, how long to keep it and how to protect it. The default SQLite file is unencrypted.",
    links: [
      ["Save a conversation", "/docs#storage"],
      ["SQLite and vector examples", "https://pub.dev/packages/omnix_storage"],
    ],
  },
} as const;

export function generateStaticParams() {
  return faculties.map(({ name }) => ({ slug: name.toLowerCase() }));
}

type Props = PageProps<"/faculties/[slug]">;

async function getFaculty(params: Props["params"]) {
  const { slug } = await params;
  const faculty = faculties.find(item => item.name.toLowerCase() === slug);
  if (!faculty) notFound();
  return faculty;
}

export async function generateMetadata({ params }: Props) {
  const { name, detail } = await getFaculty(params);
  return { title: name, description: detail };
}

export default async function FacultyPage({ params }: Props) {
  const { name, implementation } = await getFaculty(params);
  const guide = guides[name];
  return (
    <article className={`shell ${styles.guide}`}>
      <Link className="eyebrow" href={`/#${name.toLowerCase()}`}>← FOUR FACULTIES</Link>
      <h1>{name} <ModuleIcon name={implementation[0]} /></h1>
      <blockquote>“{guide.prompt}”</blockquote>
      <ol>
        {guide.steps.map(([step, text]) => (
          <li key={step}><h2>{step}</h2><p>{text}</p></li>
        ))}
      </ol>
      <div className="notice">
        <strong>For developers</strong>
        <p>{guide.boundary}</p>
      </div>
      <div className="hero-actions">
        {guide.links.map(([label, href]) => <Link className="button quiet" key={href} href={href}>{label} {href.startsWith("/") ? "→" : "↗"}</Link>)}
      </div>
      <div className={styles.related}>
        {faculties.filter(item => item.name !== name).map(item =>
          <Link key={item.name} href={`/faculties/${item.name.toLowerCase()}`}>{item.name} →</Link>
        )}
      </div>
    </article>
  );
}
