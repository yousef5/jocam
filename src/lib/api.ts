import { invoke } from "@tauri-apps/api/core";
import type { Device, NewDevice, UpdateDevice, ConnectionResult, Channel, Go2RtcStatus, Recording } from "./types";

export async function getDevices(): Promise<Device[]> { return invoke("get_devices"); }
export async function addDevice(device: NewDevice): Promise<Device> { return invoke("cmd_add_device", { device }); }
export async function updateDevice(id: string, update: UpdateDevice): Promise<Device> { return invoke("cmd_update_device", { id, update }); }
export async function deleteDevice(id: string): Promise<boolean> { return invoke("cmd_delete_device", { id }); }
export async function testConnection(ip: string, port: number, username: string, password: string): Promise<ConnectionResult> { return invoke("cmd_test_connection", { ip, port, username, password }); }
export async function detectChannels(deviceId: string): Promise<Channel[]> { return invoke("cmd_detect_channels", { deviceId }); }
export async function importXml(path: string, password: string): Promise<Device[]> { return invoke("cmd_import_xml", { path, password }); }
export async function getGo2RtcStatus(): Promise<Go2RtcStatus> { return invoke("cmd_get_go2rtc_status"); }
export async function restartGo2Rtc(): Promise<boolean> { return invoke("cmd_restart_go2rtc"); }
export async function startGo2Rtc(): Promise<boolean> { return invoke("cmd_start_go2rtc"); }
export async function ptzControl(deviceId: string, channel: number, action: string, speed: number): Promise<boolean> { return invoke("cmd_ptz_control", { deviceId, channel, action, speed }); }
export async function ptzStop(deviceId: string, channel: number, action: string): Promise<boolean> { return invoke("cmd_ptz_stop", { deviceId, channel, action }); }
export async function snapshot(deviceId: string, channel: number): Promise<number[]> { return invoke("cmd_snapshot", { deviceId, channel }); }
export async function searchRecordings(deviceId: string, channel: number, start: string, end: string): Promise<Recording[]> { return invoke("cmd_search_recordings", { deviceId, channel, start, end }); }
export async function startStream(streamName: string): Promise<void> { return invoke("cmd_start_stream", { streamName }); }
export async function stopStream(streamName: string): Promise<void> { return invoke("cmd_stop_stream", { streamName }); }
export async function downloadClip(deviceId: string, filePath: string, startOffset: number, duration: number): Promise<number[]> { return invoke("cmd_download_clip", { deviceId, filePath, startOffset, duration }); }
export async function startPlayback(playbackId: string, deviceId: string, channel: number, startTime: string, endTime: string): Promise<void> { return invoke("cmd_start_playback", { playbackId, deviceId, channel, startTime, endTime }); }
export async function stopPlayback(playbackId: string): Promise<void> { return invoke("cmd_stop_playback", { playbackId }); }
