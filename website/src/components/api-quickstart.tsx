"use client";

import { useId, useState } from "react";
import type { KeyboardEvent } from "react";
import styles from "./api-quickstart.module.css";

const repo = "https://github.com/omniecosystem/omnix";
const examples = [
  {
    label: "Dart",
    file: "bin/chat.dart",
    setup: "Use ask in Flutter. For a Windows console, pass the full model path to dart run bin/chat.dart.",
    source: "https://pub.dev/packages/omnix_core",
    code: `import 'dart:io';

import 'package:omnix_core/omnix_core.dart';

Future<void> main(List<String> args) async {
  final path = File(args.single).absolute.path;
  await for (final chunk in ask(path, 'Say hello.')) {
    stdout.write(chunk);
  }
  stdout.writeln();
}

Stream<String> ask(String modelPath, String question) async* {
  final model = await OmnixCore().loadModel(modelPath: modelPath);
  try {
    final chat = await model.startConversation();
    try {
      yield* chat.sendStream(question);
    } finally {
      await chat.close();
    }
  } finally {
    await model.close();
  }
}`,
  },
  {
    label: "C / C++",
    file: "main.cpp",
    setup: "Windows x64 · Install the Core C SDK and link its MSVC import library.",
    source: `${repo}/tree/main/examples/windows-c`,
    code: `// With an open conversation and an initialized cancellation handle.
const char prompt[] = "Say hello.";
const OmnixPart input{
    OMNIX_TEXT,
    reinterpret_cast<const uint8_t*>(prompt),
    sizeof(prompt) - 1
};
auto status = omnix_conversation_send(
    conversation, &input, 1, cancellation,
    print_delta, nullptr, &error
);`,
  },
  {
    label: "Kotlin",
    file: "LocalChat.kt",
    setup: "Android ARM64 · Add the Kotlin AAR and the pinned LiteRT-LM runtime. Call from a worker thread.",
    source: `${repo}/tree/main/examples/android-kotlin`,
    code: `OmnixRuntime(RuntimeConfiguration()).use { runtime ->
    val config = ConversationConfiguration(modelPath)
    runtime.openConversation(config).use { chat ->
        chat.send("Say hello.") { event ->
            if (event.kind == ConversationEvent.Kind.TEXT) {
                print(event.text.orEmpty())
            }
            true
        }
    }
}`,
  },
  {
    label: "Rust",
    file: "main.rs",
    setup: "Cargo source integration · Select the litertlm feature and provide a compatible runtime.",
    source: `${repo}/blob/main/modules/core/rust/examples/litertlm_chat.rs`,
    code: `// With a model loaded through Core's RuntimeRegistry.
let mut conversation = model.start_conversation(ConversationOptions {
    thinking: false,
    system_prompt: Some("Answer briefly.".into()),
    max_output_tokens: 128,
    sampling: None,
})?;

println!("{}", conversation.send("Say hello.")?);`,
  },
];

export function ApiQuickstart() {
  const id = useId();
  const [selected, setSelected] = useState(0);

  function selectWithKeyboard(event: KeyboardEvent<HTMLButtonElement>, index: number) {
    const destinations: Partial<Record<string, number>> = {
      ArrowLeft: (index + examples.length - 1) % examples.length,
      ArrowRight: (index + 1) % examples.length,
      Home: 0,
      End: examples.length - 1,
    };
    const next = destinations[event.key];
    if (next === undefined) return;
    event.preventDefault();
    setSelected(next);
    event.currentTarget.parentElement?.querySelectorAll("button")[next]?.focus();
  }

  return <div className={styles.card}>
    <div className={styles.tabs} role="tablist" aria-label="Omnix APIs">
      {examples.map((item, index) => <button
        key={item.label}
        type="button"
        id={`${id}-tab-${index}`}
        role="tab"
        aria-selected={selected === index}
        aria-controls={`${id}-panel-${index}`}
        tabIndex={selected === index ? 0 : -1}
        onClick={() => setSelected(index)}
        onKeyDown={event => selectWithKeyboard(event, index)}
      >{item.label}</button>)}
    </div>
    {examples.map((item, index) => <div
      key={item.label}
      id={`${id}-panel-${index}`}
      role="tabpanel"
      aria-labelledby={`${id}-tab-${index}`}
      hidden={selected !== index}
    >
      <div className={styles.file}>{item.file}</div>
      <pre tabIndex={0} className={styles.code}><code>{item.code}</code></pre>
      <div className={styles.details}><p>{item.setup}</p><a href={item.source}>Full example <span aria-hidden="true">↗</span></a></div>
    </div>)}
  </div>;
}
