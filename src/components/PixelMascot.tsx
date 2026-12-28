export type MascotMood = "happy" | "warn" | "critical" | "sleep" | "cheer";
interface Props {
  providerId: string;
  mood?: MascotMood;
  size?: number;
  className?: string;
  working?: boolean;
}

// Every assistant shares a 20 × 20 grid. Paths use integer cells so the
// expression still reads when the app is collapsed to a single row.
const colors: Record<string, [string, string, string]> = {
  claude: ["#ff9474", "#cc594c", "#ffd9b3"],
  codex: ["#70dbb7", "#389e91", "#dcfff2"],
  antigravity: ["#77bcff", "#4c74c0", "#e2faff"],
  gemini: ["#c1a0fc", "#8b69cb", "#ffe6ad"],
  grok: ["#545772", "#36354b", "#85829d"],
  copilot: ["#efb357", "#c78343", "#ffe8b3"],
  room: ["#ffcd83", "#df8858", "#fff4d9"],
};
export function PixelMascot({
  providerId: id,
  mood = "happy",
  size = 28,
  className = "",
  working,
}: Props) {
  const [base, shade, shine] = colors[id] ?? colors.room;
  const ink = "#312d49";
  const cat = id === "grok" || id === "gemini" || id === "room";
  const bot = id === "codex";
  const dog = id === "copilot";
  const bird = id === "antigravity";
  const crab = id === "claude";
  const eyes = bot ? "#80ffcb" : id === "grok" ? "#fff3ca" : ink;
  return (
    <svg
      viewBox="0 0 20 20"
      width={size}
      height={size}
      shapeRendering="crispEdges"
      className={"sprite " + className + (working ? " busy" : "")}
      aria-hidden="true"
      fill={ink}
    >
      {cat && (
        <>
          <path d="M3 7V2h3v1h1v1h1v2h4V4h1V3h1V2h3v5Z" />
          <path fill={base} d="M4 7V3h2v1h1v3Zm9 0V4h1V3h2v4Z" />
          <path fill="#ff9c9c" d="M5 4h1v1h1v2H5Zm10 0h-1v1h-1v2h2Z" />
        </>
      )}
      {bot && (
        <>
          <path d="M8 1h4v3h-1v2H9V4H8Z" />
          <path fill="#ffc653" d="M9 2h2v1H9Z" />
          <path d="M0 8h20v5H0Z" />
          <path fill={shade} d="M1 9h18v3H1Z" />
        </>
      )}
      {bird && (
        <>
          <path d="M6 2h3v1h2V2h3v2h-1v2H7V4H6Z" />
          <path fill={shine} d="M7 3h2v1h3V3h1v1h-1v2H8V4H7Z" />
        </>
      )}
      {crab && (
        <>
          <path d="M0 7h2v1h2v6H1v-1H0Zm20 0h-2v1h-2v6h3v-1h1Z" />
          <path fill={base} d="M1 9h2v4H2v-1H1Zm18 0h-2v4h1v-1h1Z" />
          <path d="M5 3h3v2H5Zm7 0h3v2h-3Z" />
        </>
      )}
      {dog && (
        <>
          <path d="M2 4h5v9H4v2H1v-1H0V7h1V5h1Zm16 0h-5v9h3v2h3v-1h1V7h-1V5h-1Z" />
          <path
            fill="#a76247"
            d="M2 6h3v7H4v1H2v-1H1V8h1Zm16 0h-3v7h1v1h2v-1h1V8h-1Z"
          />
        </>
      )}
      <path d="M5 4h10v1h2v1h1v1h1v7h-1v1h-1v1h-2v2h-1v1h-3v-1H9v1H6v-1H5v-2H3v-1H2v-1H1V7h1V6h1V5h2Z" />
      <path
        fill={shade}
        d="M5 5h10v1h2v1h1v7h-2v1h-2v3h-2v-1H8v1H6v-3H4v-1H2V7h1V6h2Z"
      />
      <path fill={base} d="M5 5h10v1h2v1h1v5h-1v1h-2v1H5v-1H3v-1H2V7h1V6h2Z" />
      <path fill={shine} d="M5 6h4v1H5ZM4 7h1v1H4Z" />
      {cat && (
        <>
          <path fill={base} d="M4 5h2v2H4Zm10 0h2v2h-2Z" />
          <path fill={shade} d="M9 5h2v2H9ZM7 5h1v1H7Zm5 0h1v1h-1Z" />
          <path
            fill={id === "gemini" ? "#7e62ac" : "#e56554"}
            d="M6 15h8v1H6ZM6 16h2v1H6Z"
          />
          <path fill="#ffe685" d="M9 15h2v2H9Z" />
        </>
      )}
      {bot && (
        <>
          <path d="M5 7h10v1h1v5H4V8h1Z" />
          <path fill="#505570" d="M5 8h3v1H5Z" />
          <path fill={shine} d="M7 15h6v1H7Z" />
        </>
      )}
      {dog && (
        <>
          <path d="M3 8h6v1h2V8h6v4h-1v1h-5v-3H9v3H4v-1H3Z" />
          <path fill="#bdf5fc" d="M4 9h4v3H4Zm8 0h4v3h-4Z" />
        </>
      )}
      {bird && <path fill={shine} d="M4 9h4v1h4V9h4v4h-2v1H6v-1H4Z" />}
      <g className={mood === "happy" ? "blink-lids" : "static-lids"}>
        <g fill={eyes} className={mood === "happy" ? "eyes" : undefined}>
          {mood === "cheer" ? (
            <path d="M5 10h1V9h1v1h1v1H7v-1H6v1H5Zm7 0h1V9h1v1h1v1h-1v-1h-1v1h-1Z" />
          ) : mood === "sleep" ? (
            <path d="M5 11h3v1H5Zm7 0h3v1h-3Z" />
          ) : mood === "critical" ? (
            <path d="M5 9h1v1h1V9h1v1H7v1h1v1H7v-1H6v1H5v-1h1v-1H5Zm7 0h1v1h1V9h1v1h-1v1h1v1h-1v-1h-1v1h-1v-1h1v-1h-1Z" />
          ) : (
            <path d="M6 9h2v3H6Zm6 0h2v3h-2Z" />
          )}
        </g>
        {mood === "happy" && (
          <path
            fill={bot || id === "grok" ? "#fff" : "#f9f6ff"}
            d="M6 9h1v1H6Zm6 0h1v1h-1Z"
          />
        )}
      </g>
      {!dog && (
        <path
          fill={bot ? "#77c5d1" : "#ff9391"}
          d="M4 12h2v1H4Zm10 0h2v1h-2Z"
        />
      )}
      {mood === "cheer" ? (
        <g>
          <path fill={eyes} d="M8 11h4v2H9v-1H8Z" />
          <path fill="#ff8589" d="M9 12h2v1H9ZM4 12h2v1H4Zm10 0h2v1h-2Z" />
        </g>
      ) : bird ? (
        <path fill="#fa9b42" d="M8 11h4v1h-1v1H9v-1H8Z" />
      ) : (
        <path
          fill={eyes}
          d={
            mood === "warn" || mood === "critical"
              ? "M9 12h2v1H9Z"
              : "M9 11h2v1H9Z"
          }
        />
      )}
      {id === "room" && (
        <>
          <path d="M9 6V4H7V1h3v1h1V1h4v3h-2v1h-2v1Z" />
          <path fill="#66d29c" d="M8 2h2v1H8Zm3 0h3v1h-2v1h-1Z" />
        </>
      )}
      {id === "gemini" && (
        <path fill="#fff5a9" d="M10 4h1v1h1v1h-1v1h-1V6H9V5h1Z" />
      )}
      {mood === "warn" && (
        <g>
          <path fill="#458ed4" d="M17 1h1v2h1v3h-3V3h1Z" />
          <path fill="#b6eeff" d="M17 3h1v2h-1Z" />
        </g>
      )}
      {mood === "critical" && (
        <path fill="#e64540" d="M17 0h2v4h-2Zm0 5h2v2h-2Z" />
      )}
      {mood === "sleep" && (
        <path fill="#8784ba" d="M16 0h4v1h-1v1h-1v1h2v1h-4V3h1V2h1V1h-2Z" />
      )}
    </svg>
  );
}
