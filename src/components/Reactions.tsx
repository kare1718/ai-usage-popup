import { PixelMascot } from "./PixelMascot";

const ink = "#392d48";
const sparks = [
  [3, 16, "#ffbd39"],
  [10, 8, "#f07e86"],
  [16, 13, "#ffe572"],
  [41, 12, "#ff924a"],
  [47, 7, "#71dab0"],
  [52, 17, "#ffdf68"],
  [8, 25, "#6ae1c1"],
  [49, 27, "#ed88b8"],
] as const;

function RaisedHand({ side }: { side: -1 | 1 }) {
  return (
    <g transform={"translate(28 0) scale(" + side + " 1) translate(8 25)"}>
      <g className="raised-hand">
        <path fill={ink} d="M-2 -1H1V-3H3V-6H5V-9H9V-5H8V-2H6V0H4V2H1V3H-2Z" />
        <path fill="#816ac1" d="M0 0H2V-2H4V-5H6V-7H8V-5H7V-3H5V-1H3V1H0Z" />
        <path
          fill={ink}
          d="M3 -11H4V-14H6V-12H7V-15H9V-12H10V-14H12V-10H13V-7H11V-5H5V-6H3V-8H2V-11Z"
        />
        <path
          fill="#fff1ca"
          d="M4 -10H5V-12H6V-11H8V-14H9V-11H11V-12H11V-9H12V-8H10V-6H6V-7H4V-9H3V-10Z"
        />
        <path fill="#f7b26d" d="M6 -7H10V-6H6ZM4 -9H6V-8H4Z" />
      </g>
    </g>
  );
}

export function Victory({ id }: { id: string }) {
  return (
    <svg
      viewBox="0 0 56 38"
      aria-hidden="true"
      className="seat-art act-cheer"
      shapeRendering="crispEdges"
    >
      <path fill="#693452" opacity=".22" d="M6 30H50V36H6Z" />
      <path fill={ink} d="M14 23H42V33H14Z" />
      <path fill="#58b6a0" d="M15 24H41V32H15Z" />
      <g className="victory-jump">
        <RaisedHand side={-1} />
        <RaisedHand side={1} />
        <g transform="translate(15 9)">
          <PixelMascot providerId={id} size={26} mood="cheer" />
        </g>
      </g>
      <path fill={ink} d="M4 31H52V36H49V38H46V36H10V38H7V36H4Z" />
      <path fill="#ffcf92" d="M5 32H51V34H5Z" />
      <path fill="#b26850" d="M5 34H51V35H5Z" />
      <path fill={ink} d="M18 31H38V34H18Z" />
      <path fill="#e9d9ef" d="M19 32H37V33H19Z" />
      {sparks.map(([x, y, color], i) => (
        <g key={i} transform={"translate(" + x + " " + y + ")"}>
          <g className={"cheer-spark burst-" + (i % 3)}>
            <path fill={color} d="M-1 -3H1V-1H3V1H1V3H-1V1H-3V-1H-1Z" />
            <path fill="#ffffdc" d="M-1 -1H1V1H-1Z" />
          </g>
        </g>
      ))}
    </svg>
  );
}

export function RapidHands() {
  return (
    <g className="rapid-typing" aria-hidden="true">
      {[-1, 1].map((side) => (
        <g key={side} transform={"translate(34 28) scale(" + side + " 1)"}>
          <g
            className={
              side === -1 ? "flurry left-stroke" : "flurry right-stroke"
            }
          >
            {/* One sweep across the keys: trailing palms and a curved, tapered streak. */}
            <path
              fill="#543851"
              opacity=".35"
              d="M12 -10Q-2 -8 -2 0L6 2Q7 -5 12 -10Z"
            />
            <path
              fill="#ffe9b1"
              opacity=".84"
              d="M12 -10Q2 -7 0 0L5 1Q5 -5 12 -10Z"
            />
            <path fill="#fff9ed" d="M10 -8Q3 -5 2 0H4Q4 -4 10 -8Z" />
            <path
              d="M1 0Q7 -8 13 -6M5 1Q8 -4 12 -3"
              stroke="#fff8d5"
              strokeWidth="1"
              fill="none"
              opacity=".95"
            />
            <path
              fill="#67435c"
              opacity=".32"
              d="M8 -9H13V-4H8ZM4 -6H10V-1H4Z"
            />
            <path
              fill="#fff3d9"
              opacity=".62"
              d="M8 -9H12V-6H8ZM5 -6H9V-3H5Z"
            />
          </g>
          <g className={"impact " + (side === -1 ? "left-hit" : "right-hit")}>
            <path fill="#fee481" d="M2 1H8V2H2ZM8 0H11V1H8ZM7 -1H9V0H7Z" />
            <path fill="#fffdf0" d="M3 -1H5V2H3ZM1 0H7V1H1ZM9 -3H10V-2H9Z" />
          </g>
        </g>
      ))}
    </g>
  );
}
