import { faculties } from "@/modules";
import { loopPath } from "./logos";
import styles from "./mind-map.module.css";

// Twice the radii of the brand mark. The two ellipses meet on the axes.
const stroke = 4.5;
const loopScale = 1.55;
const a = 246;
const b = 166;
const cross = Math.sqrt(2 / (1 / (a * a) + 1 / (b * b)));
const lobe = `M0 -${cross} A${a} ${b} 45 0 0 -${cross} 0 A${a} ${b} -45 0 1 0 -${cross}Z`;

const corners = {
  Agency: [-1, -1], Cognition: [1, -1],
  Knowledge: [-1, 1], Memory: [1, 1],
} as const;

export function MindMap() {
  return (
    <figure className={styles.map}>
      <svg viewBox="-290 -262 580 524" role="group" aria-label="Explore the four faculties of the Extended Mind">
        {faculties.map(({ name, question }) => {
          const [x, y] = corners[name];
          return (
            <a key={name} href={`#${name.toLowerCase()}`} aria-label={`${name}. ${question}`}>
              <path className={styles.region} d={lobe} transform={`scale(${-x} ${-y})`} />
              <g transform={`scale(${x} ${y}) translate(137 137)`} className={styles.marker}>
                <path d="M0 0L56 56V72" stroke="#94bdc4" />
                <circle r="13" fill="var(--bg-deep)" stroke="currentColor" />
                <circle r="5" fill="currentColor" />
              </g>
              <text x={193 * x} y={228 * y + 7} textAnchor="middle">{name}</text>
            </a>
          );
        })}
        <g fill="none" pointerEvents="none" stroke="#42dce5" strokeWidth={stroke}>
          {[45, -45].map(angle => (
            <ellipse key={angle} rx={a} ry={b} transform={`rotate(${angle})`} />
          ))}
        </g>
        <g transform={`scale(${loopScale}) translate(-150 -150)`} className={styles.loop}
          strokeWidth={stroke * 1.5 / loopScale} aria-hidden="true">
          <path d={loopPath} opacity=".25" />
          <path d={loopPath} pathLength="100" strokeDasharray="24 76" className={styles.trail} />
        </g>
      </svg>
    </figure>
  );
}
