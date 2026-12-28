import { RapidHands } from "./Reactions";
import type { Station } from "../utils/office";
import { PixelMascot } from "./PixelMascot";

const ink = "#49384c";
const wood = "#bd7350";

function Window({
  x,
  night,
  evening,
  dawn,
}: {
  x: number;
  night: boolean;
  evening: boolean;
  dawn: boolean;
}) {
  return (
    <g transform={"translate(" + x + " 2)"}>
      <path fill="#b17c73" d="M0 0h37v25H0z" />
      <path fill="#fff2d6" d="M1 1h35v22H1z" />
      <path
        fill={
          dawn ? "#7774bf" : night ? "#393b75" : evening ? "#ffab7c" : "#8ad2f8"
        }
        d="M2 2h33v20H2z"
      />
      {dawn ? (
        <g>
          <path fill="#e899ae" d="M2 10h33v12H2z" />
          <path fill="#ffd09c" d="M2 13h33v8H2z" />
          <path fill="#fff0b4" d="M24 9h5v1h2v6h-9v-5h2z" />
          <path fill="#ffefee" d="M3 6h8v1H3zM13 8h2v1h-2zM20 4h1v1h-1Z" />
        </g>
      ) : night ? (
        <g fill="#ffe8a4">
          <path d="M24 4h4v1h-2v4h1v1h3v1h-6v-1h-1V5h1Z M7 4h1v1H7ZM13 10h1v1h-1ZM4 13h1v1H4Zm26-8h1v1h-1Z" />
        </g>
      ) : (
        <>
          <path fill="#fff1a5" d="M24 4h5v1h1v5h-1v1h-5v-1h-1V5h1Z" />
          <path
            fill="#fff9eb"
            d="M2 8h4V6h5v1h2v2h3v2H2ZM19 6h2v1h-2ZM24 14h4v-2h4v-2h3v6H24Z"
          />
        </>
      )}
      <path
        fill={night ? "#282e53" : "#8fafd2"}
        d="M2 17h4v-4h4v3h4v-1h7v3h4v-5h4v3h6v6H2z"
      />
      <path
        fill={night ? "#ffd99c" : "#f1eadb"}
        d="M7 14h1v2H7zm8 3h3v1h-3zm11-3h2v1h-2zm5 3h2v2h-2z"
      />
      <path
        fill={night ? "#38516b" : "#74bea0"}
        d="M2 16h4v2h3v1h4v-1h2v2h7v-2h6v1h3v-3h4v6H2z"
      />
      <path fill="#fff6dc" d="M17 1h2v21h-2zM2 11h33v1H2z" />
      <path fill="#855762" d="M-2 24h41v2H-2z" />
      <path fill="#e8a37b" d="M-2 23h41v2H-2z" />
      <path fill="#ffe1ac" d="M-2 23h41v1H-2z" />
      <path
        fill="#8173ad"
        d="M-1 0h5v8H3v5H2v2h1v6h-4ZM33 0h5v21h-4v-6h1v-2h-1V8h-1Z"
      />
      <path fill="#b6a3e3" d="M0 0h2v11H0ZM35 0h2v12h-2Z" />
      <path fill="#fbd481" d="M-1 12h5v2h-5Zm34 0h5v2h-5Z" />
    </g>
  );
}
function Plant({ x, y }: { x: number; y: number }) {
  return (
    <g transform={"translate(" + x + " " + y + ")"}>
      <path
        fill="#367263"
        d="M-1-12h2v7h-2Zm-5 2h3v1h2v2h-3v-1h-2Zm8 0h2v-2h3v4H4v1H1v-2h1Z"
      />
      <path
        fill="#77b374"
        d="M-3-14h3v2h2v2h-4v-2h-1ZM3-13h4v2H4v1H3ZM-7-11h4v2h-4Z"
      />
      <path fill="#905948" d="M-5-6H5v2H4v4h-8v-4h-1Z" />
      <path fill="#f5a167" d="M-4-5h8v1h-8Zm1 2h6v2h-6Z" />
      <path fill="#ffde99" d="M-3-5h4v1h-4Z" />
    </g>
  );
}
function Shelf({ x }: { x: number }) {
  return (
    <g transform={"translate(" + x + " 8)"}>
      <path fill={wood} d="M0 12h31v2H0Zm3 2h2v2H3Zm23 0h2v2h-2Z" />
      <path fill="#875157" d="M0 14h31v1H0Z" />
      <path fill="#ed9479" d="M2 4h3v8H2Z" />
      <path fill="#86ac96" d="M5 1h4v11H5Z" />
      <path fill="#725f9c" d="M9 3h4v9H9Z" />
      <path fill="#d89348" d="M13 5h3v7h-3Z" />
      <path fill="#fff1bd" d="M2 6h3v1H2Zm3 4h4v1H5Zm4-5h4v1H9Zm4 2h3v1h-3Z" />
      <Plant x={24} y={12} />
    </g>
  );
}
export function Room({ now, rows }: { now: number; rows: number }) {
  const date = new Date(now),
    hr = date.getHours(),
    dawn = hr >= 4 && hr < 7,
    night = hr >= 20 || hr < 4,
    evening = hr >= 16 && hr < 20,
    morning = hr >= 7 && hr < 11;
  const h = 32 + rows * 46;
  return (
    <svg
      className="office-back"
      data-light={
        dawn
          ? "dawn"
          : night
            ? "night"
            : evening
              ? "evening"
              : morning
                ? "morning"
                : "noon"
      }
      aria-hidden="true"
      viewBox={"0 0 180 " + h}
      shapeRendering="crispEdges"
      preserveAspectRatio="none"
    >
      <path
        fill={
          dawn
            ? "#bc9ec8"
            : night
              ? "#584b72"
              : evening
                ? "#fbc298"
                : morning
                  ? "#fff0b7"
                  : "#d6e8cd"
        }
        d="M0 0h180v32H0z"
      />
      {Array.from({ length: 18 }, (_, i) => (
        <path
          key={i}
          fill={night ? "#716187" : "#edbb94"}
          opacity=".35"
          d={"M" + (10 * i + 3) + " 0h1v30H" + (10 * i + 3) + "z"}
        />
      ))}
      <path fill="#c98761" d="M0 27h180v6H0Z" />
      <path fill="#975d52" d="M0 27h180v1H0ZM0 31h180v2H0Z" />
      <Window x={34} night={night} evening={evening} dawn={dawn} />
      <Window x={110} night={night} evening={evening} dawn={dawn} />
      <Shelf x={1} />
      <Shelf x={149} />
      <path fill={ink} d="M84 3h12v1h2v2h1v12h-2v2H83v-2h-2V6h1V4h2Z" />
      <path fill="#fff6d6" d="M84 4h12v1h1v2h1v10h-2v2H84v-2h-2V7h1V5h1Z" />
      {[0, 90, 180, 270].map((v) => (
        <path
          key={v}
          transform={"rotate(" + v + " 90 11.5)"}
          fill="#c2855d"
          d="M89 5h2v1h-2Z"
        />
      ))}
      <path
        fill={ink}
        transform={"rotate(" + (30 * hr + 0.5 * date.getMinutes()) + " 90 12)"}
        d="M89 8h2v5h-2Z"
      />
      <path
        fill="#dd7957"
        transform={"rotate(" + 6 * date.getMinutes() + " 90 12)"}
        d="M90 6h1v7h-1Z"
      />
      {[74, 101].map((x) => (
        <g key={x} transform={"translate(" + x + " 0)"}>
          <path fill="#7a8963" d="M2 0h1v12H2ZM1 9h5v2H1Z" />
          <path
            fill="#72aa73"
            d="M0 1h3v2H0Zm3 3h4v2H3Zm-3 2h3v2H0Zm2 6h3v2H2Z"
          />
        </g>
      ))}
      <path fill={night ? "#875f67" : "#d4976d"} d={"M0 33h180v" + h + "H0Z"} />
      {Array.from({ length: rows * 5 + 1 }, (_, i) => (
        <g key={i} transform={"translate(0 " + (33 + 9 * i) + ")"}>
          <path
            fill={
              night
                ? ["#9a7474", "#956d6b", "#966867"][i % 3]
                : ["#f5c696", "#edb889", "#f5c295"][i % 3]
            }
            d="M0 0h180v8H0Z"
          />
          {Array.from({ length: 5 }, (_, j) => (
            <g
              key={j}
              transform={"translate(" + (41 * j + (i % 3) * 14) + " 0)"}
            >
              <path opacity=".6" fill="#94604d" d="M0 0h1v9H0ZM9 5h9v1H9Z" />
              <path fill="#ffe0a2" opacity=".6" d="M22 2h10v1H22Z" />
            </g>
          ))}
        </g>
      ))}
      <path fill="#6c3d47" opacity=".14" d="M0 33h180v3H0Z" />
      {(dawn || evening || morning) &&
        [35, 111].map((x) => (
          <path
            key={x}
            d={morning ? "M0 0H33L58 22H25Z" : "M0 0H33L14 25H-19Z"}
            transform={"translate(" + x + " 33)"}
            fill={dawn ? "#eba8dc" : "#fff39a"}
            opacity=".23"
          />
        ))}
      {night &&
        [0, 59, 118].map((x) => (
          <g key={x} transform={"translate(" + x + " 33)"}>
            <path fill="#ffe09b" opacity=".14" d="M18 0H42L58 36H2Z" />
            <path fill="#583e61" d="M19 -4H41V0H19Z" />
            <path fill="#ffda8b" d="M21 -3H39V0H21Z" />
            <path fill="#fff9c3" d="M23 -2H37V0H23Z" />
          </g>
        ))}
    </svg>
  );
}
function Computer() {
  return (
    <g>
      <path fill={ink} d="M2 12h19v1h1v14h-1v1h-6v2h3v2H6v-2h3v-2H3v-1H2Z" />
      <path fill="#b298b0" d="M3 13h18v13H3Zm7 14h4v4h-4zM7 30h10v1H7Z" />
      <path fill="#f6e8cc" d="M3 13h18v1H3Zm0 1h1v11H3Z" />
      <path fill="#23324a" d="M5 15h14v9H5z" />
      <svg
        x="5"
        y="15"
        width="14"
        height="9"
        viewBox="0 0 14 9"
        overflow="hidden"
      >
        <g className="console-log">
          {[0, 10].map((y) => (
            <g transform={"translate(0 " + y + ")"} key={y}>
              <path
                fill="#96e7c0"
                d="M1 0h5v1H1ZM2 2h7v1H2ZM2 4h3v1H2ZM1 8h8v1H1Z"
              />
              <path fill="#f0b87e" d="M7 0h4v1H7ZM6 4h6v1H6ZM10 8h2v1h-2Z" />
              <path fill="#b4c8ff" d="M3 6h5v1H3Z" />
            </g>
          ))}
        </g>
        <path className="code-cursor" fill="#fffdb5" d="M9 6h3v1H9Z" />
      </svg>
      <path fill="#77f4ae" d="M17 25h2v1h-2Z" />
    </g>
  );
}
function Tea({ x, y }: { x: number; y: number }) {
  return (
    <g transform={"translate(" + x + " " + y + ")"}>
      <path fill={ink} d="M0 0h7v1h2v4H7v2H0Z" />
      <path fill="#fff0de" d="M1 1h5v5H1Zm6 1h1v2H7Z" />
      <path fill="#b67753" d="M1 1h5v1H1Z" />
      <path fill="#f38584" d="M2 3h3v1H2ZM3 4h1v1H3Z" />
      <path className="steam" fill="#fffdde" d="M2-6h1v2H2Zm1 2h1v2H3Z" />
    </g>
  );
}
function Tablet({ play }: { play: boolean }) {
  return play ? (
    <g className="pad">
      <path
        fill={ink}
        d="M16 23h3v-1h5v1h6v-1h5v1h3v3h1v6h-4v-2h-3v-1H22v1h-3v2h-4v-6h1Z"
      />
      <path fill="#7467ad" d="M17 24h20v2h1v5h-2v-2h-3v-1H21v1h-3v2h-2v-5h1Z" />
      <path fill="#fff6ec" d="M20 24h1v4h-1Zm-1 1h3v1h-3Z" />
      <path fill="#f4c752" d="M32 26h2v2h-2Z" />
      <path fill="#ff8c99" d="M35 24h2v2h-2Z" />
      <g className="thumb thumb-left">
        <path fill={ink} d="M13 25h6v5h-6z" />
        <path fill="#fff1cc" d="M14 26h4v3h-4z" />
      </g>
      <g className="thumb thumb-right">
        <path fill={ink} d="M35 26h6v5h-6z" />
        <path fill="#fff1cc" d="M36 27h4v3h-4z" />
      </g>
    </g>
  ) : (
    <g>
      <path fill={ink} d="M15 22h7v1h4v1h3v-1h4v-1h7v10h-7v1H22v-1h-7Z" />
      <path
        fill="#fff3d6"
        d="M16 23h6v1h4v7h-4v-1h-6Zm13 1h4v-1h6v7h-6v1h-4Z"
      />
      <path
        fill="#d46760"
        d="M15 30h7v1h4v1h-4v-1h-7Zm14 1h4v-1h7v1h-7v1h-4Z"
      />
      <path
        fill="#be9880"
        d="M18 25h6v1h-6Zm0 2h4v1h-4Zm13-2h6v1h-6Zm0 2h5v1h-5Z"
      />
      <g className="leaf leaf-1">
        <path fill="#d78c55" d="M28 23h3v-2h4v-1h3v10h-6v1h-4Z" />
        <path fill="#fffde4" d="M29 24h3v-2h4v7h-4v1h-3Z" />
      </g>
      <g className="leaf leaf-2">
        <path fill="#cd875c" d="M27 21h1v-2h2v-2h3v11h-2v2h-2v1h-2Z" />
        <path fill="#fffde4" d="M28 22h1v-2h2v-2h1v9h-2v2h-2Z" />
      </g>
      <g className="leaf leaf-3">
        <path fill="#c98559" d="M28 31h-3v-2h-2v-2h-1V17h3v2h2v2h1Z" />
        <path fill="#ffedb7" d="M27 29h-1v-1h-2v-2h-1v-8h1v2h2v2h1Z" />
      </g>
      <g className="leaf leaf-4">
        <path fill="#b7755e" d="M27 31h-5v-1h-6V20h4v1h3v1h4Z" />
        <path fill="#fff1c2" d="M26 30h-4v-1h-5v-8h2v1h4v1h3Z" />
      </g>
      <path
        className="turn-hand"
        fill="#efa564"
        stroke={ink}
        strokeWidth="1"
        d="M37 26h5v4h-5Z"
      />
    </g>
  );
}
function Handoff() {
  return (
    <g className="paper-hold">
      <path fill="#53364d" d="M12 18h8v-2h6v2h15v16H12z" />
      <path fill="#e88444" d="M13 19h8v-2h4v2h15v13H13z" />
      <path fill="#fff8e6" d="M17 15h17v1h2v12H17z" />
      <path fill="#6d599b" d="M19 17h7v1h-7zM19 20h12v1H19zM19 22h10v1H19z" />
      <path fill="#4b6052" d="M13 23h26v10H13z" />
      <path fill="#ffd16a" d="M14 24h25v8H14z" />
      <path fill="#f5af4f" d="M14 30h25v2H14Z" />
      <path fill="#e25b48" d="M29 25h6v4h-6z" />
      <path fill="#fff5c7" d="M30 26h4v1h-4z" />
      <path fill={ink} d="M10 24h7v6h-7zM36 24h7v6h-7z" />
      <path fill="#fff1d2" d="M11 25h5v4h-5zM37 25h5v4h-5z" />
      <path fill="#ffdf88" d="M42 11h2v2h2v2h-2v2h-2v-2h-2v-2h2Z" />
    </g>
  );
}
export function StationArt({
  id,
  state,
  mood,
  jobs = 0,
  review = false,
}: {
  id: string;
  state: Station;
  jobs?: number;
  review?: boolean;
  mood: "happy" | "warn" | "critical";
}) {
  const work = state === "work",
    sleep = state === "sleep",
    music = state === "music" || (state === "off" && id === "antigravity"),
    breaktime =
      state === "play" ||
      state === "read" ||
      (state === "off" &&
        (id === "grok" || id === "gemini" || id === "copilot"));
  const playing = state === "play" || (state === "off" && id === "grok");
  const action = review
    ? "waiting"
    : work
      ? "typing"
      : sleep
        ? "sleeping"
        : music
          ? "music"
          : playing
            ? "playing"
            : breaktime
              ? "reading"
              : "tea";
  return (
    <svg
      viewBox="0 0 56 38"
      aria-hidden="true"
      className={"seat-art act-" + action}
      shapeRendering="crispEdges"
    >
      <path fill="#522b49" opacity=".23" d="M4 29h48v6h-5v2H9v-2H4Z" />
      <path fill={ink} d="M16 12h26v2h2v14h-2v3H16v-3h-2V14h2Z" />
      <path
        fill={work ? "#559e93" : sleep ? "#8879b7" : "#d48778"}
        d="M16 13h26v2h1v13H15V15h1Z"
      />
      <path
        fill={work ? "#86d3b4" : sleep ? "#beaff2" : "#ffb788"}
        d="M17 14h24v2H17Z"
      />
      <g
        transform={
          work
            ? "translate(20 0)"
            : sleep
              ? "translate(11 2)"
              : "translate(13 0)"
        }
      >
        <g className="character">
          <PixelMascot
            providerId={id}
            mood={sleep ? "sleep" : state === "error" ? "critical" : mood}
            size={29}
          />
        </g>
      </g>
      {work ? (
        <g>
          <path fill={ink} d="M1 26h53v8h-3v3h-4v-3H9v3H5v-3H1Z" />
          <path fill="#b66f4d" d="M2 27h51v6H2Zm4 6h2v3H6Zm42 0h2v3h-2Z" />
          <path fill="#ffd08c" d="M2 27h51v4H2Z" />
          <path fill="#f69c6d" d="M4 32h8v1H4Zm26 0h13v1H30Z" />
          <Computer />
          <path fill={ink} d="M24 27h20v4H23v-3h1Z" />
          <path fill="#e9dcec" d="M25 28h18v2H24v-1h1Z" />
          <path
            fill="#a88fae"
            d="M27 28h2v1h-2Zm4 0h2v1h-2Zm4 0h2v1h-2Zm4 0h2v1h-2Z"
          />
          {[25, 36].map((x, i) => (
            <g key={i} transform={"translate(" + x + " 23)"}>
              <g className={"paw paw-" + i}>
                <path fill={ink} d="M0 0h6v1h1v4H0Z" />
                <path fill="#fff2d4" d="M1 1h4v1h1v2H1Z" />
              </g>
            </g>
          ))}
          <RapidHands />
          {jobs > 1 && (
            <g className="backlog">
              {Array.from({ length: Math.min(4, jobs) }, (_, i) => (
                <g
                  key={i}
                  transform={
                    "translate(" + (4 + (i % 2)) + " " + (29 - i * 3) + ")"
                  }
                >
                  <path d="M0 0h13v4H0Z" fill={ink} />
                  <path d="M1 1h11v2H1z" fill={i % 2 ? "#fff6eb" : "#b0d3ff"} />
                  <path d="M8 1h3v1H8Z" fill="#dd6144" />
                </g>
              ))}
            </g>
          )}
          <g className={jobs > 1 ? "coffee-boost" : ""}>
            <Tea x={46} y={23} />
          </g>
          <g className="typing-bubble">
            <path fill="#443751" d="M4 1h14v1h2v6h-2v1h-2v2h-2V9H4V8H2V2h2Z" />
            <path fill="#fff9d6" d="M4 2h14v1h1v4h-2v1H5V7H3V3h1Z" />
            {[6, 10, 14].map((x, i) => (
              <rect
                key={i}
                className={"typing-dot dot-" + i}
                x={x}
                y={4}
                width="2"
                height="2"
                fill="#256761"
              />
            ))}
          </g>
        </g>
      ) : sleep ? (
        <g>
          <path fill={ink} d="M3 21h7v-2h7v2h25v-2h7v2h3v13H3Z" />
          <path fill="#fff6e5" d="M4 22h6v-2h6v2h27v-2h5v2h3v9H4Z" />
          <g className="blanket">
            <path fill="#7364a6" d="M8 24h37v1h3v8H6v-7h2Z" />
            <path fill="#b6a2ea" d="M9 25h36v2h2v4H7v-4h2Z" />
            <path
              fill="#ffe6a2"
              d="M14 26h2v1h1v1h-1v1h-2v-1h-1v-1h1Zm16 1h2v2h-2Zm9 1h2v2h-2Z"
            />
          </g>
          <path fill="#714769" d="M4 33h48v2H4Z" />
          <path
            fill="#564382"
            className="zzz"
            d="M41 8h5v2h-1v1h-1v1h-1v1h3v1h-5v-2h1v-1h1v-1h1V9h-3Zm6-7h7v2h-1v1h-1v1h-1v1h-1v1h4v2h-7V7h1V6h1V5h1V4h1V3h-4Z"
          />
        </g>
      ) : (
        <>
          <path fill={ink} d="M8 25h38v3h3v6H6v-6h2Z" />
          <path fill="#bc7659" d="M7 29h41v4H7Z" />
          <path fill="#ffd591" d="M9 26h36v2h3v3H7v-3h2Z" />
          {review ? (
            <g transform="translate(3 8) scale(.9 .76)">
              <Handoff />
            </g>
          ) : breaktime ? (
            <>
              <Tablet play={playing} />
              <Tea x={44} y={23} />
            </>
          ) : music ? (
            <g>
              <g className="headset">
                <path
                  fill={ink}
                  d="M14 17V9h1V7h2V5h3V3h15v2h3v2h2v2h1v8h-3V9h-2V7h-3V6H22v1h-3v2h-2v8Z"
                />
                <path fill="#f48b79" d="M13 13h5v7h-5Zm24 0h5v7h-5Z" />
                <path fill="#fcd497" d="M14 14h2v5h-2Zm25 0h2v5h-2Z" />
              </g>
              <path
                className="music-note"
                fill="#693977"
                d="M45 3h7v6h-3V7h2V5h-5v6h-4V9h3ZM9 9h2v2h-1v4H6v-2h3Z"
              />
              <Tea x={31} y={24} />
              <path fill="#484365" d="M11 24h12v6H11Z" />
              <path fill="#97ddcf" d="M12 25h6v4h-6Z" />
              <path fill="#fed997" d="M20 26h2v2h-2Z" />
              <path
                className="beat-note"
                d="M8 4h5v2h-4v5H5V8h3Z"
                fill="#55428e"
              />
            </g>
          ) : (
            <>
              <path fill="#faf0d4" d="M12 27h13v3H12Zm15 0h5v3h-5Z" />
              <g className="sip">
                <path d="M33 25h5v6h-5Z" fill={ink} />
                <path d="M34 26h3v4h-3Z" fill="#ffe5c4" />
                <Tea x={36} y={23} />
              </g>
              <path fill="#826459" d="M14 26h9v1h-9Z" />
            </>
          )}
          {playing && !review && (
            <path
              className="heart"
              fill="#db535f"
              d="M42 9h3v1h1V9h3v3h-1v1h-1v1h-2v-1h-2v-1h-1Z"
            />
          )}
        </>
      )}
      <g className="stretch-arms">
        <path
          fill="#664354"
          d="M17 24h-5v-4H8v-5H4V9h7v6h3v3h3Z M38 24h5v-4h4v-5h4V9h-7v6h-3v3h-3Z"
        />
        <path fill="#ffebb3" d="M5 10h5v4H5ZM45 10h5v4h-5Z" />
        <path
          fill="#ffcf6c"
          d="M9 15h2v4H9zM12 18h3v3h-3ZM44 15h2v4h-2zM40 18h3v3h-3Z"
        />
      </g>
      {state === "off" && (
        <path fill="#eadfce" opacity=".14" d="M4 0h48v33H4Z" />
      )}
    </svg>
  );
}
