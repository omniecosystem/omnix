import { faculties } from "@/modules";
import { loopPath } from "./logos";
import styles from "./mind-map.module.css";

// Twice the radii of the brand mark. The two ellipses meet on the axes.
const a = 246;
const b = 166;
const cross = Math.sqrt(2 / (1 / (a * a) + 1 / (b * b)));
const lobe = `M0 -${cross} A${a} ${b} 45 0 0 -${cross} 0 A${a} ${b} -45 0 1 0 -${cross}Z`;

const corners = {
  Memory: [-1, -1], Knowledge: [1, -1], Agency: [-1, 1], Cognition: [1, 1],
} as const;

export function MindMap() {
  return (
    <figure className={styles.map}>
      <svg viewBox="-290 -262 580 524" role="group" aria-label="Explore the four faculties of the Extended Mind">
        <defs>
          <pattern id="mind-dots" width="9" height="9" patternUnits="userSpaceOnUse">
            <circle cx="4.5" cy="4.5" r="1.1" fill="#71e7ef" />
          </pattern>
        </defs>
        {faculties.map(({ name, question }) => {
          const [x, y] = corners[name];
          return (
            <a key={name} href={`#${name.toLowerCase()}`} aria-label={`${name}. ${question}`}>
              <g className={styles.breathe}>
                <g transform={`scale(${-x} ${-y})`}>
                  <path className={styles.dots} d={lobe} fill="url(#mind-dots)" />
                  <path className={styles.region} d={lobe} />
                </g>
              </g>
              <text x={193 * x} y={228 * y + 7} textAnchor="middle">{name}</text>
            </a>
          );
        })}
        <g className={styles.breathe} fill="none" pointerEvents="none" stroke="#42dce5" strokeWidth="1.6">
          {[45, -45].map(angle => (
            <ellipse key={angle} rx={a} ry={b} transform={`rotate(${angle})`} />
          ))}
        </g>
        <g transform="scale(1.55) translate(-150 -150)" className={styles.loop} aria-hidden="true">
          <path d={loopPath} />
          <path d={loopPath} pathLength="100" className={styles.trace} />
        </g>
      </svg>
    </figure>
  );
}
