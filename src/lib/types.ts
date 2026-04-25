export interface Channel {
  number: number;
  name: string;
  enabled: boolean;
}

export interface Device {
  id: string;
  name: string;
  ip: string;
  port: number;
  username: string;
  password: string;
  channels: Channel[];
}

export interface NewDevice {
  name: string;
  ip: string;
  port: number;
  username: string;
  password: string;
}

export interface UpdateDevice {
  name?: string;
  ip?: string;
  port?: number;
  username?: string;
  password?: string;
  channels?: Channel[];
}

export interface ConnectionResult {
  success: boolean;
  message: string;
  channel_count: number | null;
}

export interface Go2RtcStatus {
  running: boolean;
  container_exists: boolean;
  stream_count: number;
}

export interface Recording {
  file_path: string;
  channel: number;
  start_time: string;
  end_time: string;
  size: number;
}

export type View = "live" | "playback" | "devices";
export type GridLayout = "2x2" | "3x3" | "4x4";

export interface CameraStream {
  device: Device;
  channel: Channel;
  streamName: string;
}
