/** The three properties required by original draw.io first-window placement. */
export interface Display {
  bounds: DisplayRectangle;
  id: number;
  scaleFactor: number;
  workArea: DisplayRectangle;
}

/** Electron's documented logical rectangle; isolated from Host mirror storage. */
export interface DisplayRectangle {
  height: number;
  width: number;
  x: number;
  y: number;
}
