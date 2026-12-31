export interface NativeAndroidBridge {
  vibrateImpact(): void;
  isNativeAndroid(): boolean;
  getSensorRateHz(): number;
}

declare global {
  interface Window {
    OneBadAppAndroid?: NativeAndroidBridge;
    __onNativeAccelBatch?: (samples: number[]) => void;
  }
}

export interface AccelSample {
  tMs: number;
  ax: number;
  ay: number;
  az: number;
}

export interface SensorCallbacks {
  onAccel: (sample: AccelSample) => void;
  onAcousticFrame: (frame: Float32Array) => void;
}

export class SensorManager {
  private nativeBridge: NativeAndroidBridge | null = null;
  private hasImuData = false;
  private imuLabel = "waiting";
  private lastEventCount = 0;
  private motionBound = false;
  private micStream: MediaStream | null = null;
  private micNode: ScriptProcessorNode | null = null;
  private micSource: MediaStreamAudioSourceNode | null = null;
  private micActive = false;

  constructor(private readonly cb: SensorCallbacks) {
    if (window.OneBadAppAndroid?.isNativeAndroid?.()) {
      this.nativeBridge = window.OneBadAppAndroid;
      this.imuLabel = "native (Pixel)";
      window.__onNativeAccelBatch = (flat: number[]) => {
        if (!Array.isArray(flat) || flat.length < 4) return;
        this.hasImuData = true;
        this.lastEventCount += flat.length / 4;
        const rate = this.nativeBridge?.getSensorRateHz?.() || 0;
        this.imuLabel = rate > 0 ? `native ${rate}Hz` : "native IMU";
        for (let i = 0; i + 3 < flat.length; i += 4) {
          this.cb.onAccel({
            tMs: flat[i],
            ax: flat[i + 1],
            ay: flat[i + 2],
            az: flat[i + 3],
          });
        }
      };
    } else {
      this.attachDeviceMotionIfAllowed();
    }
  }

  isNative(): boolean {
    return this.nativeBridge !== null;
  }

  hasImu(): boolean {
    return this.hasImuData;
  }

  getImuLabel(): string {
    return this.imuLabel;
  }

  needsMotionPermission(): boolean {
    if (this.nativeBridge) return false;
    const dme = window.DeviceMotionEvent as unknown as {
      requestPermission?: () => Promise<"granted" | "denied">;
    };
    return typeof dme?.requestPermission === "function" && !this.motionBound;
  }

  vibrateImpact(): void {
    if (this.nativeBridge) {
      try {
        this.nativeBridge.vibrateImpact();
        return;
      } catch {
        // Fallback below
      }
    }
    if (typeof navigator.vibrate === "function") {
      try {
        navigator.vibrate(28);
      } catch {
        // Ignore denied vibration
      }
    }
  }

  async requestMotionPermission(): Promise<boolean> {
    if (this.nativeBridge) return true;
    const dme = window.DeviceMotionEvent as unknown as {
      requestPermission?: () => Promise<"granted" | "denied">;
    };
    if (typeof dme?.requestPermission === "function") {
      try {
        const res = await dme.requestPermission();
        if (res === "granted") {
          this.bindDeviceMotion();
          return true;
        }
        this.imuLabel = "denied";
        return false;
      } catch {
        this.imuLabel = "unavailable";
        return false;
      }
    }
    this.bindDeviceMotion();
    return true;
  }

  private attachDeviceMotionIfAllowed(): void {
    if (typeof window.DeviceMotionEvent === "undefined") {
      this.imuLabel = "none (desktop)";
      return;
    }
    const dme = window.DeviceMotionEvent as unknown as {
      requestPermission?: () => Promise<"granted" | "denied">;
    };
    if (typeof dme.requestPermission === "function") {
      this.imuLabel = "tap to enable";
      return;
    }
    this.bindDeviceMotion();
  }

  private bindDeviceMotion(): void {
    if (this.motionBound) return;
    this.motionBound = true;
    this.imuLabel = "web IMU listening";

    window.addEventListener("devicemotion", (ev: DeviceMotionEvent) => {
      const a = ev.accelerationIncludingGravity;
      if (!a || a.x === null || a.y === null || a.z === null) return;
      this.hasImuData = true;
      this.lastEventCount += 1;
      if (this.lastEventCount % 15 === 1) {
        const g = Math.sqrt(a.x * a.x + a.y * a.y + a.z * a.z) / 9.80665;
        this.imuLabel = `${g.toFixed(2)}g`;
      }
      this.cb.onAccel({
        tMs: ev.timeStamp || performance.now(),
        ax: a.x,
        ay: a.y,
        az: a.z,
      });
    });
  }

  async startAcoustic(ctx: AudioContext): Promise<number | null> {
    if (this.micActive) return ctx.sampleRate;
    if (!navigator.mediaDevices?.getUserMedia) return null;
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        audio: {
          echoCancellation: false,
          noiseSuppression: false,
          autoGainControl: false,
        },
      });
      this.micStream = stream;
      this.micSource = ctx.createMediaStreamSource(stream);
      // ScriptProcessorNode keeps maximum Android WebView compatibility without extra worklet files
      const node = ctx.createScriptProcessor(512, 1, 1);
      node.onaudioprocess = (ev) => {
        if (!this.micActive) return;
        const input = ev.inputBuffer.getChannelData(0);
        this.cb.onAcousticFrame(new Float32Array(input));
      };
      this.micSource.connect(node);
      const silentGain = ctx.createGain();
      silentGain.gain.value = 0;
      node.connect(silentGain);
      silentGain.connect(ctx.destination);
      this.micNode = node;
      this.micActive = true;
      return ctx.sampleRate;
    } catch {
      this.stopAcoustic();
      return null;
    }
  }

  stopAcoustic(): void {
    this.micActive = false;
    if (this.micNode) {
      this.micNode.disconnect();
      this.micNode.onaudioprocess = null;
      this.micNode = null;
    }
    if (this.micSource) {
      this.micSource.disconnect();
      this.micSource = null;
    }
    if (this.micStream) {
      for (const track of this.micStream.getTracks()) {
        track.stop();
      }
      this.micStream = null;
    }
  }

  isAcousticActive(): boolean {
    return this.micActive;
  }
}
