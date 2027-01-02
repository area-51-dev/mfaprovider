import { useEffect, useState } from "react";

export const SCAN_INTERVAL_MS = 400;
/** How long the camera may take before the screen says so; the request itself is not given up. */
export const CAMERA_SLOW_MS = 20_000;
const MAX_FRAME_SIDE = 960;

export type FrameGrabber = (video: HTMLVideoElement) => Promise<Blob | null>;

/** A JPEG of what the camera sees now, scaled down so each frame stays small. */
export const grabFrame: FrameGrabber = (video) => {
  const scale = Math.min(1, MAX_FRAME_SIDE / Math.max(video.videoWidth, video.videoHeight));
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(video.videoWidth * scale);
  canvas.height = Math.round(video.videoHeight * scale);
  canvas.getContext("2d")?.drawImage(video, 0, 0, canvas.width, canvas.height);
  return new Promise((resolve) => canvas.toBlob(resolve, "image/jpeg", 0.8));
};

export function describeCameraProblem(error: unknown): string {
  switch (error instanceof DOMException ? error.name : "") {
    case "NotAllowedError":
    case "SecurityError":
      return "The camera is not allowed. Allow it for this app in the system settings, then try again.";
    case "NotFoundError":
    case "OverconstrainedError":
      return "No camera was found.";
    case "NotReadableError":
      return "The camera is in use by another app.";
    default:
      return "The camera could not be started.";
  }
}

/** True when the device reports at least one camera. */
export function useHasCamera(): boolean {
  const [found, setFound] = useState(false);
  useEffect(() => {
    let cancelled = false;
    navigator.mediaDevices
      ?.enumerateDevices()
      .then((devices) => !cancelled && setFound(devices.some((d) => d.kind === "videoinput")))
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, []);
  return found;
}
