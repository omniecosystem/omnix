"use client";

import { useState } from "react";
import styles from "./runtime-diagram.module.css";

export function RuntimeDiagram() {
  const [paused, setPaused] = useState(false);

  return <figure className={styles.figure} data-paused={paused}>
    <div className={styles.board} role="img" aria-label="The host sends a prompt to Omnix Core, which runs a local model and streams the reply back.">
      <div className={styles.request}><span>HOST APP</span><strong>Send a prompt</strong></div>
      <div className={styles.inbound}><i /></div>
      <div className={styles.core}><span>OMNIX CORE</span><strong>Run the local model</strong><small>LiteRT-LM</small></div>
      <div className={styles.outbound}><i /><i /><i /></div>
      <div className={styles.reply}><span>HOST APP</span><strong>Stream the reply</strong><div className={styles.tokens}><i /><i /><i /></div></div>
    </div>
    <figcaption>
      <span>One local inference turn, illustrated.</span>
      <button type="button" onClick={() => setPaused(value => !value)}>
        {paused ? "Resume animation" : "Pause animation"}
      </button>
    </figcaption>
  </figure>;
}
