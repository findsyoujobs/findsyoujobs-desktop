const outline = "#1F2328";
const brass = "#F2C14E";
const blush = "#FF5A4A";
const tan = { light: "#D9955B", dark: "#B06B3A", handle: "#8A4F27", stitch: "#F7DEC0" };

function Glass() {
  return (
    <>
      <path d="M132 84 Q150 86 151 74" stroke={outline} strokeWidth="4.5" />
      <path d="M151 72 L157 60" stroke={outline} strokeWidth="8" />
      <circle cx="151" cy="76" r="5" fill={outline} />
      <circle cx="167" cy="38" r="23" fill="rgba(190,236,255,.6)" stroke={outline} strokeWidth="5" />
      <path d="M154 31 Q158 23 167 22" stroke="#fff" strokeWidth="3.5" />
      <circle cx="178" cy="48" r="2.5" fill="#fff" opacity=".8" />
    </>
  );
}

/** Casey looks for jobs with a glass in hand. A calm one rests, with both arms down. */
export function Casey({ width, isCalm = false }: { width: number; isCalm?: boolean }) {
  const room = isCalm ? 158 : 194;
  return (
    <svg
      viewBox={`0 4 ${room} 138`}
      width={width}
      height={Math.round((width * 138) / room)}
      aria-hidden="true"
      fill="none"
      strokeLinecap="round"
      strokeLinejoin="round"
      className="shrink-0 overflow-visible"
    >
      <ellipse cx="78" cy="134" rx="42" ry="5.5" fill="rgba(0,0,0,.16)" />
      <g stroke={outline} strokeWidth="4.5">
        <path d="M60 110 L58 127 h-7 M96 110 L98 127 h7" />
        <path d={isCalm ? "M24 82 Q10 90 13 102 M132 82 Q146 90 143 102" : "M24 72 Q8 68 10 50"} />
      </g>
      <g fill={outline}>
        <circle cx={isCalm ? 13 : 10} cy={isCalm ? 104 : 47} r="5" />
        {isCalm && <circle cx="143" cy="104" r="5" />}
      </g>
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
      {isCalm ? (
        <path d="M58 48 Q63 53 68 48 M88 48 Q93 53 98 48" stroke={outline} strokeWidth="3.4" />
      ) : (
        <g fill={outline}>
          <circle cx="63" cy="49" r="4.6" />
          <circle cx="93" cy="49" r="4.6" />
        </g>
      )}
      <path d={isCalm ? "M73 55 Q78 59 83 55" : "M72 54 Q78 60 84 54"} stroke={outline} strokeWidth="3" />
      {!isCalm && <Glass />}
    </svg>
  );
}
