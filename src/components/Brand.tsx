import roomIcon from "../assets/room.svg";
import { PixelMascot, type MascotMood } from "./PixelMascot";
import { getProviderAccent, getProviderShortCode } from "../utils/format";

export const BRAND = "강인T 조교실";
export function Mark({ size = 30 }: { size?: number }) {
  return <img alt="" width={size} height={size} src={roomIcon} />;
}
export function Avatar({
  id,
  dots,
  mood = "happy",
  size = 26,
  working,
}: {
  id: string;
  dots: boolean;
  mood?: MascotMood;
  size?: number;
  working?: boolean;
}) {
  return dots ? (
    <PixelMascot providerId={id} mood={mood} size={size} working={working} />
  ) : (
    <span
      className="initial"
      style={
        {
          "--accent": getProviderAccent(id),
          width: size,
          height: size,
        } as React.CSSProperties
      }
    >
      {getProviderShortCode(id)}
    </span>
  );
}
