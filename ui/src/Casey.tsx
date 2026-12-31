import type { CSSProperties, ReactNode } from "react";

const outline = "#1F2328";
const brass = "#F2C14E";
const blush = "#FF5A4A";
const tan = { light: "#D9955B", dark: "#B06B3A", handle: "#8A4F27", stitch: "#F7DEC0" };

function arm(bend: string, x?: number, y?: number): ReactNode {
  return (
    <>
      <path d={bend} stroke={outline} strokeWidth="4.5" />
      {x !== undefined && <circle cx={x} cy={y} r="5" fill={outline} />}
    </>
  );
}

const waves = arm("M24 72 Q8 68 10 50", 10, 47);
const hangs = arm("M24 82 Q10 90 13 102", 13, 104);
const lens = (
  <>
    {arm("M132 84 Q150 86 151 74")}
    <path d="M151 72 L157 60" stroke={outline} strokeWidth="8" />
    <circle cx="151" cy="76" r="5" fill={outline} />
    <circle cx="167" cy="38" r="23" fill="rgba(190,236,255,.6)" stroke={outline} strokeWidth="5" />
    <path d="M154 31 Q158 23 167 22" stroke="#fff" strokeWidth="3.5" />
    <circle cx="178" cy="48" r="2.5" fill="#fff" opacity=".8" />
  </>
);

function eye(x: number, y: number, r: number): ReactNode {
  return <circle cx={x} cy={y} r={r} fill={outline} />;
}

function line(bend: string, width: number, fill?: string): ReactNode {
  return <path d={bend} stroke={outline} strokeWidth={width} fill={fill} />;
}

/** `search` is the logo, with the lens. The rest are the moods of the chat. */
const poses = {
  search: { left: waves, right: lens, face: [eye(63, 49, 4.6), eye(93, 49, 4.6), line("M72 54 Q78 60 84 54", 3)] },
  wink: { left: waves, right: arm("M132 74 Q148 80 136 94"), face: [eye(63, 49, 4.6), line("M88 49 Q93 45 98 49", 3.4), line("M72 54 Q78 60 84 54", 3)] },
  joy: { left: waves, right: arm("M132 72 Q148 68 146 50", 146, 47), face: [line("M58 50 Q63 43.5 68 50 M88 50 Q93 43.5 98 50", 3.4), line("M71 54 Q78 64 85 54 Z", 2, outline)] },
  think: { left: hangs, right: arm("M132 74 Q148 80 136 94"), face: [eye(66, 46, 4.2), eye(96, 46, 4.2), line("M74 57 h9", 3)] },
  calm: { left: hangs, right: arm("M132 82 Q146 90 143 102", 143, 104), face: [line("M58 48 Q63 53 68 48 M88 48 Q93 53 98 48", 3.4), line("M73 55 Q78 59 83 55", 3)] },
};

export type Pose = keyof typeof poses;

export function Casey({ width, pose = "search" }: { width: number; pose?: Pose }) {
  const span = pose === "search" ? 194 : 158;
  const { left, right, face } = poses[pose];
  return (
    <svg
      viewBox={`0 4 ${span} 138`}
      width={width}
      height={Math.round((width * 138) / span)}
      aria-hidden="true"
      fill="none"
      strokeLinecap="round"
      strokeLinejoin="round"
      className="shrink-0 overflow-visible"
    >
      <ellipse cx="78" cy="134" rx="42" ry="5.5" fill="rgba(0,0,0,.16)" />
      <path d="M60 110 L58 127 h-7 M96 110 L98 127 h7" stroke={outline} strokeWidth="4.5" />
      {left}
      <rect x="60" y="10" width="36" height="15" rx="7.5" fill={tan.handle} stroke={outline} strokeWidth="4" />
      <g fill={brass} stroke={outline} strokeWidth="3.5">
        <rect x="59" y="20" width="10" height="12" rx="2.5" />
        <rect x="87" y="20" width="10" height="12" rx="2.5" />
      </g>
      <rect x="22" y="30" width="112" height="82" rx="17" fill={tan.dark} stroke={outline} strokeWidth="4" />
      <path d="M36 104 H120" stroke={tan.stitch} strokeWidth="2" strokeDasharray="4 4" opacity=".8" />
      <path d="M39 30 H117 Q134 30 134 47 V64 Q78 80 22 64 V47 Q22 30 39 30 Z" fill={tan.light} stroke={outline} strokeWidth="4" />
      <path d="M31 61 Q78 75 125 61" stroke={tan.stitch} strokeWidth="2" strokeDasharray="4 4" opacity=".9" />
      <path d="M31 44 Q31 37 38 37" stroke="#fff" strokeWidth="3.5" opacity=".7" />
      <rect x="70" y="66" width="16" height="18" rx="4" fill={brass} stroke={outline} strokeWidth="3.5" />
      <rect x="74.5" y="71" width="7" height="8" rx="2" fill="#FBE3A0" />
      <g fill={blush} opacity=".7">
        <ellipse cx="54" cy="57" rx="6.5" ry="3.8" />
        <ellipse cx="102" cy="57" rx="6.5" ry="3.8" />
      </g>
      {face}
      {right}
    </svg>
  );
}

const faceStates = { idle: "", open: "face-open", unread: "face-unread", working: "face-working" };

export type FaceState = keyof typeof faceStates;

/** The face that 1 chat wears for life. `face` is its number, from 0 to 11. */
export function Face({ face, size, state }: { face: number; size: number; state: FaceState }) {
  return (
    <span aria-hidden="true" className={`face ${faceStates[state]}`} style={{ "--hue": 15 + 30 * face } as CSSProperties}>
      <svg viewBox="0 0 64 64" width={size} height={size} fill="none" strokeLinecap="round">
        <circle cx="32" cy="32" r="27" fill="var(--skin)" stroke={outline} strokeWidth="3.2" />
        <g fill={blush} opacity=".5">
          <ellipse cx="13.6" cy="36" rx="5.1" ry="2.8" />
          <ellipse cx="50.4" cy="36" rx="5.1" ry="2.8" />
        </g>
        {eye(21, 29.5, 3.5)}
        {eye(43, 29.5, 3.5)}
        {line("M27 33.3 Q32 40 37 33.3", 2.6)}
      </svg>
    </span>
  );
}
