import { PixelMascot, type MascotMood } from "./PixelMascot";
import { getProviderShortCode } from "../utils/format";

export function Desk({
  id,
  mood,
  working,
  now,
  dots = true,
}: {
  id: string;
  mood: MascotMood;
  working: boolean;
  now: number;
  dots?: boolean;
}) {
  const hour = new Date(now).getHours();
  const night = hour >= 19 || hour < 6;
  const evening = hour >= 16 && hour < 19;
  const sky = night ? "#55568e" : evening ? "#ffc390" : "#9adaff";
  const rim = "#484260";
  return (
    <svg
      aria-hidden="true"
      className={"desk" + (working ? " working" : "")}
      viewBox="0 0 86 62"
      shapeRendering="crispEdges"
      fill={rim}
    >
      {/* A shelf, three books and a framed print */}
      <path d="M4 22h28v2H4Zm3 2h2v2H7Zm20 0h2v2h-2Z" />
      <path fill="#c5835b" d="M4 21h28v2H4Z" />
      <path fill="#ffd294" d="M4 21h28v1H4Z" />
      <path d="M7 12h4v-2h4v3h3v8H7Z" />
      <path fill="#ef8188" d="M8 13h2v8H8Z" />
      <path fill="#62cbba" d="M11 11h3v10h-3Z" />
      <path fill="#f6be64" d="M15 14h2v7h-2Z" />
      <path fill="#fff8d7" d="M8 15h2v1H8Zm3 3h3v1h-3Zm4-3h2v1h-2Z" />
      <path fill="#826071" d="M20 10h10v11H20Z" />
      <path fill="#fffce1" d="M21 11h8v9h-8Z" />
      <path fill="#ed8b7b" d="M23 14h2v1h1v-1h2v3h-1v1h-1v1h-1v-1h-1v-1h-1Z" />
      {/* Pixel clock */}
      <path
        fill="#8879ac"
        d="M38 4h8v1h2v2h1v7h-1v2h-2v1h-8v-1h-2v-2h-1V7h1V5h2Z"
      />
      <path
        fill="#fff8de"
        d="M38 5h8v1h1v2h1v5h-1v2h-1v1h-8v-1h-1v-2h-1V8h1V6h1Z"
      />
      <path d="M41 7h1v4h-1Zm1 3h3v1h-3Z" />
      <path fill="#e47d78" d="M42 10h1v1h-1Z" />
      {/* Window, skyline and sill */}
      <path fill="#a491bd" d="M54 5h32v28H54Z" />
      <path fill="#fff7db" d="M55 6h31v26H55Z" />
      <path fill={sky} d="M57 7h29v23H57Z" />
      {night ? (
        <>
          <path fill="#fff5b9" d="M74 9h3v1h-1v4h1v1h3v1h-6v-1h-1v-5h1Z" />
          <path
            fill="#fff"
            d="M61 12h1v1h-1Zm4 4h1v1h-1Zm17-6h1v1h-1Zm-5 10h1v1h-1Z"
          />
        </>
      ) : (
        <>
          <path fill="#fff3bc" d="M75 9h6v1h1v6h-1v1h-6v-1h-1v-6h1Z" />
          <path
            fill="white"
            d="M57 13h4v-2h5v1h2v2h3v2H57Zm15 7h3v-2h3v-2h5v1h3v5H72Z"
          />
        </>
      )}
      <path
        fill={night ? "#343c68" : "#91b1cb"}
        d="M57 24h4v-4h5v4h7v-2h4v4h4v-6h5v10H57Z"
      />
      <path
        fill={night ? "#ffdb8a" : "#f5eece"}
        d="M63 21h1v2h-1Zm19 1h2v1h-2Zm1 3h1v2h-1Z"
      />
      <path
        fill={night ? "#4e817a" : "#73c6a0"}
        d="M57 25h5v-2h3v3h3v2h6v-2h6v-2h5v1h1v5H57Z"
      />
      <path fill="#fff8e3" d="M69 7h2v23h-2ZM57 18h29v1H57Z" />
      <path fill="#c49174" d="M52 32h34v2H52Z" />
      <path fill="#fbc88d" d="M52 31h34v2H52Z" />
      {/* Hanging vines */}
      <path fill="#478d77" d="M80 0h1v8h-1Zm-5 0h1v4h-1Zm8 0h1v11h-1Z" />
      <path
        fill="#71ba87"
        d="M72 0h4v3h-3V2h-1Zm5 3h3v3h-2V5h-1Zm4 3h3v2h-3Zm2 3h3v3h-3ZM79 0h6v3h-6Z"
      />
      <path
        fill="#ffeaae"
        d="M10 31h1v2h2v1h-2v2h-1v-2H8v-1h2Zm25-11h1v1h1v1h-1v1h-1v-1h-1v-1h1Z"
      />
      {/* Chair and assistant */}
      <path fill={rim} d="M40 33h23v2h2v18H38V35h2Z" />
      <path fill="#8771bb" d="M41 34h21v2h2v16H39V36h2Z" />
      <path fill="#b4a2ea" d="M41 35h21v1H41Zm-2 2h2v12h-2Z" />
      {dots ? (
        <g className="seated" transform="translate(34 15)">
          <PixelMascot
            providerId={id}
            size={36}
            mood={mood}
            working={working}
          />
        </g>
      ) : (
        <text
          x="51"
          y="45"
          fill="#fff"
          fontSize="10"
          textAnchor="middle"
          fontWeight="700"
        >
          {getProviderShortCode(id)}
        </text>
      )}
      {/* Desk */}
      <path fill="#936356" d="M2 49h84v13H7v-7H2Z" />
      <path fill="#e5a46e" d="M3 50h83v4H3Zm6 5h77v7H9Z" />
      <path fill="#ffd5a0" d="M3 50h83v2H3Z" />
      <path
        fill="#b87753"
        d="M7 55h79v2H7Zm9 4h9v1h-9Zm34 0h9v1h-9Zm22 1h11v1H72Z"
      />
      <path fill="#f7bb80" d="M11 57h3v5h-3Zm23 1h9v1h-9Zm30 0h5v1h-5Z" />
      {/* Tiny monitor, stand and keyboard */}
      <path
        fill={rim}
        d="M12 30h21v1h1v14h-1v1h-7v3h4v2H15v-2h5v-3h-7v-1h-2V31h1Z"
      />
      <path fill="#b0a7d0" d="M12 31h21v13H12Zm9 15h4v3h-4Zm-5 3h13v1H16Z" />
      <path fill="#ebdfff" d="M12 31h21v1H12Zm0 1h1v11h-1Z" />
      <path fill="#393551" d="M14 33h17v9H14Z" />
      <path
        fill="#91ead2"
        d="M16 35h1v1h-1Zm1 1h1v1h-1Zm-1 1h1v1h-1Zm4 0h4v1h-4Z"
      />
      <path className="cursor" fill="#fee991" d="M25 37h2v1h-2Z" />
      <path fill="#9994c0" d="M14 43h9v1h-9Z" />
      <path fill="#e7fec1" d="M29 43h2v1h-2Z" />
      <path fill={rim} d="M36 48h21v1h1v3H34v-3h2Z" />
      <path fill="#dcd9ef" d="M36 49h20v1h1v1H35v-1h1Z" />
      <path
        fill="#9589b4"
        d="M38 49h2v1h-2Zm4 0h2v1h-2Zm4 0h2v1h-2Zm4 0h2v1h-2Z"
      />
      {/* Mug and plant */}
      <path d="M62 43h8v1h3v4h-3v2h-7v-1h-1Z" />
      <path fill="#f5947b" d="M63 44h6v5h-6Zm7 1h2v2h-2Z" />
      <path fill="#fff3cc" d="M63 44h1v4h-1Zm2 1h2v2h-2Z" />
      <path fill="white" className="steam" d="M65 38h1v2h-1Zm1 2h1v2h-1Z" />
      <path
        fill="#417f68"
        d="M78 34h2v11h-2Zm-3 3h2v1h2v3h-3v-1h-1Zm5 2h2v-3h3v4h-2v1h-3Z"
      />
      <path
        fill="#76bb6f"
        d="M76 33h3v4h-2v-2h-1Zm5 3h4v2h-3v1h-1Zm-8 1h3v2h-3Z"
      />
      <path d="M74 42h10v3h-1v5h-8v-5h-1Z" />
      <path fill="#eed1a6" d="M75 43h8v1h-8Zm1 2h6v4h-6Z" />
    </svg>
  );
}
