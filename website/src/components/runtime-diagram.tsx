import styles from "./runtime-diagram.module.css";

const plate = "M-178 -6 L-12 -89 Q0 -95 12 -89 L178 -6 Q190 0 178 6 L12 89 Q0 95 -12 89 L-178 6 Q-190 0 -178 -6Z";
const layers = [
  { id: "runtime", y: 344, label: "LiteRT-LM" },
  { id: "core", y: 232, label: "Omnix Core" },
  { id: "app", y: 120, label: "Your app" },
];

export function RuntimeDiagram() {
  return (
    <figure className={styles.figure}>
      <svg viewBox="0 0 540 480" role="img" aria-label="Your app calls Omnix Core, which runs a model locally using LiteRT-LM.">
        <defs>
          <linearGradient id="glass" x2="0.85" y2="1">
            <stop stopColor="#286070" stopOpacity=".75" />
            <stop offset=".52" stopColor="#0e222e" stopOpacity=".94" />
            <stop offset="1" stopColor="#123b47" />
          </linearGradient>
          <linearGradient id="edge">
            <stop stopColor="#286674" />
            <stop offset=".49" stopColor="#0c1d24" />
            <stop offset=".51" stopColor="#287181" />
            <stop offset="1" stopColor="#0d2028" />
          </linearGradient>
          <radialGradient id="light">
            <stop stopColor="#00ffff" stopOpacity=".46" />
            <stop offset="1" stopColor="#00ffff" stopOpacity="0" />
          </radialGradient>
          <path id="plate" d={plate} />
          <g id="chip">
            <path d="M-54 -42H54V42H-54Z" stroke="#73eff4" fill="#102c37" />
            {Array.from({ length: 9 }, (_, i) => (
              <path key={i} d={`M${i * 11 - 44} -48v-16l18 -18v-15 M${i * 11 - 44} 48v16l-18 18v15`} />
            ))}
          </g>
        </defs>
        <g transform="translate(208 0)" strokeLinejoin="round" fill="none">
          {layers.map(({ id, y, label }) => (
            <g key={id} transform={`translate(0 ${y})`}>
              <ellipse rx="210" ry="116" fill="url(#light)" opacity={id === "core" ? 1 : .32} />
              <path d="M-184 0v12q0 3 6 6l166 83q12 6 24 0l166 -83q6 -3 6 -6V0" fill="url(#edge)" stroke="#468797" />
              <use href="#plate" fill="url(#glass)" stroke={id === "core" ? "#00ffff" : "#70acba"} strokeWidth="1.5" />
              <use href="#plate" transform="scale(.93)" stroke="#5adce3" opacity=".35" />
              {id === "runtime" && (
                <g transform="matrix(1 .5 -1 .5 0 0)" stroke="#44a7b8">
                  <use href="#chip" />
                  <use href="#chip" transform="rotate(90)" />
                  <rect x="-34" y="-34" width="68" height="68" fill="#2d7180" />
                </g>
              )}
              {id === "core" && (
                <g transform="scale(1 .72)">
                  <path d="M0 0 C-118 -159 -118 159 0 0 S118 159 0 0" stroke="#00ffff" strokeWidth="8" className={styles.mark} />
                </g>
              )}
              {id === "app" && (
                <g transform="matrix(1 .5 -1 .5 0 0)" stroke="#80d6df" strokeWidth="2" strokeLinecap="round">
                  <rect x="-60" y="-44" width="120" height="88" rx="9" fill="#102832" />
                  <path d="M-60 -26H60M-49 -35h1m7 0h1m7 0h1M-42 -9H8M-42 4h76M-42 17H-8" />
                  <path d="M-42 30H18" stroke="#00ffff" strokeWidth="4" />
                </g>
              )}
              <path d="M104 43h84l18 -18h16" stroke="#6eabb6" />
              <circle cx="104" cy="43" r="3" fill="#6bfaff" />
              <text x="232" y="30" fill={id === "core" ? "#58ffff" : "#cae0e7"}>{label}</text>
            </g>
          ))}
          {[-142, 142].map(x => (
            <path key={x} d={`M${x} 147v208`} stroke="#5bf7ff" strokeDasharray="3 8" className={styles.signal} />
          ))}
        </g>
      </svg>
    </figure>
  );
}
