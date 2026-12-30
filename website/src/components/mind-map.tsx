import { faculties } from "@/modules";
import { loopPath } from "./logos";
import styles from "./mind-map.module.css";

// Twice the radii of the brand mark. The two ellipses meet on the axes.
const a = 246;
const b = 166;
const cross = Math.sqrt(2 / (1 / (a * a) + 1 / (b * b)));
const arc = (angle: number, sweep: number) => `A${a} ${b} ${angle} 0 ${sweep}`;
const lobe = `M0 -${cross} ${arc(45, 0)} -${cross} 0 ${arc(-45, 1)} 0 -${cross}Z`;
const center = `M0 -${cross} ${arc(45, 1)} ${cross} 0 ${arc(-45, 1)} 0 ${cross}
  ${arc(45, 1)} -${cross} 0 ${arc(-45, 1)} 0 -${cross}Z`;

const corners = {
  Memory: [-1, -1], Knowledge: [1, -1], Agency: [-1, 1], Nexus: [1, 1],
} as const;

function Branch() {
  return (
    <g pointerEvents="none" fill="none" stroke="#4edbdf" strokeWidth="1.2">
      <path d="M-46 -26Q-72 -33 -88 -78T-137 -137 M-106 -112Q-110 -145 -89 -172 M-84 -68Q-128 -58 -166 -95 M-103 -106Q-80 -122 -64 -146 M-125 -79L-152 -69" opacity=".52" />
      {[[89,172],[64,146],[166,95],[152,69],[84,68],[106,112]].map(([x,y]) => (
        <circle key={x} cx={-x} cy={-y} r="2.7" fill="#81ffff" />
      ))}
      <path className={styles.travel} d="M-46 -26Q-72 -33 -88 -78T-137 -137" pathLength="100" />
      <circle cx="-137" cy="-137" r="13" />
      <circle cx="-137" cy="-137" r="6" fill="#89ffff" className={styles.light} />
      <path d="M-148 -148L-198 -198V-212" stroke="#82b9c0" />
    </g>
  );
}

export function MindMap() {
  return (
    <figure className={styles.map}>
      <svg viewBox="-290 -262 580 524" role="group" aria-label="Explore the five faculties of the Extended Mind">
        <defs>
          <radialGradient id="mind-light">
            <stop stopColor="#00ffff" stopOpacity=".18" />
            <stop offset="1" stopColor="#00ffff" stopOpacity="0" />
          </radialGradient>
          <pattern id="mind-dots" width="10" height="10" patternUnits="userSpaceOnUse">
            <circle cx="5" cy="5" r=".9" fill="#71d6dd" opacity=".32" />
          </pattern>
        </defs>
        <circle r="257" fill="url(#mind-light)" />
        {faculties.map(({ name, question }) => {
          const central = name === "Cognition";
          const [x, y] = central ? [0, 0] : corners[name];
          return (
            <a key={name} href={`#${name.toLowerCase()}`} aria-label={`${name}. ${question}`}>
              {central ? (
                <>
                  <path className={styles.region} d={center} />
                  <path d={loopPath} transform="scale(1.42) translate(-150 -159)" className={styles.loop} />
                </>
              ) : (
                <g transform={`scale(${-x} ${-y})`}>
                  <path d={lobe} fill="url(#mind-dots)" />
                  <path className={styles.region} d={lobe} />
                  <Branch />
                </g>
              )}
              <text x={198 * x} y={central ? 58 : 234 * y + 7} textAnchor="middle">{name}</text>
            </a>
          );
        })}
        <g fill="none" pointerEvents="none" className={styles.rings}>
          {[45,-45].map(angle => (
            <ellipse key={angle} rx={a} ry={b} transform={`rotate(${angle})`} pathLength="1" />
          ))}
        </g>
      </svg>
    </figure>
  );
}
