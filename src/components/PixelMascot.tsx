export type MascotMood = "happy" | "warn" | "critical" | "sleep";

interface PixelMascotProps {
  providerId: string;
  mood?: MascotMood;
  size?: number;
  className?: string;
}

function EyePair({
  mood,
  y,
  leftX,
  rightX,
  happyColor,
}: {
  mood: MascotMood;
  y: number;
  leftX: number;
  rightX: number;
  happyColor: string;
}) {
  if (mood === "sleep") {
    return (
      <>
        <rect x={leftX} y={y + 1} width="2" height="1" fill="#94a3b8" />
        <rect x={rightX} y={y + 1} width="2" height="1" fill="#94a3b8" />
      </>
    );
  }
  if (mood === "critical") {
    return (
      <>
        <rect x={leftX} y={y} width="1" height="1" fill="#f87171" />
        <rect x={leftX + 1} y={y + 1} width="1" height="1" fill="#f87171" />
        <rect x={leftX + 1} y={y} width="1" height="1" fill="#ef4444" />
        <rect x={leftX} y={y + 1} width="1" height="1" fill="#ef4444" />
        <rect x={rightX} y={y} width="1" height="1" fill="#f87171" />
        <rect x={rightX + 1} y={y + 1} width="1" height="1" fill="#f87171" />
        <rect x={rightX + 1} y={y} width="1" height="1" fill="#ef4444" />
        <rect x={rightX} y={y + 1} width="1" height="1" fill="#ef4444" />
      </>
    );
  }
  if (mood === "warn") {
    return (
      <>
        <rect x={leftX} y={y} width="2" height="2" fill="#fbbf24" />
        <rect x={rightX} y={y} width="2" height="2" fill="#fbbf24" />
      </>
    );
  }
  return (
    <>
      <rect x={leftX} y={y} width="2" height="2" fill={happyColor} />
      <rect x={rightX} y={y} width="2" height="2" fill={happyColor} />
    </>
  );
}

function MoodOverlay({ mood }: { mood: MascotMood }) {
  if (mood === "warn") {
    // Pixel sweat drop
    return (
      <g className="mascot-fx">
        <rect x="14" y="1" width="1" height="1" fill="#38bdf8" />
        <rect x="13" y="2" width="2" height="2" fill="#38bdf8" />
        <rect x="14" y="2" width="1" height="1" fill="#e0f2fe" />
      </g>
    );
  }
  if (mood === "critical") {
    // Pixel red alert '!'
    return (
      <g className="mascot-fx">
        <rect x="14" y="0" width="2" height="3" fill="#ef4444" />
        <rect x="14" y="4" width="2" height="1" fill="#fca5a5" />
      </g>
    );
  }
  if (mood === "sleep") {
    // Tiny pixel 'z'
    return (
      <g className="mascot-fx">
        <rect x="12" y="1" width="3" height="1" fill="#94a3b8" />
        <rect x="13" y="2" width="1" height="1" fill="#94a3b8" />
        <rect x="12" y="3" width="3" height="1" fill="#94a3b8" />
      </g>
    );
  }
  return null;
}

export function PixelMascot({
  providerId,
  mood = "happy",
  size = 24,
  className = "",
}: PixelMascotProps) {
  const renderSprite = () => {
    switch (providerId) {
      case "claude":
        // Terracotta-orange Clawd pixel critter
        return (
          <>
            <rect x="3" y="3" width="10" height="8" fill="#d97757" />
            <rect x="4" y="2" width="8" height="1" fill="#e89276" />
            <rect x="4" y="3" width="8" height="1" fill="#f0a88e" />
            {/* Side little claws */}
            <rect x="1" y="5" width="2" height="3" fill="#d97757" />
            <rect x="13" y="5" width="2" height="3" fill="#d97757" />
            {/* Lower shading */}
            <rect x="3" y="10" width="10" height="1" fill="#b85b3f" />
            {/* 4 cute pixel legs */}
            <rect x="3" y="11" width="2" height="3" fill="#b85b3f" />
            <rect x="6" y="11" width="1" height="3" fill="#b85b3f" />
            <rect x="9" y="11" width="1" height="3" fill="#b85b3f" />
            <rect x="11" y="11" width="2" height="3" fill="#b85b3f" />
            <EyePair mood={mood} y={6} leftX={5} rightX={9} happyColor="#181210" />
          </>
        );

      case "codex":
        // Emerald pixel robot with antenna & dark glowing screen
        return (
          <>
            {/* Antenna */}
            <rect x="7" y="1" width="2" height="1" fill="#6ee7b7" />
            <rect x="7" y="2" width="2" height="1" fill="#059669" />
            {/* Head */}
            <rect x="2" y="3" width="12" height="9" fill="#10b981" />
            <rect x="3" y="3" width="10" height="1" fill="#34d399" />
            <rect x="1" y="6" width="1" height="3" fill="#059669" />
            <rect x="14" y="6" width="1" height="3" fill="#059669" />
            {/* Screen faceplate */}
            <rect x="4" y="5" width="8" height="5" fill="#06281e" />
            {/* Feet */}
            <rect x="4" y="12" width="3" height="2" fill="#059669" />
            <rect x="9" y="12" width="3" height="2" fill="#059669" />
            <EyePair mood={mood} y={6} leftX={5} rightX={9} happyColor="#6ee7b7" />
          </>
        );

      case "antigravity":
        // TEAM KANG:IN royal-blue floating hover droid
        return (
          <>
            {/* Rounded dome */}
            <rect x="5" y="1" width="6" height="1" fill="#93c5fd" />
            <rect x="3" y="2" width="10" height="8" fill="#3182f6" />
            <rect x="4" y="2" width="8" height="1" fill="#60a5fa" />
            {/* Side fins */}
            <rect x="2" y="5" width="1" height="4" fill="#1d4ed8" />
            <rect x="13" y="5" width="1" height="4" fill="#1d4ed8" />
            {/* Astronaut visor */}
            <rect x="4" y="4" width="8" height="4" fill="#0b1324" />
            {/* Hover base */}
            <rect x="5" y="10" width="6" height="1" fill="#1d4ed8" />
            {/* Floating anti-gravity thrusters */}
            <rect x="5" y="12" width="2" height="1" fill="#60a5fa" />
            <rect x="9" y="12" width="2" height="1" fill="#60a5fa" />
            <rect x="7" y="13" width="2" height="2" fill="#bae6fd" />
            <EyePair mood={mood} y={5} leftX={5} rightX={9} happyColor="#38bdf8" />
          </>
        );

      case "gemini":
        // Crisp 4-point pixel star sprite
        return (
          <>
            {/* Star spires */}
            <rect x="7" y="1" width="2" height="14" fill="#60a5fa" />
            <rect x="1" y="7" width="14" height="2" fill="#60a5fa" />
            {/* Mid diamond */}
            <rect x="6" y="2" width="4" height="12" fill="#60a5fa" />
            <rect x="2" y="6" width="12" height="4" fill="#60a5fa" />
            <rect x="5" y="4" width="6" height="8" fill="#93c5fd" />
            <rect x="4" y="5" width="8" height="6" fill="#93c5fd" />
            {/* Top-left sparkle highlight */}
            <rect x="6" y="4" width="2" height="1" fill="#e0f2fe" />
            {/* Cute rosy cheeks */}
            {mood === "happy" && (
              <>
                <rect x="4" y="8" width="1" height="1" fill="#f472b6" />
                <rect x="11" y="8" width="1" height="1" fill="#f472b6" />
              </>
            )}
            <EyePair mood={mood} y={6} leftX={5} rightX={9} happyColor="#0f172a" />
          </>
        );

      case "grok":
        // Sleek silver-graphite visor bot with twin antennae
        return (
          <>
            {/* Twin antennae */}
            <rect x="4" y="1" width="1" height="1" fill="#fb923c" />
            <rect x="11" y="1" width="1" height="1" fill="#fb923c" />
            <rect x="4" y="2" width="1" height="2" fill="#94a3b8" />
            <rect x="11" y="2" width="1" height="2" fill="#94a3b8" />
            {/* Chassis */}
            <rect x="2" y="4" width="12" height="8" fill="#cbd5e1" />
            <rect x="3" y="4" width="10" height="1" fill="#f8fafc" />
            <rect x="2" y="11" width="12" height="1" fill="#64748b" />
            {/* Wide dark visor */}
            <rect x="3" y="6" width="10" height="4" fill="#0b0f17" />
            {/* Feet */}
            <rect x="4" y="12" width="2" height="2" fill="#64748b" />
            <rect x="10" y="12" width="2" height="2" fill="#64748b" />
            <EyePair mood={mood} y={7} leftX={5} rightX={9} happyColor="#fb923c" />
          </>
        );

      case "copilot":
        // Cyan aviator goggle bot
        return (
          <>
            {/* Helmet dome */}
            <rect x="4" y="2" width="8" height="10" fill="#06b6d4" />
            <rect x="3" y="4" width="10" height="7" fill="#06b6d4" />
            <rect x="5" y="2" width="6" height="1" fill="#67e8f9" />
            {/* Ear flaps */}
            <rect x="2" y="7" width="1" height="4" fill="#0891b2" />
            <rect x="13" y="7" width="1" height="4" fill="#0891b2" />
            {/* Pilot goggles band + lenses */}
            <rect x="2" y="4" width="12" height="4" fill="#0f172a" />
            <rect x="3" y="5" width="4" height="2" fill="#0e7490" />
            <rect x="9" y="5" width="4" height="2" fill="#0e7490" />
            {/* Smile/mouth */}
            <rect x="6" y="10" width="4" height="1" fill="#083344" />
            {/* Base */}
            <rect x="4" y="12" width="3" height="2" fill="#0e7490" />
            <rect x="9" y="12" width="3" height="2" fill="#0e7490" />
            <EyePair mood={mood} y={5} leftX={4} rightX={10} happyColor="#e0f2fe" />
          </>
        );

      default:
        // TEAM KANG:IN default pixel bot badge (used in header)
        return (
          <>
            <rect x="7" y="1" width="2" height="2" fill="#60a5fa" />
            <rect x="3" y="3" width="10" height="9" fill="#3182f6" />
            <rect x="4" y="5" width="8" height="5" fill="#0f172a" />
            <rect x="5" y="12" width="2" height="2" fill="#1d4ed8" />
            <rect x="9" y="12" width="2" height="2" fill="#1d4ed8" />
            <EyePair mood={mood} y={6} leftX={5} rightX={9} happyColor="#4ade80" />
          </>
        );
    }
  };

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 16 16"
      shapeRendering="crispEdges"
      className={`pixel-mascot mood-${mood} ${className}`}
      aria-hidden="true"
    >
      {renderSprite()}
      <MoodOverlay mood={mood} />
    </svg>
  );
}
