import React from "react";
import { Composition } from "remotion";
import { Props, WestVideo, total } from "./Composition";

export const RemotionRoot: React.FC = () => (
  <Composition
    id="WestVideo"
    component={WestVideo}
    width={1080}
    height={1920}
    fps={30}
    durationInFrames={300}
    defaultProps={{ scenes: [], iw: 1600, ih: 1000 } as Props}
    calculateMetadata={({ props }) => ({ durationInFrames: total(props) || 300 })}
  />
);
