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
export type GridLayout = 1 | 2 | 4 | 8 | 16 | 32;

export interface GridSizeConfig {
  cols: number;
  rows: number;
}

export const GRID_CONFIGS: Record<GridLayout, GridSizeConfig> = {
  1:  { cols: 1, rows: 1 },
  2:  { cols: 2, rows: 1 },
  4:  { cols: 2, rows: 2 },
  8:  { cols: 4, rows: 2 },
  16: { cols: 4, rows: 4 },
  32: { cols: 8, rows: 4 },
};

export interface CameraStream {
  device: Device;
  channel: Channel;
  streamName: string;
}
