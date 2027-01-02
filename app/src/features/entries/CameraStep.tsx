import { useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";
import type { DraftView } from "@/ipc/client";
import { describeError } from "@/ipc/error-message";

import { fileToBase64 } from "@/lib/file-to-base64";
import { Notice } from "@/components/notice";

import {
  CAMERA_SLOW_MS,
  type FrameGrabber,
  SCAN_INTERVAL_MS,
  describeCameraProblem,
  grabFrame,
} from "./camera";

const NO_CODE_IN_FRAME = "no QR code was found in the image";

/** Scans for accounts. */
export function CameraStep({
  onDrafts,
  grab,
}: {
  onDrafts: (drafts: DraftView[]) => void;
  grab?: FrameGrabber;
}) {
  const api = useApi();
  return <CameraScanner read={api.draftFromImage} onFound={onDrafts} grab={grab} />;
}

/**
 * Shows the camera and hands every few frames to the core through `read`, which is the only
 * place a QR code is read. `read` refuses a frame that holds nothing it wants. Stops as soon as
 * it gives something, and whenever the screen goes away.
 */
export function CameraScanner<T>({
  read,
  onFound,
  grab = grabFrame,
}: {
  read: (imageBase64: string) => Promise<T>;
  onFound: (found: T) => void;
  grab?: FrameGrabber;
}) {
  const api = useApi();
  const video = useRef<HTMLVideoElement>(null);
  const found = useRef(onFound);
  const reader = useRef(read);
  const [problem, setProblem] = useState<string | null>(null);
  const [hint, setHint] = useState<string | null>(null);
  const [ready, setReady] = useState(false);
  const [slow, setSlow] = useState(false);
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    found.current = onFound;
    reader.current = read;
  });

  useEffect(() => {
    let stopped = false;
    let stream: MediaStream | null = null;
    let timer: number | undefined;
    let reading = false;

    const stop = () => {
      stopped = true;
      window.clearInterval(timer);
      stream?.getTracks().forEach((track) => track.stop());
    };

    async function readFrame(element: HTMLVideoElement) {
      if (reading || stopped || element.videoWidth === 0) {
        return;
      }
      reading = true;
      try {
        const blob = await grab(element);
        if (blob === null || stopped) {
          return;
        }
        const image = await fileToBase64(new File([blob], "frame.jpg", { type: blob.type }));
        const result = await reader.current(image);
        if (!stopped) {
          stop();
          found.current(result);
        }
      } catch (error) {
        const message = describeError(error);
        setHint(message.toLowerCase().includes(NO_CODE_IN_FRAME) ? null : message);
      } finally {
        reading = false;
      }
    }

    /** The first request makes the system ask in front of the app, which must not lock it. */
    async function allowLeavingForThePermissionQuestion() {
      try {
        const asked = await navigator.permissions?.query({ name: "camera" as PermissionName });
        if (asked?.state === "granted") {
          return;
        }
      } catch {
        // not every WebView can say; asking for the excuse is then the safe thing
      }
      await api.expectSystemScreen().catch(() => undefined);
    }

    async function start() {
      if (!navigator.mediaDevices?.getUserMedia) {
        setProblem("This device does not offer a camera to the app.");
        return;
      }
      await allowLeavingForThePermissionQuestion();
      try {
        stream = await navigator.mediaDevices.getUserMedia({
          video: { facingMode: { ideal: "environment" } },
          audio: false,
        });
      } catch (error) {
        setProblem(describeCameraProblem(error));
        return;
      }
      const element = video.current;
      if (stopped || element === null) {
        stream.getTracks().forEach((track) => track.stop());
        return;
      }
      element.srcObject = stream;
      try {
        await element.play();
      } catch {
        // autoplay is on; a refused play() only means the user has to wait for the picture
      }
      setReady(true);
      timer = window.setInterval(() => void readFrame(element), SCAN_INTERVAL_MS);
    }

    const slowTimer = window.setTimeout(() => setSlow(true), CAMERA_SLOW_MS);
    void start().finally(() => window.clearTimeout(slowTimer));
    return () => {
      window.clearTimeout(slowTimer);
      stop();
    };
  }, [api, grab, attempt]);

  return (
    <section aria-label="Camera" className="flex flex-col gap-4">
      <h2 className="text-lg font-semibold">Scan with the camera</h2>
      {problem ? (
        <Notice tone="error">
          {problem}
        </Notice>
      ) : (
        <>
          <video
            ref={video}
            aria-label="Camera picture"
            className="w-full rounded-md bg-black"
            playsInline
            muted
          />
          <Notice tone="info">
            {ready ? "Hold the QR code in front of the camera." : "Starting the camera…"}
          </Notice>
          {hint && <p className="text-sm text-muted-foreground">{hint}</p>}
          {slow && !ready && (
            <>
              <p className="text-sm text-muted-foreground">
                The camera has not started yet. If the system is asking to allow it, answer that.
                Otherwise try again.
              </p>
              <Button variant="outline" className="self-start" onClick={() => {
                setSlow(false);
                setAttempt(attempt + 1);
              }}>
                Try again
              </Button>
            </>
          )}
        </>
      )}
    </section>
  );
}
