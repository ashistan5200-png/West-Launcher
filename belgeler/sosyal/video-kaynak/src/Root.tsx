import { Composition } from "remotion";
import { WestVideo } from "./Composition";

export const RemotionRoot: React.FC = () => (
  <Composition id="WestVideo" component={WestVideo} durationInFrames={840} fps={30} width={1080} height={1920} />
);
